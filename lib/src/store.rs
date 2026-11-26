//! THE INVENTORY'S STORE — the `invt/` directory of the estate store (the
//! shared filesystem every node mounts at the same path), else this
//! node's `$AO_DATA/invt`:
//!
//! | file | what | written by |
//! |---|---|---|
//! | `invt/collected/<node>.yaml` | one node's collection: its platforms, VMs, containers, security state | `collect` on that node — each node writes its own file only |
//! | `invt/imports/<name>.yaml` | one import: disc findings or a family's export | `import findings` |
//! | `invt/platforms.yaml` | the registered platforms (the families' registries move here) | the families |
//!
//! Every write is a whole file, renamed into place: a reader never sees half
//! a file, and two nodes never write the same one.
//!
//! READ BESIDE IT, as they stand (never written by invt): vvft's platform
//! registry and node records, vcft's platform registry — so a platform a
//! family registered is a row even before its node is collected.

use std::path::{Path, PathBuf};

use crate::model::{Inventory, Part, Platform};
use crate::settings::Settings;
use crate::Roots;

/// Where the inventory lives, and why there.
#[derive(Debug, Clone)]
pub struct Store {
    /// the estate store (`None`: this node alone)
    pub estate: Option<PathBuf>,
    /// the `invt/` directory
    pub dir: PathBuf,
}

impl Store {
    /// The store the settings name (see the setting invt.estate.store).
    pub fn resolve(roots: &Roots, s: &Settings) -> Result<Store, String> {
        let set = s.get("invt.estate.store");
        let estate = match set.as_str() {
            "none" => None,
            "" => std::env::var("AO_ESTATE_STORE")
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty() && v != "none")
                .map(PathBuf::from)
                .or_else(|| {
                    let d = roots.data.join("cephfs").join("estate");
                    d.is_dir().then_some(d)
                }),
            p => Some(PathBuf::from(p)),
        };
        match estate {
            Some(e) if !e.is_dir() => Err(format!("the estate store {} is not there — is the estate's shared filesystem mounted on this node? (an operator makes the directory once; invt never does)", e.display())),
            Some(e) => Ok(Store { dir: e.join("invt"), estate: Some(e) }),
            None => Ok(Store { estate: None, dir: roots.data.join("invt") }),
        }
    }

    /// A store at `dir` (tests).
    pub fn at(dir: &Path) -> Store {
        Store {
            estate: None,
            dir: dir.to_path_buf(),
        }
    }

    pub fn collected_file(&self, node: &str) -> PathBuf {
        self.dir.join("collected").join(format!("{node}.yaml"))
    }

    pub fn import_file(&self, name: &str) -> PathBuf {
        self.dir.join("imports").join(format!("{name}.yaml"))
    }

    pub fn platforms_file(&self) -> PathBuf {
        self.dir.join("platforms.yaml")
    }

    /// Every part in the store: the collections, the imports, the
    /// registered platforms; and beside them the families' registries.
    /// A file that does not read is skipped and said (`unread`).
    pub fn parts(&self) -> (Vec<Part>, Vec<String>) {
        let mut parts = Vec::new();
        let mut unread = Vec::new();
        for sub in ["collected", "imports"] {
            let mut files: Vec<PathBuf> = std::fs::read_dir(self.dir.join(sub))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
                .collect();
            files.sort();
            for f in files {
                match std::fs::read_to_string(&f)
                    .map_err(|e| e.to_string())
                    .and_then(|t| serde_yaml::from_str::<Part>(&t).map_err(|e| e.to_string()))
                {
                    Ok(p) => parts.push(p),
                    Err(e) => unread.push(format!("{}: {e}", f.display())),
                }
            }
        }
        if let Ok(t) = std::fs::read_to_string(self.platforms_file()) {
            #[derive(serde::Deserialize)]
            struct Reg {
                #[serde(default)]
                platforms: Vec<Platform>,
            }
            match serde_yaml::from_str::<Reg>(&t) {
                Ok(r) => parts.push(Part {
                    source: "registry".into(),
                    platforms: r
                        .platforms
                        .into_iter()
                        .map(|mut p| {
                            p.source = "registry".into();
                            p
                        })
                        .collect(),
                    ..Part::default()
                }),
                Err(e) => unread.push(format!("{}: {e}", self.platforms_file().display())),
            }
        }
        if let Some(e) = &self.estate {
            parts.extend(family_registries(e));
        }
        (parts, unread)
    }

    /// The inventory: every part merged.
    pub fn inventory(&self) -> (Inventory, Vec<String>) {
        let (parts, unread) = self.parts();
        (Inventory::merge(parts), unread)
    }

    /// Write a part, whole, into its file.
    pub fn write(&self, file: &Path, part: &Part) -> Result<(), String> {
        let text = serde_yaml::to_string(part).map_err(|e| e.to_string())?;
        write_atomic(file, &text)
    }
}

