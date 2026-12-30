//! THE ROWS of the estate inventory. Every row says where it comes from
//! (`source`: `collect:<node>`, `import:<name>`, `vvft`, `vcft`) and when
//! it was seen; a field a source does not say is empty, never made up.
//!
//! The platform record is a superset of vvft's platform registry entry
//! and vcft's engine entry (uri, name, cluster, labels, added, by, reach,
//! credentials by reference), with `kind` (vm | container) and `type`
//! (libvirt, podman, proxmox, vsphere, kubernetes, …) beside them — so the
//! families' registries move onto it field by field.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The classes of a VM or a container, in their order.
pub const CLASSES: &[&str] = &["lab", "test", "service", "infra"];

/// One platform: a hypervisor, a container engine, a cluster.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Platform {
    pub uri: String,
    #[serde(default)]
    pub name: String,
    /// vm | container
    #[serde(default)]
    pub kind: String,
    /// libvirt, podman, proxmox, vsphere, kubernetes, … (the URI's scheme family)
    #[serde(default, rename = "type")]
    pub ptype: String,
    /// a container platform's engine type: oci · orchestrator · system ·
    /// hpc · sandboxed · wasm · non-linux (vcft says it when it writes the
    /// row); empty = not said
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub engine: String,
    /// the node it runs on (a node's own libvirt or Podman), else empty
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub cluster: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    /// the one node that reaches it; empty = every node
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reach: String,
    /// its credentials BY REFERENCE (`safe://…`, `estate:…`), never a value
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub credentials: String,
    #[serde(default)]
    pub added: String,
    #[serde(default)]
    pub by: String,
    /// connected | not-connected | unreached
    #[serde(default)]
    pub state: String,
    /// why it is not connected or not reached
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub seen: String,
}

/// One disk of a VM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Disk {
    /// the guest's device (vda, sda)
    #[serde(default)]
    pub target: String,
    /// disk | cdrom | floppy | lun
    #[serde(default)]
    pub device: String,
    /// a file, a block device, `<pool>/<volume>`, a network source's name
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub format: String,
}

/// One VM.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Vm {
    /// `<platform uri>/<name>` (`libvirt+node://ao01/system/web01`)
    pub uri: String,
    pub name: String,
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub uuid: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpus: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_mib: Option<u64>,
    #[serde(default)]
    pub disks: Vec<Disk>,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    /// the addresses the VM has inside (IPv4/IPv6, without the prefix): a
    /// running libvirt VM's from its network's leases, else the host's ARP
    /// table; a family's row's `address`/`addresses`
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addresses: Vec<String>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub seen: String,
}

/// One container.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Container {
    /// `<engine uri>/<name>` (`podman+node://ao02/system/ceph-mon-ao02`)
    pub uri: String,
    pub name: String,
    /// the engine's URI
    #[serde(default)]
    pub platform: String,
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub ports: Vec<String>,
    #[serde(default)]
    pub pod: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub seen: String,
}

/// The types of a cloud resource.
pub const RESOURCE_TYPES: &[&str] = &["identity-user", "identity-group", "identity-role", "policy", "bucket", "security-group", "trail"];

/// One resource of a cloud account: an identity, a policy, a bucket, a
/// security group, a trail — what a reading of the account names, read
/// only (secm's `collect cloud`, taken in by `import findings`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Resource {
    /// `<account's platform URI>/<type>/<region or global>/<name>`
    pub uri: String,
    pub name: String,
    /// identity-user, identity-group, identity-role, policy, bucket, security-group, trail
    #[serde(default, rename = "type")]
    pub rtype: String,
    /// the provider's own id of it (an ARN, a group id); empty = the reading names none
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// the account's platform row
    #[serde(default)]
    pub platform: String,
    /// the account, as its reader names it
    #[serde(default)]
    pub account: String,
    /// the region; empty = the account's, in no region (identities, policies, buckets)
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub seen: String,
}

/// A node of the estate.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Node {
    pub node: String,
    /// where its GUI daemon answers its peers (from the estate's node record)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub api: String,
    /// when it was last collected; empty = never
    #[serde(default)]
    pub collected: String,
    #[serde(default)]
    pub source: String,
}

