//! THE COLLECTORS of a node — READ ONLY, each behind its setting (on by
//! default):
//!
//! | collector | reads | setting |
//! |---|---|---|
//! | libvirt | `virsh -c <uri> list --all --name`, `dumpxml`, `domstate` | estm.collect.libvirt, estm.collect.libvirt-uri |
//! | Podman, rootless | `podman ps --all --format json` as this account | estm.collect.podman |
//! | Podman, rootful | `sudo -n <podman> ps --all --format json` (the node's read-only sudoers rule), or the rootful socket | estm.collect.system-podman |
//! | Kubernetes | `kubectl --kubeconfig <viewer> get nodes|pods -o json` per cluster ([`crate::kube`]) | estm.collect.kubernetes, estm.collect.kubectl |
//! | security | the sudoers (the files, else the answer of the node's root-owned read helper as the node publishes it), `ss -Htlnu`, `firewall-cmd` | estm.collect.security, estm.collect.sudoers-helper, estm.collect.readings |
//!
//! A collector that cannot read says so: its platform is a row with state
//! `unreached` and the tool's reason — never silently missing.

use std::collections::BTreeMap;
use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::model::{Container, Part, Platform, Vm};
use crate::settings::Settings;
use crate::Roots;

/// How a collector runs a tool: the program, its arguments → its stdout,
/// or why not (the last line it said on stderr).
pub trait Runner {
    fn run(&self, prog: &str, args: &[&str]) -> Result<String, String>;
    /// The program's full path where PATH has it.
    fn which(&self, prog: &str) -> Option<String> {
        let path = std::env::var_os("PATH")?;
        std::env::split_paths(&path)
            .map(|d| d.join(prog))
            .find(|p| p.is_file())
            .map(|p| p.display().to_string())
    }
}

/// The real runner: the tool, with a time limit (a hung tool is a reason).
pub struct Sys {
    pub limit: Duration,
}

impl Default for Sys {
    fn default() -> Self {
        Sys {
            limit: Duration::from_secs(30),
        }
    }
}

impl Runner for Sys {
    fn run(&self, prog: &str, args: &[&str]) -> Result<String, String> {
        let mut child = Command::new(prog)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("{prog}: {e}"))?;
        let mut out = child.stdout.take();
        let mut err = child.stderr.take();
        let t_out = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(o) = out.as_mut() {
                let _ = o.read_to_string(&mut s);
            }
            s
        });
        let t_err = std::thread::spawn(move || {
            let mut s = String::new();
            if let Some(e) = err.as_mut() {
                let _ = e.read_to_string(&mut s);
            }
            s
        });
        let start = Instant::now();
        let status = loop {
            match child.try_wait() {
                Ok(Some(s)) => break Ok(s),
                Ok(None) if start.elapsed() > self.limit => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(format!(
                        "{prog}: no answer within {} s",
                        self.limit.as_secs()
                    ));
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                Err(e) => break Err(format!("{prog}: {e}")),
            }
        };
        let stdout = t_out.join().unwrap_or_default();
        let stderr = t_err.join().unwrap_or_default();
        let status = status?;
        if status.success() {
            Ok(stdout)
        } else {
            let why = stderr
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("")
                .trim()
                .to_string();
            Err(format!(
                "{prog} {}: {}",
                args.join(" "),
                if why.is_empty() {
                    format!("exit {}", status.code().unwrap_or(-1))
                } else {
                    why
                }
            ))
        }
    }
}

/// The node's own libvirt, as a platform URI.
pub fn node_libvirt(node: &str) -> String {
    format!("libvirt+node://{node}/system")
}

/// The node's rootful Podman, as a platform URI.
pub fn node_podman_system(node: &str) -> String {
    format!("podman+node://{node}/system")
}

/// An account's rootless Podman on the node, as a platform URI.
pub fn node_podman_user(node: &str, account: &str) -> String {
    format!("podman+node://{node}/user?account={account}")
}

