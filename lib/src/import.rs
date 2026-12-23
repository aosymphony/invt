//! THE IMPORTS — what disc found and what the families export, into the
//! store as one part per import (`estm/imports/<name>.yaml`). The formats:
//!
//! | format | the file | what becomes a row |
//! |---|---|---|
//! | `estm` | an inventory: `platforms`, `vms`, `containers` (estm's own shape) | each as it is |
//! | `disc` | disc's asset records (`assets` and `relationships`, or a list of assets) | a hypervisor, a cluster, a container engine, a physical host something is `hosted_on` → a platform; a virtual machine, a cloud instance → a VM; a container, a pod → a container |
//! | `vvft` | `aoex vvft list vms --output json`, `list platforms --json` | its VMs and platforms |
//! | `vcft` | `aoex vcft list containers --output json`, `list platforms --json` | its containers and engines |
//!
//! `auto` names the format from the file. An imported platform is not
//! connected: no collector and no family reaches it until vvft, vcft or a
//! node's collector does.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::model::{type_of, Container, Part, Platform, Vm};

pub const FORMATS: &[&str] = &["auto", "estm", "disc", "vvft", "vcft", "csv", "netbox"];

fn s(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(x)) => x.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// A family's row's addresses: `addresses` (a list) and `address` (one), the
/// prefix taken off, each once; what is no IP address is left out.
fn addresses(v: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let given = v.get("addresses").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str).chain(v.get("address").and_then(Value::as_str));
    for a in given {
        let a = a.trim().split('/').next().unwrap_or("");
        if a.parse::<std::net::IpAddr>().is_ok() && !out.iter().any(|x| x == a) {
            out.push(a.to_string());
        }
    }
    out
}