/// HOW OLD EACH NODE'S COLLECTION IS, against the collect interval: per
/// collected node `{node, collected, age_s, age, stale}` — stale when older
/// than 3 × the interval (`interval_s`), or when its time does not read.
pub fn collected_ages(
    nodes: &[Node],
    now: chrono::DateTime<chrono::Utc>,
    interval_s: u64,
) -> Vec<serde_json::Value> {
    let stale_after = interval_s.saturating_mul(STALE_FACTOR);
    nodes
        .iter()
        .filter(|n| !n.collected.is_empty())
        .map(|n| {
            let age = chrono::DateTime::parse_from_rfc3339(&n.collected)
                .ok()
                .map(|t| (now - t.with_timezone(&chrono::Utc)).num_seconds().max(0) as u64);
            serde_json::json!({
                "node": n.node,
                "collected": n.collected,
                "age_s": age,
                "age": age.map(crate::settings::say_secs).unwrap_or_else(|| "unknown".into()),
                "stale": age.is_none_or(|a| a > stale_after),
            })
        })
        .collect()
}

/// [`collected_ages`] now.
pub fn collected_ages_now(nodes: &[Node], interval_s: u64) -> Vec<serde_json::Value> {
    collected_ages(nodes, chrono::Utc::now(), interval_s)
}

/// A collection older than this many intervals is stale.
pub const STALE_FACTOR: u64 = 3;

/// What one source contributes: a node's collection, an import, a
/// family's registry read as it stands.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Part {
    /// `collect:<node>`, `import:<name>`, `vvft`, `vcft`, `registry`
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub node: String,
    #[serde(default)]
    pub at: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub platforms: Vec<Platform>,
    #[serde(default)]
    pub vms: Vec<Vm>,
    #[serde(default)]
    pub containers: Vec<Container>,
    /// the node's security state (a collection only)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub security: Option<crate::security::NodeSecurity>,
    /// what the node has and what is free (a collection only)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub capacity: Option<crate::capacity::Capacity>,
    /// hosts beyond the estate's own nodes, with what they have (an import of a family's hosts)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<crate::capacity::HostCapacity>,
    /// a cloud account's resources (an import of secm's cloud reading)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<Resource>,
}

/// THE INVENTORY: every part merged — a platform, VM or container named by
/// two sources is one row (the collection of its own node wins, then the
/// families' registries, then the imports).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Inventory {
    pub nodes: Vec<Node>,
    pub platforms: Vec<Platform>,
    pub vms: Vec<Vm>,
    pub containers: Vec<Container>,
    /// the node security states, by node
    #[serde(default)]
    pub security: BTreeMap<String, crate::security::NodeSecurity>,
    /// what the nodes have and what is free, by node
    #[serde(default)]
    pub capacity: BTreeMap<String, crate::capacity::Capacity>,
    /// the hosts beyond the own nodes, by their URI (the best source first)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hosts: BTreeMap<String, crate::capacity::HostCapacity>,
    /// the cloud accounts' resources
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub resources: Vec<Resource>,
}

fn rank(source: &str) -> u8 {
    if source.starts_with("collect:") {
        0
    } else if source == "vvft" || source == "vcft" || source == "registry" {
        1
    } else {
        2
    }
}

impl Part {
    /// A PLATFORM THAT DID NOT ANSWER HAS NOT LOST ITS MACHINES: the rows of
    /// each platform this part calls `unreached` are taken over from the part
    /// it replaces, with the time they were last seen.
    pub fn keep_unreached(&mut self, before: &Part) {
        let silent: std::collections::BTreeSet<&str> = self.platforms.iter().filter(|p| p.state == "unreached").map(|p| p.uri.as_str()).collect();
        let vms: Vec<Vm> = before.vms.iter().filter(|v| silent.contains(v.platform.as_str()) && !self.vms.iter().any(|n| n.uri == v.uri)).cloned().collect();
        let containers: Vec<Container> = before.containers.iter().filter(|c| silent.contains(c.platform.as_str()) && !self.containers.iter().any(|n| n.uri == c.uri)).cloned().collect();
        let hosts: Vec<_> = before.hosts.iter().filter(|h| silent.contains(h.platform.as_str()) && !self.hosts.iter().any(|n| n.host == h.host)).cloned().collect();
        self.vms.extend(vms);
        self.containers.extend(containers);
        self.hosts.extend(hosts);
    }
}

