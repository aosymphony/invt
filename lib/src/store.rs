//! THE INVENTORY'S STORE — the `estm/` directory of the estate store (the
//! shared filesystem every node mounts at the same path), else this
//! node's `$AO_DATA/estm`:
//!
//! | file | what | written by |
//! |---|---|---|
//! | `estm/collected/<node>.yaml` | one node's collection: its platforms, VMs, containers, security state | `collect` on that node — each node writes its own file only |
//! | `estm/imports/<name>.yaml` | one import: disc findings or a family's export | `import findings` |
//! | `estm/platforms.yaml` | THE ESTATE'S PLATFORM REGISTRY (registry.rs): the VM platforms and the container engines | vvft and vcft through estm's library, `import registry` |
//! | `nodes/<node>.yaml` | the estate's nodes (estate.rs) — every node's own libvirt is a platform | `aoex vvft add node` through estm's library |
//!
//! Every write is a whole file, renamed into place: a reader never sees half
//! a file, and two nodes never write the same one.
//!
//! READ BESIDE IT until imported (never written by estm): the families' old
//! registries — vvft's and vcft's `platforms.yaml` — as they stand.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::model::{Inventory, Part, Platform};
use crate::settings::Settings;
use crate::Roots;

/// Where the inventory lives, and why there.
#[derive(Debug, Clone)]
pub struct Store {
    /// the estate store (`None`: this node alone)
    pub estate: Option<PathBuf>,
    /// the `estm/` directory
    pub dir: PathBuf,
    /// the families' old registries, where they were kept (family → file)
    pub legacy: BTreeMap<String, PathBuf>,
}

/// The estate store the settings and this node name — the setting
/// estm.estate.store set by its own name; else `AO_ESTATE_STORE`; else
/// an old name of the setting (vvft.estate.store in vvft.env,
/// vcft.estate.store); else the store this node was written into (its
/// note); else the node's own tree `$AO_DATA/estate` (`aoex ao serve store`
/// keeps it the same on every node), else `$AO_DATA/cephfs/estate` — the
/// first that is there;
/// else none — this node alone. `none` anywhere says none.
pub fn estate_store(roots: &Roots, s: &Settings) -> Option<PathBuf> {
    let word = |v: String| {
        let v = v.trim().to_string();
        (!v.is_empty()).then_some(v)
    };
    let set = (s.explicit("estm.estate.store"))
        .then(|| word(s.get("estm.estate.store")))
        .flatten()
        .or_else(|| std::env::var("AO_ESTATE_STORE").ok().and_then(word))
        .or_else(|| {
            s.aliased("estm.estate.store")
                .and_then(|a| word(a.value.clone()))
        });
    match set.as_deref() {
        Some("none") => None,
        Some(p) => Some(PathBuf::from(p)),
        None => crate::estate::noted_store(&roots.data).or_else(|| {
            [
                roots.data.join("estate"),
                roots.data.join("cephfs").join("estate"),
            ]
            .into_iter()
            .find(|d| d.is_dir())
        }),
    }
}

/// Where a family kept its registry: the estate's `<family>/platforms.yaml`,
/// else under $AO_HOME (vvft.platforms.file, vcft.engines.file — read from
/// the environment or the family's env file — else their defaults).
pub fn legacy_files(roots: &Roots, estate: Option<&Path>) -> BTreeMap<String, PathBuf> {
    let mut out = BTreeMap::new();
    // (family, variable, env file, default)
    for (fam, env, file, dflt) in [
        (
            "vvft",
            "AO_VVFT_PLATFORMS_FILE",
            "config/vvft/vvft.env",
            "config/vvft/platforms.yaml",
        ),
        (
            "vcft",
            "AO_VCFT_ENGINES_FILE",
            "config/vcft/vcft.env",
            "config/vcft/engines.yaml",
        ),
    ] {
        let p = match estate {
            Some(e) => e.join(fam).join("platforms.yaml"),
            None => {
                let text = std::fs::read_to_string(roots.home.join(file)).unwrap_or_default();
                let get = |k: &str| {
                    std::env::var(k).ok().or_else(|| {
                        text.lines().find_map(|l| {
                            l.trim()
                                .strip_prefix(&format!("{k}="))
                                .map(|v| v.trim().trim_matches('"').to_string())
                        })
                    })
                };
                let set = get(env)
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| dflt.to_string());
                let p = PathBuf::from(set);
                if p.is_absolute() {
                    p
                } else {
                    roots.home.join(p)
                }
            }
        };
        out.insert(fam.to_string(), p);
    }
    out
}

