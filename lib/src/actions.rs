//! THE ACTIONS ON A ROW — what each INSTALLED family offers for it, through
//! its normal command (`aoex <family> <command>`): rights, four eyes and
//! the dry run are the family's, unchanged. A family that is not installed
//! is one entry `{family, needs: true, hint}` with the command that
//! installs it — the row never pretends.
//!
//! An action: `family`, `command` (the family's command path, which is its
//! card's name), `params` (the card's variables the row fills), `ask` (the
//! musts the row cannot fill — the GUI asks for them), `read` (it changes
//! nothing), `line` (the command as typed).

use std::path::Path;

use serde_json::{json, Value};

/// The families whose commands the rows offer.
pub const FAMILIES: &[&str] = &[
    "vvft", "vcft", "prot", "cert", "safe", "idnt", "iris", "user", "disc",
];

/// THE FAMILIES INSTALLED HERE — the fleet's rule (ao-clap rights): `ao`
/// and every family subtree under AO_HOME. `None` when AO_HOME holds no
/// family at all (a development checkout): every family then counts
/// installed.
pub fn installed_families(ao_home: &Path) -> Option<Vec<String>> {
    const NOT: &[&str] = &[
        "bin", "config", "data", "docs", "lib", "logs", "man", "run", "share", "specs", "tmp",
        "cache", "state", "etc", "var", "home", "work",
    ];
    let rd = std::fs::read_dir(ao_home).ok()?;
    let mut out: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .filter(|n| {
            (2..=6).contains(&n.len())
                && n.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                && !NOT.contains(&n.as_str())
        })
        .collect();
    if out.is_empty() {
        return None;
    }
    if !out.iter().any(|f| f == "ao") {
        out.push("ao".into());
    }
    out.sort();
    Some(out)
}

/// Is a family installed (`None`: a development checkout, every family is)?
pub fn is_installed(installed: &Option<Vec<String>>, family: &str) -> bool {
    installed
        .as_ref()
        .is_none_or(|l| l.iter().any(|f| f == family))
}

/// The hint of a family that is not installed.
pub fn install_hint(family: &str) -> String {
    format!("aoex install {family}")
}

fn act(family: &str, command: &str, params: &[(&str, &str)], ask: &[&str], read: bool) -> Value {
    let p: serde_json::Map<String, Value> = params
        .iter()
        .map(|(k, v)| (k.to_string(), json!(v)))
        .collect();
    let mut line = format!("aoex {family} {command}");
    for (k, v) in params {
        line.push_str(&format!(
            " --{} {}",
            k.to_ascii_lowercase().replace('_', "-"),
            quote(v)
        ));
    }
    for k in ask {
        line.push_str(&format!(
            " --{} <{}>",
            k.to_ascii_lowercase().replace('_', "-"),
            k
        ));
    }
    json!({ "family": family, "command": command, "params": p, "ask": ask, "read": read, "line": line })
}

fn quote(v: &str) -> String {
    if v.chars()
        .all(|c| c.is_ascii_alphanumeric() || "-_./:@+=".contains(c))
    {
        v.to_string()
    } else {
        format!("'{}'", v.replace('\'', "'\\''"))
    }
}

fn needs(family: &str) -> Value {
    json!({ "family": family, "needs": true, "hint": install_hint(family) })
}

/// The offers of the families for one row, the families not installed
/// once each.
fn offer(installed: &Option<Vec<String>>, wanted: Vec<(&str, Vec<Value>)>) -> Vec<Value> {
    let mut out = Vec::new();
    for (fam, acts) in wanted {
        if is_installed(installed, fam) {
            out.extend(acts);
        } else if !out.iter().any(|a: &Value| a["family"] == fam) {
            out.push(needs(fam));
        }
    }
    out
}

/// The actions on a VM row (`acts`: what its class allows — none · restart · all).
pub fn for_vm(installed: &Option<Vec<String>>, uri: &str, state: &str, acts: &str) -> Vec<Value> {
    let t = [("TARGET", uri)];
    let mut vv = vec![act("vvft", "show vm", &t, &[], true)];
    if acts != "none" {
        if crate::model::running(state) {
            vv.push(act("vvft", "restart vm", &t, &[], false));
            if acts == "all" {
                vv.push(act("vvft", "stop vm", &t, &[], false));
            }
            vv.push(act("vvft", "open console", &t, &[], false));
        } else {
            vv.push(act("vvft", "start vm", &t, &[], false));
        }
        if acts == "all" {
            vv.push(act("vvft", "create snapshot", &t, &[], false));
        }
    }
    // a backup is vvft's `backup vm` over prot: both families installed
    let mut pr = Vec::new();
    if acts == "all" && is_installed(installed, "vvft") {
        let mut b = act("vvft", "backup vm", &t, &[], false);
        b["with"] = json!(["prot"]);
        pr.push(b);
    }
    offer(installed, vec![("vvft", vv), ("prot", pr)])
}

/// The actions on a container row.
pub fn for_container(
    installed: &Option<Vec<String>>,
    uri: &str,
    state: &str,
    acts: &str,
) -> Vec<Value> {
    let t = [("TARGET", uri)];
    let mut vc = vec![
        act("vcft", "show container", &t, &[], true),
        act("vcft", "logs container", &t, &[], true),
    ];
    if acts != "none" {
        if crate::model::running(state) {
            vc.push(act("vcft", "restart container", &t, &[], false));
            if acts == "all" {
                vc.push(act("vcft", "stop container", &t, &[], false));
            }
        } else {
            vc.push(act("vcft", "start container", &t, &[], false));
        }
    }
    offer(installed, vec![("vcft", vc)])
}