fn labels(v: &Value) -> BTreeMap<String, String> {
    v.get("labels")
        .and_then(Value::as_object)
        .map(|m| {
            m.iter()
                .map(|(k, x)| {
                    (
                        k.clone(),
                        x.as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| x.to_string()),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The format of a document.
pub fn detect(v: &Value) -> &'static str {
    let first = |k: &str| {
        v.get(k)
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .cloned()
            .unwrap_or(Value::Null)
    };
    if v.get("assets").is_some()
        || v.as_array()
            .and_then(|a| a.first())
            .is_some_and(|a| a.get("kind").is_some_and(Value::is_object))
    {
        return "disc";
    }
    if first("vms").get("platform_name").is_some() || first("vms").get("host").is_some() || first("hosts").get("hypervisor").is_some() || first("hosts").get("vms_total").is_some() {
        return "vvft";
    }
    if first("containers").get("engine").is_some() || v.get("engines").is_some() {
        return "vcft";
    }
    "estm"
}

/// Read a document (JSON or YAML) as JSON.
pub fn read(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).or_else(|_| {
        serde_yaml::from_str::<Value>(text).map_err(|e| format!("neither JSON nor YAML: {e}"))
    })
}

fn not_connected(mut p: Platform, at: &str, source: &str) -> Platform {
    if p.state.is_empty() {
        p.state = "not-connected".into();
    }
    p.source = source.into();
    p.seen = at.into();
    p
}

/// An import as a part of the store: `name` names it, `at` when.
pub fn to_part(v: &Value, format: &str, name: &str, at: &str) -> Result<Part, String> {
    let format = if format == "auto" || format.is_empty() {
        detect(v)
    } else {
        format
    };
    let source = format!("import:{name}");
    let mut part = Part {
        source: source.clone(),
        at: at.into(),
        by: crate::account(),
        ..Part::default()
    };
    match format {
        "estm" => {
            let p: Part =
                serde_json::from_value(v.clone()).map_err(|e| format!("not an inventory: {e}"))?;
            part.platforms = p
                .platforms
                .into_iter()
                .map(|x| not_connected(x, at, &source))
                .collect();
            part.vms = p
                .vms
                .into_iter()
                .map(|mut x| {
                    x.source = source.clone();
                    x.seen = at.into();
                    x
                })
                .collect();
            part.containers = p
                .containers
                .into_iter()
                .map(|mut x| {
                    x.source = source.clone();
                    x.seen = at.into();
                    x
                })
                .collect();
        }
        "vvft" => {
            for p in v
                .get("platforms")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let uri = s(p, "uri");
                if uri.is_empty() {
                    continue;
                }
                part.platforms.push(not_connected(
                    Platform {
                        ptype: type_of(&uri),
                        kind: "vm".into(),
                        name: s(p, "name"),
                        cluster: s(p, "cluster"),
                        labels: labels(p),
                        reach: s(p, "reach"),
                        uri,
                        ..Platform::default()
                    },
                    at,
                    &source,
                ));
            }
            for x in v.get("vms").and_then(Value::as_array).into_iter().flatten() {
                let uri = s(x, "uri");
                if uri.is_empty() {
                    continue;
                }
                part.vms.push(Vm {
                    name: s(x, "name"),
                    platform: s(x, "platform"),
                    node: s(x, "node"),
                    state: s(x, "state"),
                    uuid: s(x, "uuid"),
                    cpus: x["cpus"].as_u64(),
                    memory_mib: x["memory_mib"].as_u64(),
                    labels: labels(x),
                    addresses: addresses(x),
                    source: source.clone(),
                    seen: at.into(),
                    uri,
                    ..Vm::default()
                });
            }
            // vvft's `list hosts`: the hosts of the platforms it reaches, with what they have
            for h in v.get("hosts").and_then(Value::as_array).into_iter().flatten() {
                let host = s(h, "host");
                if host.is_empty() {
                    continue;
                }
                part.hosts.push(crate::capacity::HostCapacity {
                    name: Some(s(h, "name")).filter(|n| !n.is_empty()).unwrap_or_else(|| host.clone()),
                    platform: s(h, "platform"),
                    cluster: s(h, "cluster"),
                    cpus: h["cpus"].as_u64().unwrap_or(0),
                    memory: h["memory_mib"].as_u64().unwrap_or(0) << 20,
                    vms_running: h["vms_running"].as_u64().unwrap_or(0),
                    maintenance: h["maintenance"] == true,
                    source: source.clone(),
                    seen: at.into(),
                    host,
                });
            }
        }
        "vcft" => {
            for p in v
                .get("platforms")
                .or_else(|| v.get("engines"))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let uri = s(p, "uri");
                if uri.is_empty() {
                    continue;
                }
                part.platforms.push(not_connected(
                    Platform {
                        ptype: type_of(&uri),
                        kind: "container".into(),
                        name: s(p, "name"),
                        labels: labels(p),
                        reach: s(p, "reach"),
                        uri,
                        ..Platform::default()
                    },
                    at,
                    &source,
                ));
            }
            for x in v
                .get("containers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let engine = s(x, "engine");
                let name = s(x, "name");
                if engine.is_empty() || name.is_empty() {
                    continue;
                }
                let ports = x["ports"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|p| p.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                part.containers.push(Container {
                    uri: format!("{engine}/{name}"),
                    image: s(x, "image"),
                    state: s(x, "state"),
                    node: s(x, "node"),
                    id: s(x, "id"),
                    pod: s(x, "pod"),
                    ports,
                    labels: labels(x),
                    platform: engine,
                    source: source.clone(),
                    seen: at.into(),
                    name,
                });
            }
        }
        "disc" => disc(v, &source, at, &mut part),
        other => return Err(format!("{other}: a format is {}", FORMATS.join(", "))),
    }
    Ok(part)
}

/// disc's kind of an asset as `category/kind` (`compute/virtual_machine`).
fn kind_of(a: &Value) -> String {
    match a.get("kind") {
        Some(Value::Object(k)) => format!(
            "{}/{}",
            k.get("category").and_then(Value::as_str).unwrap_or(""),
            k.get("kind")
                .map(|x| x
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| x.to_string()))
                .unwrap_or_default()
        ),
        Some(Value::String(k)) => k.replace(':', "/"),
        _ => String::new(),
    }
    .to_ascii_lowercase()
}

/// The product a platform asset is (its tags or meta name it), for its URI's scheme.
fn product_of(a: &Value) -> String {
    const KNOWN: &[&str] = &[
        "vsphere",
        "proxmox",
        "hyperv",
        "nutanix",
        "opennebula",
        "kubevirt",
        "harvester",
        "openshift",
        "xcpng",
        "ovirt",
        "incus",
        "libvirt",
        "kubernetes",
        "docker",
        "podman",
        "openstack",
    ];
    let text = format!(
        "{} {} {}",
        a.get("tags").map(Value::to_string).unwrap_or_default(),
        a.get("meta").map(Value::to_string).unwrap_or_default(),
        s(a, "class")
    )
    .to_ascii_lowercase();
    KNOWN
        .iter()
        .find(|k| text.contains(*k))
        .map(|k| k.to_string())
        .unwrap_or_else(|| "unknown".into())
}

fn disc(v: &Value, source: &str, at: &str, part: &mut Part) {
    let assets: Vec<Value> = v
        .get("assets")
        .and_then(Value::as_array)
        .or_else(|| v.as_array())
        .cloned()
        .unwrap_or_default();
    let rels: Vec<Value> = v
        .get("relationships")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let id = |a: &Value| {
        a.get("id")
            .map(|i| {
                i.as_str()
                    .map(str::to_string)
                    .unwrap_or_else(|| i.to_string())
            })
            .unwrap_or_default()
    };
    let by_id: BTreeMap<String, &Value> = assets.iter().map(|a| (id(a), a)).collect();
    // what each asset is hosted on
    let mut host: BTreeMap<String, String> = BTreeMap::new();
    for r in &rels {
        let k = s(r, "kind").to_ascii_lowercase();
        if k == "hosted_on" || k == "contained_in" {
            host.insert(
                r.get("from")
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| x.to_string())
                    })
                    .unwrap_or_default(),
                r.get("to")
                    .map(|x| {
                        x.as_str()
                            .map(str::to_string)
                            .unwrap_or_else(|| x.to_string())
                    })
                    .unwrap_or_default(),
            );
        }
    }
    let is_vm = |k: &str| {
        k.ends_with("/virtual_machine") || k.ends_with("/cloud_instance") || k.ends_with("/vm")
    };
    let is_ct = |k: &str| k.ends_with("/container") || k.ends_with("/pod");
    let is_platform = |k: &str| {
        ["hypervisor", "cluster", "engine", "manager", "vcenter"]
            .iter()
            .any(|w| k.contains(w))
    };
    let mut platforms: BTreeMap<String, Platform> = BTreeMap::new();
    let platform_of = |a: &Value, kind: &str| -> Platform {
        let product = product_of(a);
        let name = s(a, "name");
        let uri = a
            .get("meta")
            .and_then(|m| m.get("uri").or_else(|| m.get("endpoint")))
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| format!("{product}://{name}"));
        Platform {
            ptype: type_of(&uri),
            kind: kind.into(),
            name,
            uri,
            ..Platform::default()
        }
    };
    for a in &assets {
        let k = kind_of(a);
        if is_platform(&k) && !is_vm(&k) && !is_ct(&k) {
            let kind =
                if k.contains("container") || k.contains("kubernetes") || k.contains("engine") {
                    "container"
                } else {
                    "vm"
                };
            let p = platform_of(a, kind);
            platforms.insert(id(a), p);
        }
    }
    for a in &assets {
        let k = kind_of(a);
        let (vm, ct) = (is_vm(&k), is_ct(&k));
        if !vm && !ct {
            continue;
        }
        let kind = if vm { "vm" } else { "container" };
        let hid = host.get(&id(a)).cloned().unwrap_or_default();
        let plat = match platforms.get(&hid) {
            Some(p) => p.clone(),
            None => match by_id.get(&hid) {
                Some(h) => {
                    let p = platform_of(h, kind);
                    platforms.insert(hid.clone(), p.clone());
                    p
                }
                None => {
                    let p = Platform {
                        uri: format!("{}://unknown", product_of(a)),
                        ptype: product_of(a),
                        kind: kind.into(),
                        name: "unknown".into(),
                        ..Platform::default()
                    };
                    platforms.insert(format!("unknown-{kind}-{}", p.uri), p.clone());
                    p
                }
            },
        };
        let name = s(a, "name");
        let meta = a.get("meta").cloned().unwrap_or(Value::Null);
        let mut lbl: BTreeMap<String, String> = BTreeMap::new();
        for t in a
            .get("tags")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            match t.split_once('=') {
                Some((k, v)) => lbl.insert(k.to_string(), v.to_string()),
                None => lbl.insert(t.to_string(), String::new()),
            };
        }
        if vm {
            part.vms.push(Vm {
                uri: format!("{}/{name}", plat.uri),
                name,
                platform: plat.uri.clone(),
                state: s(&meta, "state"),
                cpus: meta["cpu_count"].as_u64(),
                memory_mib: meta["memory_mib"]
                    .as_u64()
                    .or_else(|| meta["memory_bytes"].as_u64().map(|b| b / 1_048_576)),
                labels: lbl,
                source: source.into(),
                seen: at.into(),
                ..Vm::default()
            });
        } else {
            part.containers.push(Container {
                uri: format!("{}/{name}", plat.uri),
                name,
                platform: plat.uri.clone(),
                image: s(&meta, "image"),
                state: s(&meta, "state"),
                labels: lbl,
                source: source.into(),
                seen: at.into(),
                ..Container::default()
            });
        }
    }
    part.platforms = platforms
        .into_values()
        .map(|p| not_connected(p, at, source))
        .collect();
    part.platforms.sort_by(|a, b| a.uri.cmp(&b.uri));
    part.platforms.dedup_by(|a, b| a.uri == b.uri);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // tests: import findings
    #[test]
    fn disc_findings_become_platforms_vms_and_containers() {
        let v = json!({
            "assets": [
                {"id": "h1", "kind": {"category": "other", "kind": {"category": "virtualization", "kind": "hypervisor"}}, "name": "vc1", "tags": ["vsphere"], "meta": {"uri": "vsphere://vc1/dc1"}},
                {"id": "v1", "kind": {"category": "compute", "kind": "virtual_machine"}, "name": "erp01", "tags": ["env=prod"], "meta": {"cpu_count": 4, "memory_bytes": 8589934592u64, "state": "poweredOn"}},
                {"id": "v2", "kind": {"category": "compute", "kind": "virtual_machine"}, "name": "orphan", "tags": ["proxmox"], "meta": {}},
                {"id": "c1", "kind": {"category": "compute", "kind": "container"}, "name": "web", "meta": {"image": "nginx:1", "state": "running"}},
                {"id": "k", "kind": {"category": "compute", "kind": "physical_host"}, "name": "dock1", "tags": ["docker"], "meta": {}}
            ],
            "relationships": [{"from": "v1", "to": "h1", "kind": "hosted_on"}, {"from": "c1", "to": "k", "kind": "hosted_on"}]
        });
        assert_eq!(detect(&v), "disc");
        let p = to_part(&v, "auto", "disc-dc1", "t").unwrap();
        assert_eq!(p.source, "import:disc-dc1");
        let erp = p.vms.iter().find(|x| x.name == "erp01").unwrap();
        assert_eq!(
            (erp.uri.as_str(), erp.cpus, erp.memory_mib),
            ("vsphere://vc1/dc1/erp01", Some(4), Some(8192))
        );
        assert_eq!(erp.labels.get("env").map(String::as_str), Some("prod"));
        assert_eq!(p.containers[0].uri, "docker://dock1/web");
        let uris: Vec<&str> = p.platforms.iter().map(|x| x.uri.as_str()).collect();
        assert_eq!(
            uris,
            vec!["docker://dock1", "proxmox://unknown", "vsphere://vc1/dc1"]
        );
        assert!(
            p.platforms.iter().all(|x| x.state == "not-connected"),
            "an imported platform is not connected"
        );
    }

    // tests: import findings
    #[test]
    fn the_families_exports_are_read_as_they_list() {
        let vv = json!({"vms": [{"uri": "proxmox://pve9:8006/pve9/qemu/101", "name": "lab-a", "platform": "proxmox://pve9:8006/pve9", "platform_name": "pve9", "node": "ao01", "state": "running", "cpus": 2, "memory_mib": 4096, "labels": {"lab": "anna"}, "address": "10.0.4.17", "addresses": ["10.0.4.17/24", "fe80::1", "not-an-ip"]}]});
        assert_eq!(detect(&vv), "vvft");
        assert_eq!(to_part(&vv, "auto", "vvft-ao01", "t").unwrap().vms[0].addresses, ["10.0.4.17", "fe80::1"], "its address searched: each once, no prefix, no word");
        let p = to_part(&vv, "auto", "vvft-ao01", "t").unwrap();
        assert_eq!(
            (p.vms[0].node.as_str(), p.vms[0].labels["lab"].as_str()),
            ("ao01", "anna")
        );
        let vc = json!({"containers": [{"engine": "kubernetes://kind-lab:16443", "name": "api-1/api", "image": "x", "state": "running", "node": "kind-lab", "ports": ["0.0.0.0:80->80/tcp"]}]});
        assert_eq!(detect(&vc), "vcft");
        let p = to_part(&vc, "auto", "vcft", "t").unwrap();
        assert_eq!(p.containers[0].uri, "kubernetes://kind-lab:16443/api-1/api");
        let pl =
            json!({"platforms": [{"uri": "vsphere://vc1/dc1", "name": "vc1", "cluster": "dc"}]});
        assert_eq!(
            to_part(&pl, "vvft", "x", "t").unwrap().platforms[0].kind,
            "vm"
        );
    }

    // tests: import findings
    #[test]
    fn estm_shape_and_a_wrong_format() {
        let v = json!({"platforms": [{"uri": "xen://h1", "name": "h1", "kind": "vm"}], "vms": [{"uri": "xen://h1/a", "name": "a", "platform": "xen://h1"}]});
        assert_eq!(detect(&v), "estm");
        let p = to_part(&v, "auto", "x", "t").unwrap();
        assert_eq!(
            (p.platforms[0].state.as_str(), p.vms[0].source.as_str()),
            ("not-connected", "import:x")
        );
        assert!(to_part(&v, "csv", "x", "t")
            .unwrap_err()
            .contains("a format is"));
        assert!(read("a: [1").is_err());
        assert_eq!(read("a: 1").unwrap()["a"], 1);
    }
}
