//! THE OVERLAY — what an operator says about a row that no collector
//! reads: its owner and its labels (custom fields), kept in estm's store
//! (`estm/overlay.yaml`) beside the collected rows. The estate itself is
//! never touched: a VM's domain metadata, a container's labels stay as
//! they are.
//!
//! - A row is named by its URI (`libvirt+node://ao01/system/web01`).
//! - The overlay wins over a collected label of the same name; a collected
//!   label is used where the overlay says nothing. Each row says which of
//!   its labels the overlay set (`overlay`), each overlay entry who set it
//!   and when.
//! - An empty value takes the entry away (the collected one shows again).
//! - The file is written whole and renamed into place, under the store's
//!   lock.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::Inventory;
use crate::store::Store;

/// The overlay of one row.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct RowMeta {
    /// the owner the operator named; empty = none set
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub owner: String,
    /// labels (custom fields) by name
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
    /// who changed it last, and when
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub at: String,
}

impl RowMeta {
    pub fn is_empty(&self) -> bool {
        self.owner.is_empty() && self.labels.is_empty()
    }
}

/// The whole overlay: rows by URI.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Overlay {
    #[serde(default)]
    pub rows: BTreeMap<String, RowMeta>,
}

/// A label's name: letters, digits, `.`, `-`, `_`, `/`; at most 63.
pub fn label_name_ok(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 63
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '/'))
}

/// `name=value` (value may be empty: take the label away).
pub fn parse_label(s: &str) -> Result<(String, String), String> {
    let (k, v) = s
        .split_once('=')
        .ok_or_else(|| "name=value expected (an empty value takes the label away)".to_string())?;
    let k = k.trim();
    if !label_name_ok(k) {
        return Err(format!("the name {k:?} is not a label name (letters, digits, . - _ /; at most 63)"));
    }
    Ok((k.to_string(), v.trim().to_string()))
}

impl Store {
    pub fn overlay_file(&self) -> PathBuf {
        self.dir.join("overlay.yaml")
    }

    /// The overlay as it stands; none yet = empty.
    pub fn overlay(&self) -> Result<Overlay, String> {
        let f = self.overlay_file();
        match std::fs::read_to_string(&f) {
            Ok(t) => serde_yaml::from_str(&t).map_err(|e| format!("{}: {e}", f.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Overlay::default()),
            Err(e) => Err(format!("{}: {e}", f.display())),
        }
    }

    /// Write the overlay whole (the caller holds the store's lock).
    pub fn save_overlay(&self, o: &Overlay) -> Result<(), String> {
        let text = serde_yaml::to_string(o).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.overlay_file(), &text)
    }
}

/// One change of a row's overlay: the owner (`Some("")` takes it away) and
/// labels (an empty value takes one away). Returns what changed, in words;
/// empty = nothing changed.
pub fn change(
    o: &mut Overlay,
    uri: &str,
    owner: Option<&str>,
    labels: &[(String, String)],
    by: &str,
    at: &str,
) -> Vec<String> {
    let mut said = Vec::new();
    let m = o.rows.entry(uri.to_string()).or_default();
    if let Some(w) = owner {
        let w = w.trim();
        if m.owner != w {
            said.push(if w.is_empty() {
                format!("owner {} taken away", m.owner)
            } else {
                format!("owner {w}")
            });
            m.owner = w.to_string();
        }
    }
    for (k, v) in labels {
        if v.is_empty() {
            if m.labels.remove(k).is_some() {
                said.push(format!("label {k} taken away"));
            }
        } else if m.labels.get(k) != Some(v) {
            m.labels.insert(k.clone(), v.clone());
            said.push(format!("label {k}={v}"));
        }
    }
    if !said.is_empty() {
        m.by = by.to_string();
        m.at = at.to_string();
    }
    if m.is_empty() {
        o.rows.remove(uri);
    }
    said
}

/// THE OVERLAY ON THE INVENTORY: every VM's and container's labels with
/// the overlay's (the overlay wins; its owner is the label `owner`). Rows
/// the overlay names that the inventory does not hold are left out (the
/// row may come back with the next collection).
pub fn apply(inv: &mut Inventory, o: &Overlay) {
    for v in inv.vms.iter_mut() {
        if let Some(m) = o.rows.get(&v.uri) {
            for (k, x) in &m.labels {
                v.labels.insert(k.clone(), x.clone());
            }
            if !m.owner.is_empty() {
                v.labels.insert("owner".into(), m.owner.clone());
            }
        }
    }
    for c in inv.containers.iter_mut() {
        if let Some(m) = o.rows.get(&c.uri) {
            for (k, x) in &m.labels {
                c.labels.insert(k.clone(), x.clone());
            }
            if !m.owner.is_empty() {
                c.labels.insert("owner".into(), m.owner.clone());
            }
        }
    }
}