impl Inventory {
    /// Merge the parts, best source first; rows sorted by node and name.
    pub fn merge(mut parts: Vec<Part>) -> Inventory {
        parts.sort_by_key(|p| rank(&p.source));
        let mut inv = Inventory::default();
        let mut nodes: BTreeMap<String, Node> = BTreeMap::new();
        let mut plats: BTreeMap<String, Platform> = BTreeMap::new();
        let mut vms: BTreeMap<String, Vm> = BTreeMap::new();
        let mut cts: BTreeMap<String, Container> = BTreeMap::new();
        let mut res: BTreeMap<String, Resource> = BTreeMap::new();
        for p in parts {
            for x in p.resources.iter().cloned() {
                res.entry(x.uri.clone()).or_insert(x);
            }
            if p.source.starts_with("collect:") && !p.node.is_empty() {
                nodes.insert(
                    p.node.clone(),
                    Node {
                        node: p.node.clone(),
                        api: String::new(),
                        collected: p.at.clone(),
                        source: p.source.clone(),
                    },
                );
                if let Some(s) = p.security {
                    inv.security.insert(p.node.clone(), s);
                }
                if let Some(c) = p.capacity {
                    inv.capacity.insert(p.node.clone(), c);
                }
            }
            for h in p.hosts {
                inv.hosts.entry(h.host.clone()).or_insert(h);
            }
            for x in p.platforms {
                match plats.get_mut(&x.uri) {
                    // a better source said it first; a later one may fill what it left empty
                    Some(have) => {
                        for (k, v) in x.labels {
                            have.labels.entry(k).or_insert(v);
                        }
                        if have.cluster.is_empty() {
                            have.cluster = x.cluster;
                        }
                        if have.name.is_empty() {
                            have.name = x.name;
                        }
                    }
                    None => {
                        plats.insert(x.uri.clone(), x);
                    }
                }
            }
            for x in p.vms {
                vms.entry(x.uri.clone()).or_insert(x);
            }
            for x in p.containers {
                cts.entry(x.uri.clone()).or_insert(x);
            }
        }
        // A PLATFORM IS NEVER SILENTLY MISSING: one a row names that no
        // source registered is a row of its own, not connected
        let named: Vec<(String, String, String, String)> = vms
            .values()
            .map(|v| {
                (
                    v.platform.clone(),
                    "vm".to_string(),
                    v.node.clone(),
                    v.source.clone(),
                )
            })
            .chain(cts.values().map(|c| {
                (
                    c.platform.clone(),
                    "container".to_string(),
                    c.node.clone(),
                    c.source.clone(),
                )
            }))
            .collect();
        for (uri, kind, node, source) in named {
            if uri.is_empty() || plats.contains_key(&uri) {
                continue;
            }
            plats.insert(
                uri.clone(),
                Platform {
                    ptype: type_of(&uri),
                    name: host_of(&uri),
                    kind,
                    node,
                    state: "not-connected".into(),
                    source,
                    uri,
                    ..Platform::default()
                },
            );
        }
        inv.nodes = nodes.into_values().collect();
        inv.platforms = plats.into_values().collect();
        inv.vms = vms.into_values().collect();
        inv.vms.sort_by(|a, b| {
            (a.node.as_str(), a.name.as_str()).cmp(&(b.node.as_str(), b.name.as_str()))
        });
        inv.resources = res.into_values().collect();
        inv.resources.sort_by(|a, b| (a.platform.as_str(), a.rtype.as_str(), a.region.as_str(), a.name.as_str()).cmp(&(b.platform.as_str(), b.rtype.as_str(), b.region.as_str(), b.name.as_str())));
        inv.containers = cts.into_values().collect();
        inv.containers.sort_by(|a, b| {
            (a.node.as_str(), a.name.as_str()).cmp(&(b.node.as_str(), b.name.as_str()))
        });
        inv
    }

    /// A platform by its URI.
    pub fn platform(&self, uri: &str) -> Option<&Platform> {
        self.platforms.iter().find(|p| p.uri == uri)
    }
}

