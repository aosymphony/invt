//! THE FREE CAPACITY of the nodes, over VMs and containers together: what a
//! node has, what its running VMs are given, and what is free now — the
//! containers' use is in that (memory, load, storage).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::collect::Runner;
use crate::model::{running, Inventory};

/// A place VMs' disks or containers live on.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Storage {
    /// a libvirt pool's name, or a file system's mount point
    pub name: String,
    /// vm | container
    pub kind: String,
    /// bytes
    pub size: u64,
    pub free: u64,
}

/// What a node has and what is free, as its collection read it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Capacity {
    pub cpus: u64,
    /// the runnable processes of the last 15 minutes
    pub load: f64,
    /// bytes
    pub memory: u64,
    /// what programs can still have (the kernel's MemAvailable)
    pub memory_free: u64,
    #[serde(default)]
    pub storage: Vec<Storage>,
}

/// A host BEYOND THE ESTATE'S OWN NODES — of a platform a family reaches
/// over its API (vvft's `list hosts`: Proxmox VE, vSphere, Nutanix …), with
/// what it has as the platform says it. What is free is what its VMs are
/// not given: the platform's answer carries no measured use.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct HostCapacity {
    /// the host's URI (`proxmox://pve9:8006/pve9`)
    pub host: String,
    pub name: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub cluster: String,
    pub cpus: u64,
    /// bytes
    pub memory: u64,
    /// the VMs it runs, as the platform counts them
    #[serde(default)]
    pub vms_running: u64,
    #[serde(default)]
    pub maintenance: bool,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub seen: String,
}

/// `<key>: <number> [kB]` of a tool's or the kernel's text.
fn number(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(':'))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
}

fn proc(f: &str) -> String {
    std::fs::read_to_string(format!("/proc/{f}")).unwrap_or_default()
}

/// Read this node, read only: /proc, libvirt's active pools, `df` of the
/// places Podman keeps its containers — each where its collector is on.
pub fn read(r: &dyn Runner, libvirt: Option<&str>, podman: bool) -> Capacity {
    let memory = proc("meminfo");
    let kb = |k: &str| number(&memory, k).unwrap_or(0) * 1024;
    let mut c = Capacity {
        cpus: proc("stat").lines().filter(|l| l.starts_with("cpu") && !l.starts_with("cpu ")).count() as u64,
        load: proc("loadavg").split_whitespace().nth(2).and_then(|l| l.parse().ok()).unwrap_or(0.0),
        memory: kb("MemTotal"),
        memory_free: kb("MemAvailable"),
        storage: Vec::new(),
    };
    let virsh = |a: &[&str]| libvirt.and_then(|l| r.run("virsh", &[&["-c", l], a].concat()).ok()).unwrap_or_default();
    for p in virsh(&["pool-list", "--name"]).split_whitespace() {
        let i = virsh(&["pool-info", "--bytes", p]);
        if let (Some(size), Some(free)) = (number(&i, "Capacity"), number(&i, "Available")) {
            c.storage.push(Storage { name: p.into(), kind: "vm".into(), size, free });
        }
    }
    let home = std::env::var("HOME").unwrap_or_default();
    for d in ["/var/lib/containers".to_string(), format!("{home}/.local/share/containers")].into_iter().filter(|_| podman) {
        let t = r.run("df", &["-B1", "--output=size,avail,target", &d]).unwrap_or_default();
        let w: Vec<&str> = t.lines().nth(1).unwrap_or("").split_whitespace().collect();
        if let [size, free, at] = w[..] {
            if let (Ok(size), Ok(free)) = (size.parse(), free.parse()) {
                if !c.storage.iter().any(|s| s.kind == "container" && s.name == at) {
                    c.storage.push(Storage { name: at.into(), kind: "container".into(), size, free });
                }
            }
        }
    }
    c
}