/// What a listing row says of its overlay: `{owner, labels: [names], by, at}`,
/// or null when the overlay says nothing of it.
pub fn row_note(o: &Overlay, uri: &str) -> serde_json::Value {
    match o.rows.get(uri) {
        Some(m) => serde_json::json!({
            "owner": m.owner,
            "labels": m.labels.keys().collect::<Vec<_>>(),
            "by": m.by,
            "at": m.at,
        }),
        None => serde_json::Value::Null,
    }
}

/// A row named by its URI, or by its name when that is one row only:
/// `(uri, kind)`. Several rows of that name: the error names their URIs.
pub fn find_row(inv: &Inventory, row: &str) -> Result<(String, &'static str), String> {
    let row = row.trim();
    if let Some(v) = inv.vms.iter().find(|v| v.uri == row) {
        return Ok((v.uri.clone(), "vm"));
    }
    if let Some(c) = inv.containers.iter().find(|c| c.uri == row) {
        return Ok((c.uri.clone(), "container"));
    }
    let mut hits: Vec<(String, &'static str)> = inv
        .vms
        .iter()
        .filter(|v| v.name == row)
        .map(|v| (v.uri.clone(), "vm"))
        .chain(
            inv.containers
                .iter()
                .filter(|c| c.name == row)
                .map(|c| (c.uri.clone(), "container")),
        )
        .collect();
    match hits.len() {
        0 => Err(format!("no VM or container {row:?} in the inventory (`aoex estm list workloads` names them)")),
        1 => Ok(hits.remove(0)),
        _ => Err(format!(
            "{row:?} names {} rows — give one by its URI: {}",
            hits.len(),
            hits.iter().map(|h| h.0.as_str()).collect::<Vec<_>>().join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Container, Vm};

    fn inv() -> Inventory {
        let mut labels = BTreeMap::new();
        labels.insert("owner".to_string(), "collected".to_string());
        labels.insert("tier".to_string(), "web".to_string());
        Inventory {
            vms: vec![
                Vm { uri: "libvirt+node://n1/system/web01".into(), name: "web01".into(), labels, ..Vm::default() },
                Vm { uri: "libvirt+node://n2/system/db".into(), name: "db".into(), ..Vm::default() },
            ],
            containers: vec![Container { uri: "podman+node://n1/system/db".into(), name: "db".into(), ..Container::default() }],
            ..Inventory::default()
        }
    }

    // tests: set owner
    #[test]
    fn the_overlay_wins_over_a_collected_label_and_an_empty_value_takes_it_away() {
        let mut o = Overlay::default();
        let u = "libvirt+node://n1/system/web01";
        let said = change(&mut o, u, Some("anna"), &[("cost".into(), "c42".into())], "op", "2026-12-23T00:00:00Z");
        assert_eq!(said, ["owner anna", "label cost=c42"]);
        assert!(change(&mut o, u, Some("anna"), &[], "op", "t").is_empty(), "the same again changes nothing");
        let mut i = inv();
        apply(&mut i, &o);
        assert_eq!(i.vms[0].labels["owner"], "anna");
        assert_eq!(i.vms[0].labels["cost"], "c42");
        assert_eq!(i.vms[0].labels["tier"], "web", "a collected label the overlay does not name stays");
        assert_eq!(row_note(&o, u)["labels"], serde_json::json!(["cost"]));
        // taken away: the collected owner shows again, the empty row leaves the overlay
        change(&mut o, u, Some(""), &[("cost".into(), String::new())], "op", "t");
        assert!(o.rows.is_empty());
        let mut i = inv();
        apply(&mut i, &o);
        assert_eq!(i.vms[0].labels["owner"], "collected");
    }

    // tests: set label
    #[test]
    fn a_label_is_name_equals_value_and_a_row_is_named_by_uri_or_a_unique_name() {
        assert_eq!(parse_label("cost=c42").unwrap(), ("cost".into(), "c42".into()));
        assert_eq!(parse_label("cost=").unwrap(), ("cost".into(), String::new()));
        assert!(parse_label("cost").is_err() && parse_label("bad name=x").is_err());
        let i = inv();
        assert_eq!(find_row(&i, "web01").unwrap(), ("libvirt+node://n1/system/web01".to_string(), "vm"));
        assert_eq!(find_row(&i, "podman+node://n1/system/db").unwrap().1, "container");
        let e = find_row(&i, "db").unwrap_err();
        assert!(e.contains("names 2 rows"), "{e}");
        assert!(find_row(&i, "nothing").is_err());
    }

    // tests: set owner
    #[test]
    fn the_overlay_is_written_whole_and_read_back() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        assert_eq!(s.overlay().unwrap(), Overlay::default(), "none yet = empty");
        let mut o = Overlay::default();
        change(&mut o, "x://h/a", Some("anna"), &[], "op", "t");
        s.save_overlay(&o).unwrap();
        assert_eq!(s.overlay().unwrap(), o);
        std::fs::write(s.overlay_file(), "rows: [").unwrap();
        assert!(s.overlay().is_err(), "a broken file is said, never read as empty");
    }
}