/// The family's directory in the estate store. The store is shared by the
/// estate's nodes, and the family had another name: while a node of the
/// estate still runs a release that knows only the old name, every node
/// works in the directory of that name — it is used as long as it is there
/// and the one of today's name is not. An operator moves it once, when the
/// last node is upgraded (`mv <estate store>/<old> <estate store>/<new>`);
/// a new estate store starts under today's name.
fn shared_dir(estate: &Path) -> PathBuf {
    let today = estate.join(crate::FAMILY);
    let old = estate.join("invt"); // RENAME-KEEP: the directory of the family's old name
    if !today.is_dir() && old.is_dir() {
        old
    } else {
        today
    }
}

impl Store {
    /// The store the settings name (see [`estate_store`]).
    pub fn resolve(roots: &Roots, s: &Settings) -> Result<Store, String> {
        match estate_store(roots, s) {
            Some(e) if !e.is_dir() => Err(format!("the estate store {} is not there — is the estate's shared filesystem mounted on this node? (an operator makes the directory once; estm never does)", e.display())),
            Some(e) => Ok(Store { dir: shared_dir(&e), legacy: legacy_files(roots, Some(&e)), estate: Some(e) }),
            None => Ok(Store { estate: None, dir: roots.data.join("estm"), legacy: legacy_files(roots, None) }),
        }
    }