fn platform(uri: String, node: &str, kind: &str, ptype: &str, at: &str) -> Platform {
    Platform {
        name: format!(
            "{node}-{}",
            if uri.contains("/user?") {
                "user"
            } else {
                "system"
            }
        ),
        uri,
        kind: kind.into(),
        ptype: ptype.into(),
        node: node.into(),
        state: "connected".into(),
        source: format!("collect:{node}"),
        seen: at.into(),
        ..Platform::default()
    }
}

/// The node's libvirt, as virsh takes it.
fn libvirt_uri(s: &Settings) -> String {
    let conn = s.get("estm.collect.libvirt-uri");
    if conn.is_empty() {
        "qemu:///system".to_string()
    } else {
        conn
    }
}

/// THE NODE'S libvirt: its domains with state, vCPU, memory, disks, labels.
pub fn libvirt(r: &dyn Runner, roots: &Roots, s: &Settings, at: &str) -> (Platform, Vec<Vm>) {
    let node = roots.node.as_str();
    let mut p = platform(node_libvirt(node), node, "vm", "libvirt", at);
    let conn = libvirt_uri(s);
    let names = match r.run("virsh", &["-c", &conn, "list", "--all", "--name"]) {
        Ok(o) => o
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>(),
        Err(e) => {
            p.state = "unreached".into();
            p.reason = e;
            return (p, Vec::new());
        }
    };
    let mut vms = Vec::new();
    for n in names {
        let state = r
            .run("virsh", &["-c", &conn, "domstate", &n])
            .map(|o| o.lines().next().unwrap_or("").trim().to_string())
            .unwrap_or_default();
        let mut vm = Vm {
            uri: format!("{}/{n}", p.uri),
            name: n.clone(),
            platform: p.uri.clone(),
            node: node.into(),
            state,
            source: p.source.clone(),
            seen: at.into(),
            ..Vm::default()
        };
        match r
            .run("virsh", &["-c", &conn, "dumpxml", &n])
            .and_then(|x| crate::xml::domain(&x))
        {
            Ok(d) => {
                vm.uuid = d.uuid;
                vm.cpus = d.cpus;
                vm.memory_mib = d.memory_mib;
                vm.disks = d.disks;
                vm.labels = d.labels;
            }
            Err(e) => {
                vm.labels.insert("estm.unread".into(), e);
            }
        }
        // its addresses inside: the network's leases, else the host's ARP table (read only)
        if vm.state == "running" {
            for src in ["lease", "arp"] {
                if let Ok(o) = r.run("virsh", &["-c", &conn, "domifaddr", &n, "--source", src]) {
                    vm.addresses = domifaddr(&o);
                }
                if !vm.addresses.is_empty() {
                    break;
                }
            }
        }
        vms.push(vm);
    }
    (p, vms)
}

/// The addresses of `virsh domifaddr`'s answer, without their prefix, in order, once each.
pub fn domifaddr(out: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for l in out.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if let Some(i) = w.iter().position(|x| *x == "ipv4" || *x == "ipv6") {
            if let Some(a) = w.get(i + 1).and_then(|a| a.split('/').next()) {
                if a.parse::<std::net::IpAddr>().is_ok() && !v.iter().any(|x| x == a) {
                    v.push(a.to_string());
                }
            }
        }
    }
    v
}