/// THE REFERENCE OF A ROW for the families that point at it without a
/// copy (the asset register asum, icsf's CMDB, asim's audits): `estm:<row
/// URI>` — resolved by `aoex estm show vm|container --row <URI>` or the
/// library ([`resolve_ref`]).
pub const REF_SCHEME: &str = "estm:";

/// A row's reference.
pub fn row_ref(uri: &str) -> String {
    format!("{REF_SCHEME}{uri}")
}

/// The row a reference names in an inventory: ("vm" | "container", URI);
/// none when it is not an estm reference or the row is not there (any more).
pub fn resolve_ref(inv: &Inventory, r: &str) -> Option<(&'static str, String)> {
    let uri = r.strip_prefix(REF_SCHEME)?;
    if inv.vms.iter().any(|v| v.uri == uri) {
        return Some(("vm", uri.to_string()));
    }
    inv.containers.iter().any(|c| c.uri == uri).then(|| ("container", uri.to_string()))
}

/// Does a state say the VM or container runs (`running`, vSphere's
/// `poweredOn`, Kubernetes' `Running`, `up`)?
pub fn running(state: &str) -> bool {
    matches!(
        state.to_ascii_lowercase().as_str(),
        "running" | "poweredon" | "powered_on" | "up" | "active"
    )
}

/// The type of a platform URI (`libvirt+node://…` → libvirt).
pub fn type_of(uri: &str) -> String {
    let scheme = uri.split_once("://").map(|(s, _)| s).unwrap_or("");
    let base = scheme.split('+').next().unwrap_or("");
    match base {
        "qemu" | "libvirt" | "xen" | "lxc" | "test" => "libvirt".into(),
        "" => "unknown".into(),
        b => b.to_string(),
    }
}

/// The node of a node-owned URI (`libvirt+node://ao02/system` → ao02,
/// `podman+node://ao01/user?account=aoadm` → ao01), else empty.
pub fn node_of(uri: &str) -> String {
    match uri.split_once("+node://") {
        Some((_, rest)) => rest.split(['/', '?']).next().unwrap_or("").to_string(),
        None => String::new(),
    }
}