    /// A store at `dir` (tests).
    pub fn at(dir: &Path) -> Store {
        Store {
            estate: None,
            dir: dir.to_path_buf(),
            legacy: BTreeMap::new(),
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
        let imported = match self.registry() {
            Ok(r) => {
                if !r.platforms.is_empty() {
                    parts.push(Part {
                        source: "registry".into(),
                        platforms: r
                            .platforms
                            .into_iter()
                            .map(|mut p| {
                                if p.source.is_empty() {
                                    p.source = "registry".into();
                                }
                                p
                            })
                            .collect(),
                        ..Part::default()
                    });
                }
                r.imported
            }
            Err(e) => {
                unread.push(e);
                BTreeMap::new()
            }
        };
        // a family's old registry, until it is imported
        for (fam, _) in crate::registry::FAMILIES {
            if imported.contains_key(*fam) {
                continue;
            }
            let Some(f) = self.legacy_file(fam).filter(|f| f.is_file()) else {
                continue;
            };
            match crate::registry::read_legacy(fam, f) {
                Ok(platforms) if !platforms.is_empty() => parts.push(Part {
                    source: fam.to_string(),
                    platforms,
                    ..Part::default()
                }),
                Ok(_) => {}
                Err(e) => unread.push(e),
            }
        }
        if let Some(e) = &self.estate {
            parts.extend(node_platforms(e));
            // a node whose file does not read is missing from the tables: said
            unread.extend(crate::estate::read_nodes(e).1);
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

/// A file written whole: a temporary beside it, on the disk before it is
/// renamed into place — a power loss leaves the old file or the new one.
pub fn write_atomic(file: &Path, text: &str) -> Result<(), String> {
    let dir = file.parent().ok_or("no directory")?;
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = dir.join(format!(
        ".{}.{}.tmp",
        file.file_name().and_then(|n| n.to_str()).unwrap_or("part"),
        std::process::id()
    ));
    let written = std::fs::File::create(&tmp).and_then(|mut f| {
        std::io::Write::write_all(&mut f, text.as_bytes())?;
        f.sync_all()
    });
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("{}: {e}", tmp.display()));
    }
    std::fs::rename(&tmp, file).map_err(|e| format!("{}: {e}", file.display()))?;
    std::fs::File::open(dir).and_then(|d| d.sync_all()).map_err(|e| format!("{}: {e}", dir.display()))
}

/// Every node of the estate with its own libvirt (`libvirt: system` in its
/// node record) is a VM platform by itself: `libvirt+node://<node>/system`.
pub fn node_platforms(estate: &Path) -> Vec<Part> {
    let platforms: Vec<Platform> = crate::estate::nodes(estate)
        .into_iter()
        .filter(|n| n.libvirt == "system")
        .map(|n| Platform {
            uri: format!("libvirt+node://{}/system", n.node),
            name: n.node.clone(),
            kind: "vm".into(),
            ptype: "libvirt".into(),
            node: n.node,
            source: "vvft".into(),
            ..Platform::default()
        })
        .collect();
    if platforms.is_empty() {
        return Vec::new();
    }
    vec![Part {
        source: "vvft".into(),
        platforms,
        ..Part::default()
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Vm;

    // tests: collect node
    #[test]
    fn the_store_is_the_estates_else_this_nodes_and_never_made_by_estm() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "n1");
        let mut s = Settings::load_with(&roots.home, &|_| None);
        s.set("estm.estate.store", "none");
        assert_eq!(
            Store::resolve(&roots, &s).unwrap().dir,
            roots.data.join("estm")
        );
        s.set(
            "estm.estate.store",
            &d.path().join("nowhere").display().to_string(),
        );
        assert!(Store::resolve(&roots, &s)
            .unwrap_err()
            .contains("is not there"));
        std::fs::create_dir_all(d.path().join("est")).unwrap();
        s.set(
            "estm.estate.store",
            &d.path().join("est").display().to_string(),
        );
        let st = Store::resolve(&roots, &s).unwrap();
        assert_eq!(st.dir, d.path().join("est").join("estm"));
    }

    /// The estate store without a setting: the store this node was written
    /// into, else the node's own tree, else a shared file system's
    /// directory — the first that is there; `none` says none.
    #[test]
    fn the_nodes_own_tree_is_the_estate_store_before_a_shared_filesystems() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "n1");
        let mut s = Settings::load_with(&roots.home, &|_| None);
        if std::env::var_os("AO_ESTATE_STORE").is_some() {
            return; // the environment names one: not this test's
        }
        assert_eq!(estate_store(&roots, &s), None, "neither directory: this node alone");
        let (own, shared) = (roots.data.join("estate"), roots.data.join("cephfs").join("estate"));
        std::fs::create_dir_all(&shared).unwrap();
        assert_eq!(estate_store(&roots, &s), Some(shared.clone()));
        std::fs::create_dir_all(&own).unwrap();
        assert_eq!(estate_store(&roots, &s), Some(own.clone()), "the own tree first");
        // the shared file system gone: nothing changes
        std::fs::remove_dir_all(roots.data.join("cephfs")).unwrap();
        assert_eq!(estate_store(&roots, &s), Some(own));
        // negative: `none` says none, whatever is there
        s.set("estm.estate.store", "none");
        assert_eq!(estate_store(&roots, &s), None);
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
    fn the_families_old_registries_are_read_as_they_stand_until_imported() {
        let d = tempfile::tempdir().unwrap();
        let e = d.path().join("est");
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
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "ao01");
        let mut s = Settings::load_with(&roots.home, &|_| None);
        s.set("estm.estate.store", &e.display().to_string());
        let st = Store::resolve(&roots, &s).unwrap();
        let (parts, unread) = st.parts();
        assert!(unread.is_empty(), "{unread:?}");
        std::fs::write(e.join("nodes/ao02.yaml"), "node: [ao02").unwrap();
        let (_, unread) = st.parts();
        assert!(unread.len() == 1 && unread[0].contains("ao02.yaml"), "a node that is left out is named: {unread:?}");
        std::fs::remove_file(e.join("nodes/ao02.yaml")).unwrap();
        let by = |src: &str| {
            parts
                .iter()
                .filter(|p| p.source == src)
                .flat_map(|p| p.platforms.clone())
                .collect::<Vec<_>>()
        };
        let vv = by("vvft");
        let pve = vv.iter().find(|p| p.ptype == "proxmox").unwrap();
        assert_eq!(
            (pve.kind.as_str(), pve.cluster.as_str(), pve.reach.as_str()),
            ("vm", "lab", "ao01")
        );
        assert_eq!(pve.labels.get("class").map(String::as_str), Some("test"));
        assert!(vv.iter().any(|p| p.uri == "libvirt+node://ao01/system"));
        let vc = by("vcft");
        assert_eq!(
            (vc[0].kind.as_str(), vc[0].ptype.as_str()),
            ("container", "kubernetes")
        );
        // imported: the registry's rows, the old file no longer read
        st.import_registry("vcft", None, "t", false).unwrap();
        std::fs::write(
            e.join("vcft/platforms.yaml"),
            "engines:\n- uri: docker://gone:2376\n",
        )
        .unwrap();
        let (parts, _) = st.parts();
        let reg: Vec<_> = parts
            .iter()
            .filter(|p| p.source == "registry")
            .flat_map(|p| p.platforms.clone())
            .collect();
        assert_eq!(reg.len(), 1);
        assert_eq!(
            reg[0].source, "vcft",
            "a registry row says the family that wrote it"
        );
        assert!(!parts
            .iter()
            .flat_map(|p| p.platforms.iter())
            .any(|p| p.uri.starts_with("docker://")));
    }