/// One engine's `ps --all --format json` as rows.
pub fn podman_rows(json: &str, engine: &Platform, at: &str) -> Result<Vec<Container>, String> {
    let v: Value = serde_json::from_str(if json.trim().is_empty() { "[]" } else { json })
        .map_err(|e| format!("podman ps: not JSON ({e})"))?;
    let s = |x: &Value, k: &str| x.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let mut out = Vec::new();
    for c in v.as_array().cloned().unwrap_or_default() {
        let name = c["Names"]
            .as_array()
            .and_then(|n| n.first())
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| s(&c, "Names"));
        if name.is_empty() {
            continue;
        }
        let ports = c["Ports"]
            .as_array()
            .map(|ps| {
                ps.iter()
                    .map(|p| {
                        let ip = p["host_ip"]
                            .as_str()
                            .filter(|i| !i.is_empty())
                            .unwrap_or("0.0.0.0");
                        let proto = p["protocol"].as_str().unwrap_or("tcp");
                        format!(
                            "{ip}:{}->{}/{proto}",
                            p["host_port"].as_u64().unwrap_or(0),
                            p["container_port"].as_u64().unwrap_or(0)
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        let labels: BTreeMap<String, String> = c["Labels"]
            .as_object()
            .map(|m| {
                m.iter()
                    .map(|(k, x)| (k.clone(), x.as_str().unwrap_or("").to_string()))
                    .collect()
            })
            .unwrap_or_default();
        out.push(Container {
            uri: format!("{}/{name}", engine.uri),
            name,
            platform: engine.uri.clone(),
            node: engine.node.clone(),
            id: s(&c, "Id").chars().take(12).collect(),
            image: s(&c, "Image"),
            state: s(&c, "State"),
            ports,
            pod: s(&c, "PodName"),
            labels,
            source: engine.source.clone(),
            seen: at.into(),
        });
    }
    Ok(out)
}

/// THE NODE'S Podman: the account's rootless engine and the rootful one.
pub fn podman(
    r: &dyn Runner,
    roots: &Roots,
    s: &Settings,
    at: &str,
    root: bool,
) -> Vec<(Platform, Vec<Container>)> {
    let node = roots.node.as_str();
    let mut out = Vec::new();
    let mut one = |mut p: Platform, prog: &str, args: Vec<&str>| {
        let rows = r.run(prog, &args).and_then(|j| podman_rows(&j, &p, at));
        match rows {
            Ok(rows) => out.push((p, rows)),
            Err(e) => {
                p.state = "unreached".into();
                p.reason = e;
                out.push((p, Vec::new()));
            }
        }
    };
    let ps = vec!["ps", "--all", "--format", "json"];
    if root {
        one(
            platform(node_podman_system(node), node, "container", "podman", at),
            "podman",
            ps,
        );
        return out;
    }
    one(
        platform(
            node_podman_user(node, &crate::account()),
            node,
            "container",
            "podman",
            at,
        ),
        "podman",
        ps.clone(),
    );
    match s.get("estm.collect.system-podman").as_str() {
        "off" => {}
        "socket" => one(
            platform(node_podman_system(node), node, "container", "podman", at),
            "podman",
            [
                vec!["--remote", "--url", "unix:///run/podman/podman.sock"],
                ps,
            ]
            .concat(),
        ),
        _ => {
            // the command form of the node's read-only sudoers rule: the full path, as the rule names it
            let full = r
                .which("podman")
                .unwrap_or_else(|| "/usr/bin/podman".into());
            one(
                platform(node_podman_system(node), node, "container", "podman", at),
                "sudo",
                [vec!["-n", full.as_str()], ps].concat(),
            );
        }
    }
    out
}

/// Is this process root?
pub fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|t| {
            t.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1))
                .map(|u| u == "0")
        })
        .unwrap_or(false)
}

/// ONE COLLECTION of this node: what every collector switched on reads.
pub fn collect(r: &dyn Runner, roots: &Roots, s: &Settings) -> Part {
    let at = crate::now();
    let node = roots.node.clone();
    let mut part = Part {
        source: format!("collect:{node}"),
        node: node.clone(),
        at: at.clone(),
        by: crate::account(),
        capacity: Some(crate::capacity::read(r, s.on("estm.collect.libvirt").then(|| libvirt_uri(s)).as_deref(), s.on("estm.collect.podman"))),
        ..Part::default()
    };
    if s.on("estm.collect.libvirt") {
        let (p, vms) = libvirt(r, roots, s, &at);
        part.platforms.push(p);
        part.vms = vms;
    }
    if s.on("estm.collect.podman") {
        for (p, rows) in podman(r, roots, s, &at, is_root()) {
            part.platforms.push(p);
            part.containers.extend(rows);
        }
    }
    // the Kubernetes clusters this node reads (none by default)
    if !crate::kube::clusters(s).is_empty() {
        let (ps, cs, hs) = crate::kube::collect(r, s, &node, &at);
        part.platforms.extend(ps);
        part.containers.extend(cs);
        part.hosts.extend(hs);
    }
    if s.on("estm.collect.security") {
        part.security = Some(crate::security::collect_node(
            r,
            roots,
            &at,
            &s.get("estm.collect.sudoers-helper"),
            &s.get("estm.collect.readings"),
        ));
    }
    part
}

