//! THE COVERAGE OF A ROW — is every VM and container backed up, watched,
//! certified and owned? Read only from what the families keep on this
//! node; each missing one is a finding with the command that closes it,
//! each family not installed an honest `unknown — needs <family>`.
//!
//! | aspect | covered when | read from |
//! |---|---|---|
//! | `backup` | a prot policy has an entry whose `source` names the row (its URI or name) | `$AO_DATA/prot/policies/*.yaml` |
//! | `monitoring` | moni's estate or its assets name the row | `$AO_DATA/moni/estate.yaml`, `$AO_DATA/moni/assets.json` |
//! | `certificate` | cert's inventory has a certificate naming the row | `$AO_DATA/cert/inventory/` (the security table's reading) |
//! | `owner` | the row has an owner (a lab's, a label's, the overlay's) | the row |

use serde_json::{json, Value};

use crate::actions::{install_hint, is_installed};
use crate::security::{self, Cert};
use crate::Roots;

/// The aspects, in their order.
pub const ASPECTS: &[&str] = &["backup", "monitoring", "certificate", "owner"];

/// What the families keep, read once per listing.
pub struct Sources {
    /// prot's policies: (policy name, the sources of its entries); Err = why none can be read
    pub backup: Result<Vec<(String, Vec<String>)>, String>,
    /// moni's estate and assets as text
    pub monitoring: Result<String, String>,
    pub certs: Result<Vec<Cert>, String>,
}

impl Sources {
    pub fn read(roots: &Roots, installed: &Option<Vec<String>>) -> Sources {
        let inst = |f: &str| is_installed(installed, f);
        Sources {
            backup: prot_policies(roots, &inst),
            monitoring: moni_text(roots, &inst),
            certs: security::certs(roots, &inst),
        }
    }
}

fn prot_policies(roots: &Roots, inst: &dyn Fn(&str) -> bool) -> Result<Vec<(String, Vec<String>)>, String> {
    if !inst("prot") {
        return Err("unknown — needs prot".into());
    }
    let dir = roots.data.join("prot").join("policies");
    let mut out = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml" || x == "yml"))
        .collect();
    files.sort();
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let Ok(v) = serde_yaml::from_str::<Value>(&text) else { continue };
        let name = v["name"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| f.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string());
        let sources = v["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["source"].as_str().map(str::to_string))
            .collect();
        out.push((name, sources));
    }
    Ok(out)
}

fn moni_text(roots: &Roots, inst: &dyn Fn(&str) -> bool) -> Result<String, String> {
    if !inst("moni") {
        return Err("unknown — needs moni".into());
    }
    let d = roots.data.join("moni");
    let mut t = String::new();
    for f in ["estate.yaml", "assets.json"] {
        t += &std::fs::read_to_string(d.join(f)).unwrap_or_default();
    }
    if t.is_empty() {
        return Err("unknown — moni watches nothing yet (no $AO_DATA/moni/estate.yaml)".into());
    }
    Ok(t)
}

/// Does a policy entry's source name the row: its URI, or its name as a
/// whole word at the source's end (`vm:web01`, `libvirt+node://ao01/system/web01`)?
fn names(source: &str, uri: &str, name: &str) -> bool {
    source == uri
        || source.ends_with(&format!("/{uri}"))
        || (!name.is_empty()
            && (source == name || [":", "/", "="].iter().any(|s| source.ends_with(&format!("{s}{name}")))))
}

/// Does a text name the row as a whole word (its URI, else its name)?
fn word_in(text: &str, uri: &str, name: &str) -> bool {
    if text.contains(uri) {
        return true;
    }
    if name.is_empty() {
        return false;
    }
    text.match_indices(name).any(|(i, _)| {
        let before = text[..i].chars().next_back();
        let after = text[i + name.len()..].chars().next();
        let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        edge(before) && edge(after)
    })
}