    // tests: list platforms
    #[test]
    fn the_store_follows_the_old_names_and_the_nodes_note() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "n1");
        let est = d.path().join("est");
        std::fs::create_dir_all(&est).unwrap();
        // vvft's old setting in vvft.env
        std::fs::create_dir_all(roots.home.join("config/vvft")).unwrap();
        std::fs::write(
            roots.home.join("config/vvft/vvft.env"),
            format!("AO_ESTATE_STORE={}\n", est.display()),
        )
        .unwrap();
        let s = Settings::load_with(&roots.home, &|_| None);
        assert_eq!(estate_store(&roots, &s), Some(est.clone()));
        std::fs::remove_file(roots.home.join("config/vvft/vvft.env")).unwrap();
        // the node's note
        let s = Settings::load_with(&roots.home, &|_| None);
        if std::env::var("AO_ESTATE_STORE").is_err() {
            assert_eq!(estate_store(&roots, &s), None);
            std::fs::create_dir_all(roots.data.join("vvft")).unwrap();
            std::fs::write(
                roots.data.join("vvft/estate-store"),
                format!("{}\n", est.display()),
            )
            .unwrap();
            assert_eq!(estate_store(&roots, &s), Some(est.clone()));
        }
        // a single node: the families' old registries under $AO_HOME
        let l = legacy_files(&roots, None);
        assert_eq!(l["vvft"], roots.home.join("config/vvft/platforms.yaml"));
        assert_eq!(l["vcft"], roots.home.join("config/vcft/engines.yaml"));
        assert_eq!(
            legacy_files(&roots, Some(&est))["vcft"],
            est.join("vcft/platforms.yaml")
        );
        // the variable in the family's env file names the registry; its
        // former name is no longer read (the default stands)
        if std::env::var("AO_VVFT_PLATFORMS_FILE").is_err() {
            std::fs::create_dir_all(roots.home.join("config/vvft")).unwrap();
            std::fs::write(roots.home.join("config/vvft/vvft.env"), "AO_VVFT_PLATFORMS=/x/p.yaml\n").unwrap();
            assert_eq!(legacy_files(&roots, None)["vvft"], roots.home.join("config/vvft/platforms.yaml"));
            std::fs::write(roots.home.join("config/vvft/vvft.env"), "AO_VVFT_PLATFORMS=/x/p.yaml\nAO_VVFT_PLATFORMS_FILE=/y/q.yaml\n").unwrap();
            assert_eq!(legacy_files(&roots, None)["vvft"], PathBuf::from("/y/q.yaml"));
        }
    }
}
