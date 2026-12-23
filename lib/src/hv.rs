//! THE HYPERVISOR MANAGERS READ DIRECTLY — the registered VM platforms
//! beyond the own nodes (Proxmox VE, vSphere, Nutanix, a remote libvirt …)
//! read by `collect node` through vvft's providers, read only: `aoex vvft
//! list vms --platform <uri> --output json` and `list hosts --platform
//! <uri> --output json` — vvft speaks each platform's API with the
//! credentials the registry names by reference; estm never holds one.
//!
//! | estm.collect.hypervisors | which platforms this node reads |
//! |---|---|
//! | `off` (default) | none: they come by an import (`import findings --format vvft`) |
//! | `reach` | those whose `reach` is this node |
//! | `all` | every registered VM platform beyond the own nodes |
//!
//! Each platform read is connected (the collector of this node), its VMs
//! rows of the collection, its hosts hosts beyond the own nodes in `list
//! capacity`; one that does not answer is `unreached` with vvft's reason.

use serde_json::Value;

use crate::capacity::HostCapacity;
use crate::collect::Runner;
use crate::model::{Platform, Vm};
use crate::settings::Settings;

/// The platforms this node reads by the setting.
pub fn targets(registered: &[Platform], s: &Settings, node: &str) -> Vec<Platform> {
    let mode = s.get("estm.collect.hypervisors").trim().to_ascii_lowercase();
    registered
        .iter()
        .filter(|p| p.kind == "vm" && !p.uri.contains("+node://"))
        .filter(|p| match mode.as_str() {
            "all" => true,
            "reach" => p.reach == node,
            _ => false,
        })
        .cloned()
        .collect()
}

/// The program and the first words of vvft's reads: the setting
/// estm.collect.vvft-program, else `aoex vvft`.
fn program(s: &Settings) -> (String, Vec<String>) {
    let p = s.get("estm.collect.vvft-program");
    if p.trim().is_empty() {
        ("aoex".into(), vec!["vvft".into()])
    } else {
        (p.trim().to_string(), vec![])
    }
}