/// The actions on a platform row: the family that manages its kind; a
/// platform not connected offers its registration (vvft / vcft) and its
/// discovery (disc).
pub fn for_platform(
    installed: &Option<Vec<String>>,
    uri: &str,
    kind: &str,
    ptype: &str,
    connected: bool,
) -> Vec<Value> {
    let fam = if kind == "container" { "vcft" } else { "vvft" };
    let t = [("TARGET", uri)];
    let show = if fam == "vvft" {
        "show platform"
    } else {
        "show engine"
    };
    let mut f = vec![
        act(fam, show, &t, &[], true),
        act(fam, "verify platform", &t, &[], true),
    ];
    let mut want = Vec::new();
    if !connected {
        f = vec![act(fam, "add platform", &t, &[], false)];
        let k = if kind == "container" { "ctr" } else { "virt" };
        want.push((
            "disc",
            vec![act(
                "disc",
                "discover",
                &[("KIND", k), ("PRODUCT", ptype)],
                &["CONFIG"],
                true,
            )],
        ));
    }
    want.insert(0, (fam, f));
    offer(installed, want)
}

/// The actions on a security row.
pub fn for_security(installed: &Option<Vec<String>>, kind: &str, row: &Value) -> Vec<Value> {
    let mut want: Vec<(&str, Vec<Value>)> = Vec::new();
    let st = |k: &str| row[k]["state"].as_str().unwrap_or("").to_string();
    want.push(("cert", vec![act("cert", "show expiry", &[], &[], true)]));
    if matches!(st("certificates").as_str(), "expiring" | "expired") {
        if let Some(id) = row["certificates"]["certificate"].as_str() {
            want[0]
                .1
                .push(act("cert", "renew certificate", &[("ID", id)], &[], false));
        }
    }
    if kind == "node" {
        let mut s = vec![act("safe", "list secrets", &[], &[], true)];
        if st("secrets") == "found" {
            s.push(act(
                "safe",
                "move secrets",
                &[("DRY_RUN", "true")],
                &[],
                true,
            ));
        }
        want.push(("safe", s));
        want.push(("idnt", vec![act("idnt", "show assurance", &[], &[], true)]));
        want.push((
            "user",
            vec![act("user", "check break-glass", &[], &[], true)],
        ));
    }
    offer(installed, want)
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: list vms
    #[test]
    fn installed_is_the_family_subtrees_under_ao_home() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(installed_families(&d.path().join("none")), None);
        std::fs::create_dir_all(d.path().join("bin")).unwrap();
        std::fs::create_dir_all(d.path().join("config")).unwrap();
        assert_eq!(
            installed_families(d.path()),
            None,
            "no family: a development estate"
        );
        for f in ["invt", "vvft"] {
            std::fs::create_dir_all(d.path().join(f)).unwrap();
        }
        assert_eq!(
            installed_families(d.path()).unwrap(),
            vec!["ao", "invt", "vvft"]
        );
    }

    // tests: list vms
    #[test]
    fn a_missing_family_is_one_needs_entry_with_its_install_hint() {
        let only_vvft = Some(vec![
            "ao".to_string(),
            "invt".to_string(),
            "vvft".to_string(),
        ]);
        let a = for_vm(
            &only_vvft,
            "libvirt+node://ao01/system/web01",
            "running",
            "all",
        );
        assert!(a.iter().any(|x| x["command"] == "restart vm"
            && x["params"]["TARGET"] == "libvirt+node://ao01/system/web01"));
        let n: Vec<&Value> = a.iter().filter(|x| x["needs"] == true).collect();
        assert_eq!(n.len(), 1);
        assert_eq!(
            (n[0]["family"].as_str(), n[0]["hint"].as_str()),
            (Some("prot"), Some("aoex install prot"))
        );
        let c = for_container(&only_vvft, "podman+node://ao02/system/x", "running", "all");
        assert_eq!(
            c,
            vec![json!({ "family": "vcft", "needs": true, "hint": "aoex install vcft" })]
        );
    }

    // tests: list containers
    #[test]
    fn a_read_only_row_offers_reads_only() {
        let all = None;
        let c = for_container(
            &all,
            "podman+node://ao02/system/ceph-mon",
            "running",
            "none",
        );
        assert!(c.iter().all(|x| x["read"] == true), "{c:?}");
        let v = for_vm(&all, "libvirt+node://ao01/system/a", "shut off", "all");
        assert!(v.iter().any(|x| x["command"] == "start vm"));
        let b = v.iter().find(|x| x["command"] == "backup vm").unwrap();
        assert_eq!(
            (b["family"].as_str(), b["with"][0].as_str()),
            (Some("vvft"), Some("prot"))
        );
        assert_eq!(
            b["line"],
            "aoex vvft backup vm --target libvirt+node://ao01/system/a"
        );
        let c = for_vm(&all, "libvirt+node://ao01/system/a", "running", "none");
        assert!(c.iter().all(|x| x["read"] == true), "a read-only VM: {c:?}");
    }

    // tests: list platforms
    #[test]
    fn a_platform_not_connected_offers_its_registration_and_discovery() {
        let p = for_platform(
            &Some(vec!["ao".into(), "invt".into()]),
            "vsphere://vc1/dc1",
            "vm",
            "vsphere",
            false,
        );
        let fams: Vec<&str> = p.iter().map(|x| x["family"].as_str().unwrap()).collect();
        assert_eq!(fams, vec!["vvft", "disc"]);
        assert!(p.iter().all(|x| x["needs"] == true));
        let p = for_platform(&None, "vsphere://vc1/dc1", "vm", "vsphere", false);
        assert_eq!(p[0]["command"], "add platform");
        assert_eq!(p[1]["params"]["KIND"], "virt");
    }
}