#[cfg(test)]
pub mod fake {
    //! A runner answering from a table: `prog args…` → output or failure.
    use super::Runner;
    use std::collections::BTreeMap;

    #[derive(Default)]
    pub struct Fake {
        pub answers: BTreeMap<String, Result<String, String>>,
    }

    impl Fake {
        pub fn on(mut self, line: &str, out: &str) -> Self {
            self.answers.insert(line.into(), Ok(out.into()));
            self
        }
        pub fn fails(mut self, line: &str, why: &str) -> Self {
            self.answers.insert(line.into(), Err(why.into()));
            self
        }
    }

    impl Runner for Fake {
        fn run(&self, prog: &str, args: &[&str]) -> Result<String, String> {
            let line = std::iter::once(prog)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            self.answers
                .get(&line)
                .cloned()
                .unwrap_or_else(|| Err(format!("{prog}: command not found ({line})")))
        }
        fn which(&self, prog: &str) -> Option<String> {
            Some(format!("/usr/bin/{prog}"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fake::Fake;
    use super::*;

    fn roots() -> Roots {
        Roots::new("/nonexistent/home", "/nonexistent/data", "ao01")
    }

    const DOM: &str = "<domain><name>web01</name><uuid>u1</uuid><memory unit='MiB'>2048</memory><vcpu>2</vcpu><devices><disk device='disk'><source file='/i/web01.qcow2'/><target dev='vda'/></disk></devices><metadata><ao:labels xmlns:ao='https://aomation.de/ns/vvft/1'><ao:label key='class' value='service'/></ao:labels></metadata></domain>";

    // tests: collect node
    #[test]
    fn libvirt_reads_every_domain_read_only() {
        let r = Fake::default()
            .on(
                "virsh -c qemu:///system list --all --name",
                "web01\nlab-anna\n\n",
            )
            .on("virsh -c qemu:///system domstate web01", "running\n\n")
            .on("virsh -c qemu:///system dumpxml web01", DOM)
            .on("virsh -c qemu:///system domifaddr web01 --source lease", " Name       MAC address          Protocol     Address\n-------------------------------------------------------------------------------\n")
            .on("virsh -c qemu:///system domifaddr web01 --source arp", " Name       MAC address          Protocol     Address\n-------------------------------------------------------------------------------\n vnet3      52:54:00:aa:bb:cc    ipv4         192.168.122.47/0\n -          -                    ipv6         fd00::47/64\n vnet4      52:54:00:aa:bb:cd    ipv4         192.168.122.47/24\n")
            .on("virsh -c qemu:///system domstate lab-anna", "shut off\n");
        let s = Settings::load_with(std::path::Path::new("/nonexistent"), &|_| None);
        let (p, vms) = libvirt(&r, &roots(), &s, "t");
        assert_eq!(
            (p.uri.as_str(), p.state.as_str()),
            ("libvirt+node://ao01/system", "connected")
        );
        assert_eq!(vms.len(), 2);
        assert_eq!(
            (
                vms[0].uri.as_str(),
                vms[0].state.as_str(),
                vms[0].cpus,
                vms[0].memory_mib
            ),
            (
                "libvirt+node://ao01/system/web01",
                "running",
                Some(2),
                Some(2048)
            )
        );
        assert_eq!(
            vms[0].labels.get("class").map(String::as_str),
            Some("service")
        );
        assert_eq!(vms[0].addresses, ["192.168.122.47", "fd00::47"], "no lease: the host's ARP table, each address once");
        assert!(vms[1].addresses.is_empty(), "a shut-off VM is not asked");
        assert_eq!(vms[1].state, "shut off");
        assert!(
            vms[1].labels.contains_key("estm.unread"),
            "a domain whose XML does not read says so"
        );
    }

    // tests: collect node
    #[test]
    fn libvirt_not_there_is_an_unreached_platform() {
        let r = Fake::default().fails(
            "virsh -c qemu:///system list --all --name",
            "virsh list: failed to connect to the hypervisor",
        );
        let s = Settings::load_with(std::path::Path::new("/nonexistent"), &|_| None);
        let (p, vms) = libvirt(&r, &roots(), &s, "t");
        assert_eq!(p.state, "unreached");
        assert!(p.reason.contains("failed to connect"));
        assert!(vms.is_empty());
    }

    const PS: &str = r#"[{"Id":"0123456789abcdef","Names":["ceph-mon-ao01"],"Image":"quay.io/ceph/ceph:v19","State":"running","Ports":null,"Labels":{"ceph":"1"},"PodName":""},
      {"Id":"fedcba9876543210","Names":["keycloak-pg"],"Image":"docker.io/library/postgres:18","State":"running","Ports":[{"host_ip":"127.0.0.1","container_port":5432,"host_port":5433,"range":1,"protocol":"tcp"}],"Labels":null}]"#;

    // tests: collect node
    #[test]
    fn podman_rootless_and_rootful_through_the_sudoers_rule() {
        std::env::set_var("USER", "aoadm");
        let r = Fake::default()
            .on("podman ps --all --format json", "[]")
            .on("sudo -n /usr/bin/podman ps --all --format json", PS);
        let s = Settings::load_with(std::path::Path::new("/nonexistent"), &|_| None);
        let got = podman(&r, &roots(), &s, "t", false);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0.uri, "podman+node://ao01/user?account=aoadm");
        assert_eq!(got[1].0.uri, "podman+node://ao01/system");
        let rows = &got[1].1;
        assert_eq!(rows.len(), 2);
        assert_eq!(
            (rows[0].uri.as_str(), rows[0].id.as_str()),
            ("podman+node://ao01/system/ceph-mon-ao01", "0123456789ab")
        );
        assert_eq!(rows[1].ports, vec!["127.0.0.1:5433->5432/tcp".to_string()]);
    }

    // tests: collect node
    #[test]
    fn podman_refused_is_said_and_off_is_not_read() {
        let r = Fake::default()
            .on("podman ps --all --format json", "[]")
            .fails(
                "sudo -n /usr/bin/podman ps --all --format json",
                "sudo -n: a password is required",
            );
        let mut s = Settings::load_with(std::path::Path::new("/nonexistent"), &|_| None);
        let got = podman(&r, &roots(), &s, "t", false);
        assert_eq!(
            (got[1].0.state.as_str(), got[1].0.reason.as_str()),
            ("unreached", "sudo -n: a password is required")
        );
        s.set("estm.collect.system-podman", "off");
        assert_eq!(podman(&r, &roots(), &s, "t", false).len(), 1);
        s.set("estm.collect.system-podman", "socket");
        let r = r.on(
            "podman --remote --url unix:///run/podman/podman.sock ps --all --format json",
            PS,
        );
        assert_eq!(podman(&r, &roots(), &s, "t", false)[1].1.len(), 2);
    }

    // tests: collect node
    #[test]
    fn a_collection_with_every_collector_off_reads_nothing() {
        let mut s = Settings::load_with(std::path::Path::new("/nonexistent"), &|_| None);
        for k in [
            "estm.collect.libvirt",
            "estm.collect.podman",
            "estm.collect.security",
        ] {
            s.set(k, "false");
        }
        let p = collect(&Fake::default(), &roots(), &s);
        assert!(
            p.platforms.is_empty()
                && p.vms.is_empty()
                && p.containers.is_empty()
                && p.security.is_none()
        );
        assert_eq!(p.source, "collect:ao01");
    }
}