/// THE PLATFORMS READ through vvft: their platform rows (connected or
/// unreached), their VMs, their hosts.
pub fn collect(r: &dyn Runner, registered: &[Platform], s: &Settings, node: &str, at: &str) -> (Vec<Platform>, Vec<Vm>, Vec<HostCapacity>) {
    let (prog, head) = program(s);
    let source = format!("collect:{node}");
    let (mut ps, mut vs, mut hs) = (Vec::new(), Vec::new(), Vec::new());
    for p in targets(registered, s, node) {
        let read = |what: &str| -> Result<Value, String> {
            let mut args: Vec<&str> = head.iter().map(String::as_str).collect();
            args.extend(["list", what, "--platform", p.uri.as_str(), "--output", "json"]);
            let out = r.run(&prog, &args)?;
            serde_json::from_str(&out).map_err(|e| format!("vvft list {what}: not JSON: {e}"))
        };
        let got = read("vms").and_then(|v| read("hosts").map(|h| (v, h)));
        let mut row = Platform { source: source.clone(), seen: at.into(), ..p.clone() };
        match got {
            Ok((v, h)) => {
                // vvft names a platform it could not reach in its answer
                let unreached = v["unreached"].as_array().into_iter().flatten().find(|u| u["platform"] == p.uri.as_str()).map(|u| u["reason"].as_str().unwrap_or("not reached").to_string());
                if let Some(why) = unreached {
                    row.state = "unreached".into();
                    row.reason = format!("vvft: {why}");
                    ps.push(row);
                    continue;
                }
                let mut doc = serde_json::json!({ "vms": v["vms"], "hosts": h["hosts"] });
                if doc["vms"].is_null() {
                    doc["vms"] = serde_json::json!([]);
                }
                match crate::import::to_part(&doc, "vvft", "x", at) {
                    Ok(part) => {
                        row.state = "connected".into();
                        row.reason.clear();
                        vs.extend(part.vms.into_iter().filter(|x| x.platform == p.uri || x.platform.is_empty()).map(|mut x| {
                            x.platform = p.uri.clone();
                            x.source = source.clone();
                            x
                        }));
                        hs.extend(part.hosts.into_iter().map(|mut x| {
                            if x.platform.is_empty() {
                                x.platform = p.uri.clone();
                            }
                            x.source = source.clone();
                            x
                        }));
                        ps.push(row);
                    }
                    Err(e) => {
                        row.state = "unreached".into();
                        row.reason = format!("vvft's answer: {e}");
                        ps.push(row);
                    }
                }
            }
            Err(why) => {
                row.state = "unreached".into();
                row.reason = why;
                ps.push(row);
            }
        }
    }
    (ps, vs, hs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::fake::Fake;

    fn reg() -> Vec<Platform> {
        let p = |uri: &str, reach: &str| Platform { uri: uri.into(), kind: "vm".into(), reach: reach.into(), name: "x".into(), ..Platform::default() };
        vec![p("proxmox://pve1:8006/pve1", "ao01"), p("vsphere://vc1/DC1", "ao02"), p("libvirt+node://ao01/system", ""), Platform { kind: "container".into(), ..p("podman://h", "ao01") }]
    }

    // tests: collect node
    #[test]
    fn the_setting_names_which_platforms_this_node_reads() {
        let mut s = Settings::default();
        assert!(targets(&reg(), &s, "ao01").is_empty(), "off by default");
        s.set("estm.collect.hypervisors", "reach");
        assert_eq!(targets(&reg(), &s, "ao01").iter().map(|p| p.uri.as_str()).collect::<Vec<_>>(), ["proxmox://pve1:8006/pve1"]);
        s.set("estm.collect.hypervisors", "all");
        assert_eq!(targets(&reg(), &s, "ao03").len(), 2, "never a node's own libvirt, never an engine");
    }

    // tests: collect node
    #[test]
    fn a_platform_is_read_through_vvft_and_one_not_answering_is_unreached() {
        let mut s = Settings::default();
        s.set("estm.collect.hypervisors", "all");
        let vms = r#"{"vms":[{"uri":"proxmox://pve1:8006/pve1/101","name":"db01","platform":"proxmox://pve1:8006/pve1","node":"pve1","state":"running","cpus":2,"memory_mib":4096,"platform_name":"pve1"}],"unreached":[]}"#;
        let hosts = r#"{"hosts":[{"host":"proxmox://pve1:8006/pve1","name":"pve1","platform":"proxmox://pve1:8006/pve1","cpus":16,"memory_mib":65536,"vms_running":1,"hypervisor":"proxmox"}]}"#;
        let r = Fake::default()
            .on("aoex vvft list vms --platform proxmox://pve1:8006/pve1 --output json", vms)
            .on("aoex vvft list hosts --platform proxmox://pve1:8006/pve1 --output json", hosts)
            .on("aoex vvft list vms --platform vsphere://vc1/DC1 --output json", r#"{"vms":[],"unreached":[{"platform":"vsphere://vc1/DC1","reason":"401 Unauthorized"}]}"#)
            .on("aoex vvft list hosts --platform vsphere://vc1/DC1 --output json", r#"{"hosts":[]}"#);
        let (p, v, h) = collect(&r, &reg(), &s, "ao01", "t");
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].state.as_str(), p[0].source.as_str()), ("connected", "collect:ao01"));
        assert_eq!((p[1].state.as_str(), p[1].reason.as_str()), ("unreached", "vvft: 401 Unauthorized"));
        assert_eq!((v[0].name.as_str(), v[0].cpus, v[0].source.as_str()), ("db01", Some(2), "collect:ao01"));
        assert_eq!((h[0].cpus, h[0].memory), (16, 65536 << 20));
        s.set("estm.collect.vvft-program", "/x/vvft-standin");
        let r = Fake::default().fails("/x/vvft-standin list vms --platform proxmox://pve1:8006/pve1 --output json", "no answer");
        let (p, _, _) = collect(&r, &reg()[..1], &s, "ao01", "t");
        assert_eq!(p[0].state, "unreached");
    }
}