/// The coverage of one listing row (`kind`, `uri`, `name`, `owner`):
/// per aspect `{state: covered | missing | unknown, text, fix?}` and
/// `missing`: the aspects not covered.
pub fn row(r: &Value, src: &Sources) -> Value {
    let uri = r["uri"].as_str().unwrap_or("");
    let name = r["name"].as_str().unwrap_or("");
    let kind = r["kind"].as_str().unwrap_or("vm");
    let unknown = |why: &str, fam: &str| json!({ "state": "unknown", "text": why, "fix": install_hint(fam) });
    let backup = match &src.backup {
        Err(why) => unknown(why, "prot"),
        Ok(pols) => match pols.iter().find(|(_, s)| s.iter().any(|s| names(s, uri, name))) {
            Some((p, _)) => json!({ "state": "covered", "text": format!("prot policy {p}") }),
            None => json!({ "state": "missing", "text": "no prot policy names it", "fix": if kind == "vm" {
                format!("aoex vvft backup vm --target {uri}")
            } else {
                format!("aoex prot set policy --name <policy> (an entry with source {uri})")
            } }),
        },
    };
    let monitoring = match &src.monitoring {
        Err(why) => unknown(why, "moni"),
        Ok(t) if word_in(t, uri, name) => json!({ "state": "covered", "text": "in moni's estate" }),
        Ok(_) => json!({ "state": "missing", "text": "moni does not watch it", "fix": "add it to moni's estate (aoex moni … --assets, estate.yaml)" }),
    };
    let certificate = {
        let c = security::cert_cell(&src.certs, name, 30, chrono::Utc::now());
        match c["state"].as_str().unwrap_or("") {
            "unknown" if src.certs.is_err() => unknown(c["text"].as_str().unwrap_or(""), "cert"),
            "none" => json!({ "state": "missing", "text": "no certificate recorded", "fix": "aoex cert import certificate" }),
            _ => json!({ "state": "covered", "text": c["text"] }),
        }
    };
    let owner = match r["owner"].as_str().filter(|o| !o.is_empty()) {
        Some(o) => json!({ "state": "covered", "text": o }),
        None => json!({ "state": "missing", "text": "no owner", "fix": format!("aoex estm set owner --row {uri} --owner <owner>") }),
    };
    let cells = [("backup", backup), ("monitoring", monitoring), ("certificate", certificate), ("owner", owner)];
    let missing: Vec<&str> = cells.iter().filter(|(_, c)| c["state"] == "missing").map(|(a, _)| *a).collect();
    let mut out = json!({
        "kind": kind, "uri": uri, "name": name, "node": r["node"], "class": r["class"], "owner": r["owner"],
        "missing": missing,
    });
    for (a, c) in cells {
        out[a] = c;
    }
    out
}

/// The findings of the rows: one per missing aspect, with its fix.
pub fn findings(rows: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for r in rows {
        for a in ASPECTS {
            if r[*a]["state"] == "missing" {
                out.push(json!({ "target": r["uri"], "kind": r["kind"], "node": r["node"], "aspect": a, "finding": r[*a]["text"], "fix": r[*a]["fix"] }));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(backup: Result<Vec<(String, Vec<String>)>, String>, moni: Result<String, String>) -> Sources {
        Sources { backup, monitoring: moni, certs: Err("unknown — needs cert".into()) }
    }

    // tests: list coverage
    #[test]
    fn each_aspect_is_covered_missing_or_unknown_with_its_fix() {
        let r = json!({ "kind": "vm", "uri": "libvirt+node://n1/system/web01", "name": "web01", "node": "n1", "owner": "" });
        let s = src(Ok(vec![("daily".into(), vec!["libvirt+node://n1/system/web01".into()])]), Ok("assets:\n- name: db01\n".into()));
        let c = row(&r, &s);
        assert_eq!(c["backup"]["state"], "covered");
        assert_eq!(c["backup"]["text"], "prot policy daily");
        assert_eq!(c["monitoring"]["state"], "missing", "{c}");
        assert_eq!(c["certificate"]["state"], "unknown");
        assert_eq!(c["certificate"]["fix"], "aoex install --family cert");
        assert_eq!(c["owner"]["fix"], "aoex estm set owner --row libvirt+node://n1/system/web01 --owner <owner>");
        assert_eq!(c["missing"], json!(["monitoring", "owner"]));
        let f = findings(&[c]);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0]["aspect"], "monitoring");
    }

    // tests: list coverage
    #[test]
    fn a_name_counts_only_as_a_whole_word_and_a_family_not_installed_is_unknown() {
        assert!(word_in("- name: web01\n", "x://u", "web01"));
        assert!(!word_in("- name: web010\n", "x://u", "web01"));
        assert!(!word_in("my-web01", "x://u", "web01"));
        assert!(names("vm:web01", "x://h/web01", "web01") && names("x://h/web01", "x://h/web01", "web01"));
        assert!(!names("vm:web012", "x://h/web01", "web01"));
        let r = json!({ "kind": "container", "uri": "podman+node://n1/system/db", "name": "db", "owner": "anna" });
        let c = row(&r, &src(Err("unknown — needs prot".into()), Err("unknown — needs moni".into())));
        assert_eq!((c["backup"]["state"].as_str(), c["monitoring"]["state"].as_str(), c["owner"]["state"].as_str()), (Some("unknown"), Some("unknown"), Some("covered")));
        assert_eq!(c["missing"], json!([]));
    }

    // tests: list coverage
    #[test]
    fn prot_policies_are_read_by_their_entries_sources() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "n1");
        let p = roots.data.join("prot").join("policies");
        std::fs::create_dir_all(&p).unwrap();
        std::fs::write(p.join("daily.yaml"), "name: daily\nentries:\n- name: a\n  source: vm:web01\n- name: b\n  target: x\n").unwrap();
        std::fs::write(p.join("broken.yaml"), "entries: [").unwrap();
        let got = prot_policies(&roots, &|_| true).unwrap();
        assert_eq!(got, vec![("daily".to_string(), vec!["vm:web01".to_string()])]);
        assert!(prot_policies(&roots, &|f| f != "prot").unwrap_err().contains("needs prot"));
        assert!(moni_text(&roots, &|_| true).unwrap_err().contains("watches nothing yet"));
    }
}
