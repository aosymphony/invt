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
    inv.capacity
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
            })
        })
        .collect()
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
}
