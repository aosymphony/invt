//! THE ESTATE'S NODES — `<estate store>/nodes/<node>.yaml`, one file per
//! node: its name, where its GUI daemon answers its peers, its libvirt.
//! `aoex vvft add node` writes a node through this module (vvft serves the
//! node API the families hand commands over with); vvft, vcft and estm read
//! them here. Every node's own libvirt (`libvirt: system`) is a platform of
//! the inventory by itself (`libvirt+node://<node>/system`).
//!
//! A node written into a store notes that store in `$AO_DATA/estm/estate-store`
//! (read by [`crate::store::Store::resolve`]: the store stays this node's
//! while the shared filesystem is away); the note vvft wrote before
//! (`$AO_DATA/vvft/estate-store`) is read beside it.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// A node of the estate, as it is written in the store.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct EstateNode {
    pub node: String,
    /// where its GUI daemon answers its peers (`http://ao02:7859`)
    #[serde(default)]
    pub api: String,
    /// its libvirt: `system` (qemu:///system is its platform), or empty
    #[serde(default)]
    pub libvirt: String,
    #[serde(default)]
    pub seen: String,
    #[serde(default)]
    pub by: String,
}

/// Is this a node's name (letters, digits, `-`, `_`, `.`; not hidden)?
pub fn name_ok(n: &str) -> bool {
    !n.is_empty()
        && n.len() <= 63
        && n.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        && !n.starts_with('.')
}

/// The note of the store this node was written into.
pub fn note_file(data: &Path) -> PathBuf {
    data.join("estm").join("estate-store")
}

/// The note vvft wrote before (read only).
pub fn legacy_note_file(data: &Path) -> PathBuf {
    data.join("vvft").join("estate-store")
}

/// The store this node was written into, from its note (estm's, else vvft's).
pub fn noted_store(data: &Path) -> Option<PathBuf> {
    [note_file(data), legacy_note_file(data)]
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .map(|t| t.trim().to_string())
        .find(|t| !t.is_empty())
        .map(PathBuf::from)
}

/// The nodes written in the store, by name.
pub fn nodes(estate: &Path) -> Vec<EstateNode> {
    read_nodes(estate).0
}

/// The nodes written in the store, by name, and the files that name none:
/// each with the reason, for the caller to say.
pub fn read_nodes(estate: &Path) -> (Vec<EstateNode>, Vec<String>) {
    let (mut out, mut unread) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(estate.join("nodes")).into_iter().flatten().flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "yaml") {
            continue;
        }
        let read = std::fs::read_to_string(&p)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_yaml::from_str::<EstateNode>(&t).map_err(|e| e.to_string()))
            .and_then(|n| if name_ok(&n.node) { Ok(n) } else { Err(format!("`{}` is no node name", n.node)) });
        match read {
            Ok(n) => out.push(n),
            // taken off while the folder was read
            Err(_) if !p.exists() => {}
            Err(e) => unread.push(format!("{}: {e}", p.display())),
        }
    }
    out.sort_by(|a, b| a.node.cmp(&b.node));
    unread.sort();
    (out, unread)
}

/// One node of the store.
pub fn node(estate: &Path, name: &str) -> Option<EstateNode> {
    nodes(estate).into_iter().find(|n| n.node == name)
}

/// Write a node into the store (a new file renamed over the old one); the
/// node `this` (the one the command runs on) notes the store under `data`.
pub fn write_node(
    estate: &Path,
    n: &EstateNode,
    data: &Path,
    this: &str,
) -> Result<PathBuf, String> {
    if !name_ok(&n.node) {
        return Err(format!(
            "`{}` is no node name (letters, digits, - _ .)",
            n.node
        ));
    }
    let p = estate.join("nodes").join(format!("{}.yaml", n.node));
    crate::store::write_atomic(&p, &serde_yaml::to_string(n).map_err(|e| e.to_string())?)?;
    if n.node == this {
        let note = note_file(data);
        crate::store::write_atomic(&note, &format!("{}\n", estate.display()))?;
    }
    Ok(p)
}

/// Take a node off the store (false: it was not there); the node `this`
/// forgets its note.
pub fn remove_node(estate: &Path, name: &str, data: &Path, this: &str) -> Result<bool, String> {
    if !name_ok(name) {
        return Err(format!("`{name}` is no node name"));
    }
    match std::fs::remove_file(estate.join("nodes").join(format!("{name}.yaml"))) {
        Ok(()) => {
            if name == this {
                let _ = std::fs::remove_file(note_file(data));
                let _ = std::fs::remove_file(legacy_note_file(data));
            }
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: list platforms
    #[test]
    fn a_node_is_written_read_noted_and_taken_off() {
        let d = tempfile::tempdir().unwrap();
        let est = d.path().join("est");
        let data = d.path().join("data");
        std::fs::create_dir_all(&est).unwrap();
        let n = EstateNode {
            node: "ao01".into(),
            api: "http://ao01:7859".into(),
            libvirt: "system".into(),
            seen: "t".into(),
            by: "aoadm".into(),
        };
        write_node(&est, &n, &data, "ao01").unwrap();
        write_node(
            &est,
            &EstateNode {
                node: "ao02".into(),
                ..n.clone()
            },
            &data,
            "ao01",
        )
        .unwrap();
        assert_eq!(nodes(&est).len(), 2);
        assert_eq!(node(&est, "ao01"), Some(n));
        assert_eq!(noted_store(&data), Some(est.clone()));
        assert!(write_node(
            &est,
            &EstateNode {
                node: "../x".into(),
                ..EstateNode::default()
            },
            &data,
            "ao01"
        )
        .is_err());
        assert!(remove_node(&est, "ao01", &data, "ao01").unwrap());
        assert!(!remove_node(&est, "ao01", &data, "ao01").unwrap());
        assert_eq!(noted_store(&data), None);
        // vvft's note is read where estm has none
        std::fs::create_dir_all(data.join("vvft")).unwrap();
        std::fs::write(legacy_note_file(&data), "/old/store\n").unwrap();
        assert_eq!(noted_store(&data), Some(PathBuf::from("/old/store")));
    }
}