/// The host of a URI (`proxmox://pve1:8006/n1` → pve1).
pub fn host_of(uri: &str) -> String {
    let rest = uri.split_once("://").map(|(_, r)| r).unwrap_or("");
    let auth = rest.split(['/', '?']).next().unwrap_or("");
    let auth = auth.rsplit('@').next().unwrap_or(auth);
    auth.split(':').next().unwrap_or("").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vm(uri: &str, source: &str, state: &str) -> Vm {
        Vm {
            uri: uri.into(),
            name: uri.rsplit('/').next().unwrap().into(),
            source: source.into(),
            state: state.into(),
            ..Vm::default()
        }
    }

    // tests: show vm
    #[test]
    fn a_row_is_referenced_by_its_uri_and_resolved_while_it_is_there() {
        let inv = Inventory { vms: vec![vm("libvirt+node://ao01/system/web01", "collect:ao01", "running")], ..Inventory::default() };
        let r = row_ref("libvirt+node://ao01/system/web01");
        assert_eq!(r, "estm:libvirt+node://ao01/system/web01");
        assert_eq!(resolve_ref(&inv, &r), Some(("vm", "libvirt+node://ao01/system/web01".to_string())));
        assert_eq!(resolve_ref(&inv, "estm:libvirt+node://ao01/system/gone"), None);
        assert_eq!(resolve_ref(&inv, "libvirt+node://ao01/system/web01"), None, "not a reference");
    }

    // tests: list vms
    #[test]
    fn the_merge_keeps_the_best_source_of_a_row() {
        let collected = Part {
            source: "collect:ao01".into(),
            node: "ao01".into(),
            at: "t1".into(),
            vms: vec![vm(
                "libvirt+node://ao01/system/a",
                "collect:ao01",
                "running",
            )],
            ..Part::default()
        };
        let imported = Part {
            source: "import:disc".into(),
            vms: vec![
                vm("libvirt+node://ao01/system/a", "import:disc", "shut off"),
                vm("vsphere://vc1/dc/vm/b", "import:disc", ""),
            ],
            ..Part::default()
        };
        let inv = Inventory::merge(vec![imported, collected]);
        assert_eq!(inv.vms.len(), 2);
        let a = inv.vms.iter().find(|v| v.name == "a").unwrap();
        assert_eq!(
            (a.state.as_str(), a.source.as_str()),
            ("running", "collect:ao01")
        );
        assert_eq!(inv.nodes.len(), 1);
        assert_eq!(inv.nodes[0].collected, "t1");
    }

    // tests: list platforms
    #[test]
    fn a_platform_named_twice_is_one_row_whose_gaps_the_other_fills() {
        let a = Part {
            source: "vvft".into(),
            platforms: vec![Platform {
                uri: "proxmox://pve1".into(),
                name: "pve1".into(),
                ..Platform::default()
            }],
            ..Part::default()
        };
        let b = Part {
            source: "import:disc".into(),
            platforms: vec![Platform {
                uri: "proxmox://pve1".into(),
                cluster: "lab".into(),
                name: "other".into(),
                ..Platform::default()
            }],
            ..Part::default()
        };
        let inv = Inventory::merge(vec![b, a]);
        assert_eq!(inv.platforms.len(), 1);
        assert_eq!(
            (
                inv.platforms[0].name.as_str(),
                inv.platforms[0].cluster.as_str()
            ),
            ("pve1", "lab")
        );
    }

    #[test]
    fn types_and_hosts_of_uris() {
        assert_eq!(type_of("libvirt+node://ao01/system"), "libvirt");
        assert_eq!(type_of("qemu+ssh://kvm1/system"), "libvirt");
        assert_eq!(type_of("podman+node://ao02/system"), "podman");
        assert_eq!(type_of("proxmox://pve1:8006/n1"), "proxmox");
        assert_eq!(host_of("proxmox://root@pve1:8006/n1"), "pve1");
        assert!(
            running("poweredOn")
                && running("Running")
                && !running("shut off")
                && !running("exited")
        );
    }

    // tests: list vms
    #[test]
    fn a_platform_that_does_not_answer_keeps_its_last_rows_and_one_that_does_loses_what_is_gone() {
        let vm = |uri: &str, platform: &str| Vm { uri: uri.into(), platform: platform.into(), seen: "t1".into(), ..Vm::default() };
        let before = Part { vms: vec![vm("a/1", "a"), vm("b/1", "b")], ..Part::default() };
        let silent = Platform { uri: "a".into(), state: "unreached".into(), ..Platform::default() };
        let answers = Platform { uri: "b".into(), state: "connected".into(), ..Platform::default() };
        let mut now = Part { platforms: vec![silent, answers], ..Part::default() };
        now.keep_unreached(&before);
        let rows: Vec<(&str, &str)> = now.vms.iter().map(|v| (v.uri.as_str(), v.seen.as_str())).collect();
        assert_eq!(rows, [("a/1", "t1")], "last seen then, and `b` said that its VM is gone");
        let gone = crate::history::diff(Some(&before), &now);
        assert!(gone.iter().all(|c| c.kind != "vm" || c.row == "b/1"), "{gone:?}");
    }

    #[test]
    fn a_collection_older_than_three_intervals_is_stale() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-11-26T21:00:00Z")
            .unwrap()
            .with_timezone(&chrono::Utc);
        let n = |node: &str, at: &str| Node {
            node: node.into(),
            collected: at.into(),
            ..Node::default()
        };
        let a = collected_ages(
            &[
                n("ao01", "2026-11-26T20:58:00Z"),
                n("ao02", "2026-11-26T20:44:00Z"),
                n("ao03", "2026-11-26T20:45:00Z"),
                n("ao04", "t1"),
                n("ao05", ""),
            ],
            now,
            300,
        );
        let got: Vec<(&str, &str, bool)> = a
            .iter()
            .map(|x| {
                (
                    x["node"].as_str().unwrap(),
                    x["age"].as_str().unwrap(),
                    x["stale"].as_bool().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![("ao01", "2m", false), ("ao02", "16m", true), ("ao03", "15m", false), ("ao04", "unknown", true)],
            "15 min is 3 × 5 min, still fresh; a time that does not read is stale; never collected is no row"
        );
        assert_eq!(a[1]["age_s"], 960);
    }
}