/// A file written whole: a temporary beside it, renamed into place.
pub fn write_atomic(file: &Path, text: &str) -> Result<(), String> {
    let dir = file.parent().ok_or("no directory")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = dir.join(format!(
        ".{}.{}.tmp",
        file.file_name().and_then(|n| n.to_str()).unwrap_or("part"),
        std::process::id()
    ));
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{}: {e}", file.display()))
}

/// THE FAMILIES' REGISTRIES in the estate store, read as they stand:
/// vvft's `vvft/platforms.yaml` and `nodes/<node>.yaml` (every node's own
/// libvirt is a platform), vcft's `vcft/platforms.yaml`.
pub fn family_registries(estate: &Path) -> Vec<Part> {
    let mut out = Vec::new();
    let read = |p: PathBuf| {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_yaml::from_str::<serde_yaml::Value>(&t).ok())
    };
    let entries =
        |v: &serde_yaml::Value, key: &str| v[key].as_sequence().cloned().unwrap_or_default();
    let s = |v: &serde_yaml::Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    let labels = |v: &serde_yaml::Value| {
        v["labels"]
            .as_mapping()
            .map(|m| {
                m.iter()
                    .filter_map(|(k, x)| {
                        Some((
                            k.as_str()?.to_string(),
                            x.as_str().unwrap_or("").to_string(),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    // vvft: its platforms, and every node of the estate with its own libvirt
    let mut vv = Part {
        source: "vvft".into(),
        ..Part::default()
    };
    if let Some(v) = read(estate.join("vvft").join("platforms.yaml")) {
        for e in entries(&v, "platforms") {
            let uri = s(&e, "uri");
            if uri.is_empty() {
                continue;
            }
            vv.platforms.push(Platform {
                ptype: crate::model::type_of(&uri),
                kind: "vm".into(),
                name: s(&e, "name"),
                cluster: s(&e, "cluster"),
                labels: labels(&e),
                reach: s(&e, "reach"),
                credentials: s(&e, "credentials"),
                added: s(&e, "added"),
                by: s(&e, "by"),
                source: "vvft".into(),
                uri,
                ..Platform::default()
            });
        }
    }
    let mut nodes: Vec<PathBuf> = std::fs::read_dir(estate.join("nodes"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "yaml"))
        .collect();
    nodes.sort();
    for f in nodes {
        if let Some(n) = read(f) {
            let node = s(&n, "node");
            if node.is_empty() || s(&n, "libvirt") != "system" {
                continue;
            }
            vv.platforms.push(Platform {
                uri: format!("libvirt+node://{node}/system"),
                name: node.clone(),
                kind: "vm".into(),
                ptype: "libvirt".into(),
                node,
                source: "vvft".into(),
                ..Platform::default()
            });
        }
    }
    if !vv.platforms.is_empty() {
        out.push(vv);
    }
    let mut vc = Part {
        source: "vcft".into(),
        ..Part::default()
    };
    if let Some(v) = read(estate.join("vcft").join("platforms.yaml")) {
        for e in entries(&v, "engines")
            .into_iter()
            .chain(entries(&v, "platforms"))
        {
            let uri = s(&e, "uri");
            if uri.is_empty() {
                continue;
            }
            vc.platforms.push(Platform {
                ptype: crate::model::type_of(&uri),
                kind: "container".into(),
                name: s(&e, "name"),
                labels: labels(&e),
                reach: s(&e, "reach"),
                added: s(&e, "added"),
                by: s(&e, "by"),
                source: "vcft".into(),
                uri,
                ..Platform::default()
            });
        }
    }
    if !vc.platforms.is_empty() {
        out.push(vc);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Vm;

    // tests: collect node
    #[test]
    fn the_store_is_the_estates_else_this_nodes_and_never_made_by_invt() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "n1");
        let mut s = Settings::load_with(&roots.home, &|_| None);
        s.set("invt.estate.store", "none");
        assert_eq!(
            Store::resolve(&roots, &s).unwrap().dir,
            roots.data.join("invt")
        );
        s.set(
            "invt.estate.store",
            &d.path().join("nowhere").display().to_string(),
        );
        assert!(Store::resolve(&roots, &s)
            .unwrap_err()
            .contains("is not there"));
        std::fs::create_dir_all(d.path().join("est")).unwrap();
        s.set(
            "invt.estate.store",
            &d.path().join("est").display().to_string(),
        );
        let st = Store::resolve(&roots, &s).unwrap();
        assert_eq!(st.dir, d.path().join("est").join("invt"));
    }

    // tests: list vms
    #[test]
    fn parts_written_are_read_back_merged_and_a_bad_file_is_named() {
        let d = tempfile::tempdir().unwrap();
        let st = Store::at(d.path());
        let p = Part {
            source: "collect:n1".into(),
            node: "n1".into(),
            at: "t".into(),
            vms: vec![Vm {
                uri: "libvirt+node://n1/system/a".into(),
                name: "a".into(),
                node: "n1".into(),
                ..Vm::default()
            }],
            ..Part::default()
        };
        st.write(&st.collected_file("n1"), &p).unwrap();
        std::fs::create_dir_all(d.path().join("imports")).unwrap();
        std::fs::write(st.import_file("bad"), "vms: [1, 2").unwrap();
        let (inv, unread) = st.inventory();
        assert_eq!(inv.vms.len(), 1);
        assert_eq!(unread.len(), 1, "{unread:?}");
        assert!(unread[0].contains("bad.yaml"));
    }

    // tests: list platforms
    #[test]
    fn the_families_registries_are_read_as_they_stand() {
        let d = tempfile::tempdir().unwrap();
        let e = d.path();
        std::fs::create_dir_all(e.join("vvft")).unwrap();
        std::fs::create_dir_all(e.join("vcft")).unwrap();
        std::fs::create_dir_all(e.join("nodes")).unwrap();
        std::fs::write(e.join("vvft/platforms.yaml"), "platforms:\n- uri: proxmox://pve9:8006/pve9\n  name: pve9\n  cluster: lab\n  labels: {class: test, lab: bs29}\n  reach: ao01\n  credentials: safe://openbao/vvft/pve9\n").unwrap();
        std::fs::write(
            e.join("nodes/ao01.yaml"),
            "node: ao01\napi: http://ao01:7859\nlibvirt: system\n",
        )
        .unwrap();
        std::fs::write(
            e.join("vcft/platforms.yaml"),
            "engines:\n- uri: kubernetes://kind-lab:16443\n  name: kind-lab\n",
        )
        .unwrap();
        let parts = family_registries(e);
        assert_eq!(parts.len(), 2);
        let pve = &parts[0].platforms[0];
        assert_eq!(
            (
                pve.kind.as_str(),
                pve.ptype.as_str(),
                pve.cluster.as_str(),
                pve.reach.as_str()
            ),
            ("vm", "proxmox", "lab", "ao01")
        );
        assert_eq!(pve.labels.get("class").map(String::as_str), Some("test"));
        assert_eq!(parts[0].platforms[1].uri, "libvirt+node://ao01/system");
        assert_eq!(
            (
                parts[1].platforms[0].kind.as_str(),
                parts[1].platforms[0].ptype.as_str()
            ),
            ("container", "kubernetes")
        );
    }
}