/// One row per node that said its capacity.
pub fn rows(inv: &Inventory) -> Vec<Value> {
    let mut out: Vec<Value> = inv
        .capacity
        .iter()
        .map(|(node, c)| {
            let vms: Vec<_> = inv.vms.iter().filter(|v| &v.node == node && running(&v.state)).collect();
            json!({
                "node": node,
                "cpus": c.cpus,
                "cpus_vms": vms.iter().filter_map(|v| v.cpus).sum::<u64>(),
                "load": c.load,
                "cpus_free": (c.cpus as f64 - c.load).max(0.0).round() as u64,
                "memory": c.memory,
                "memory_vms": vms.iter().filter_map(|v| v.memory_mib).sum::<u64>() << 20,
                "memory_free": c.memory_free,
                "vms": vms.len(),
                "containers": inv.containers.iter().filter(|x| &x.node == node && running(&x.state)).count(),
                "storage": c.storage,
                "where": "node",
                "measured": true,
            })
        })
        .collect();
    // beyond the own nodes: the hosts of the platforms the families reach
    for h in inv.hosts.values().filter(|h| !inv.capacity.contains_key(&h.name)) {
        let vms: Vec<_> = inv.vms.iter().filter(|v| running(&v.state) && v.platform == h.platform && !h.platform.is_empty() && (v.node == h.name || v.uri.starts_with(&format!("{}/", h.host)))).collect();
        let given_mem = vms.iter().filter_map(|v| v.memory_mib).sum::<u64>() << 20;
        let given_cpus = vms.iter().filter_map(|v| v.cpus).sum::<u64>();
        out.push(json!({
            "node": h.name,
            "host": h.host,
            "platform": h.platform,
            "cluster": h.cluster,
            "cpus": h.cpus,
            "cpus_vms": given_cpus,
            "load": Value::Null,
            "cpus_free": h.cpus.saturating_sub(given_cpus),
            "memory": h.memory,
            "memory_vms": given_mem,
            "memory_free": h.memory.saturating_sub(given_mem),
            "vms": if vms.is_empty() { h.vms_running } else { vms.len() as u64 },
            "containers": 0,
            "storage": [],
            "maintenance": h.maintenance,
            "where": "platform",
            "measured": false,
            "source": h.source,
            "seen": h.seen,
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::fake::Fake;
    use crate::model::{Container, Part, Vm};

    // tests: list capacity, collect node
    #[test]
    fn what_is_free_is_read_per_node_over_vms_and_containers() {
        let r = Fake::default()
            .on("virsh -c x pool-list --name", "default\n\n")
            .on("virsh -c x pool-info --bytes default", "Name: default\nCapacity:       100\nAllocation: 70\nAvailable:      30\n")
            .on("df -B1 --output=size,avail,target /var/lib/containers", "1B-blocks Avail Mounted on\n 50 20 /var\n");
        let c = read(&r, Some("x"), true);
        assert!(c.cpus > 0 && c.memory > c.memory_free && c.memory_free > 0);
        assert_eq!(c.storage.iter().map(|s| (s.name.as_str(), s.size, s.free)).collect::<Vec<_>>(), [("default", 100, 30), ("/var", 50, 20)]);
        let vm = |n: &str, state: &str| Vm { uri: n.into(), node: "n1".into(), state: state.into(), cpus: Some(2), memory_mib: Some(1024), ..Vm::default() };
        let ct = Container { uri: "c".into(), node: "n1".into(), state: "running".into(), ..Container::default() };
        let inv = Inventory::merge(vec![Part { source: "collect:n1".into(), node: "n1".into(), vms: vec![vm("a", "running"), vm("b", "shut off")], containers: vec![ct], capacity: Some(Capacity { cpus: 8, load: 3.2, ..c }), ..Part::default() }]);
        let row = &rows(&inv)[0];
        assert_eq!((&row["cpus_vms"], &row["cpus_free"], &row["memory_vms"], &row["vms"], &row["containers"]), (&json!(2), &json!(5), &json!(1u64 << 30), &json!(1), &json!(1)));
    }

    // tests: list capacity, import findings
    #[test]
    fn the_hosts_beyond_the_own_nodes_say_what_their_vms_are_not_given() {
        let vvft = json!({"hosts": [
            {"host": "proxmox://pve9:8006/pve9", "name": "pve9", "platform": "proxmox://pve9:8006", "cluster": "lab", "cpus": 32, "memory_mib": 131072, "hypervisor": "proxmox", "vms_total": 3, "vms_running": 2, "maintenance": false},
            {"host": "libvirt+node://n1/system", "name": "n1", "platform": "libvirt+node://n1/system", "cpus": 8, "memory_mib": 1024, "hypervisor": "kvm"}
        ], "vms": [
            {"uri": "proxmox://pve9:8006/pve9/qemu/101", "name": "a", "platform": "proxmox://pve9:8006", "platform_name": "pve9", "node": "pve9", "state": "running", "cpus": 4, "memory_mib": 8192},
            {"uri": "proxmox://pve9:8006/pve9/qemu/102", "name": "b", "platform": "proxmox://pve9:8006", "platform_name": "pve9", "node": "pve9", "state": "shut off", "cpus": 8, "memory_mib": 8192}
        ]});
        assert_eq!(crate::import::detect(&json!({"hosts": vvft["hosts"]})), "vvft", "vvft's list hosts alone is known");
        let imported = crate::import::to_part(&vvft, "auto", "vvft-hosts", "t").unwrap();
        assert_eq!(imported.hosts.len(), 2);
        let own = Part { source: "collect:n1".into(), node: "n1".into(), capacity: Some(Capacity { cpus: 8, memory: 1 << 34, memory_free: 1 << 33, ..Capacity::default() }), ..Part::default() };
        let inv = Inventory::merge(vec![imported, own]);
        let rows = rows(&inv);
        assert_eq!(rows.len(), 2, "an own node is not listed twice: its collection wins");
        let n1 = rows.iter().find(|r| r["node"] == "n1").unwrap();
        assert_eq!((&n1["where"], &n1["measured"]), (&json!("node"), &json!(true)));
        let pve = rows.iter().find(|r| r["node"] == "pve9").unwrap();
        assert_eq!((&pve["where"], &pve["measured"], &pve["cluster"]), (&json!("platform"), &json!(false), &json!("lab")));
        assert_eq!((&pve["cpus_vms"], &pve["cpus_free"], &pve["memory_vms"], &pve["memory_free"], &pve["vms"]), (&json!(4), &json!(28), &json!(8192u64 << 20), &json!((131072u64 - 8192) << 20), &json!(1)));
    }
}
