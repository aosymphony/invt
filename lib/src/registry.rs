//! THE ESTATE'S PLATFORM REGISTRY — `invt/platforms.yaml`, one for the
//! estate: every platform an action family registered, a hypervisor (kind
//! `vm`, written by vvft) or a container engine (kind `container`, written
//! by vcft). THE FAMILIES KEEP NO REGISTRY OF THEIR OWN: `aoex vvft add
//! platform`, `update platform`, `remove platform` and vcft's `add platform`,
//! `add engine`, `remove platform` write here through this module; their
//! `list platforms` read here. One estate inventory, no two truths.
//!
//! A change is read, changed and written whole while the registry is held
//! ([`Store::hold`]: an exclusive lock on `invt/platforms.yaml.lock`), so two
//! changes at once — on two nodes of the estate — never lose one another.
//!
//! THE FAMILIES' OLD REGISTRIES (`<estate>/vvft/platforms.yaml`,
//! `<estate>/vcft/platforms.yaml`; a single node's under $AO_HOME) are
//! taken over by `aoex invt import registry --from vvft|vcft` — once,
//! idempotently; the registry notes it (`imported`). Until then a family's
//! rows are read from its old registry as they stand, and the family's
//! first change carries them over (and notes the import). The old file is
//! never written or deleted by invt.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::model::{node_of, type_of, Platform};
use crate::store::{write_atomic, Store};

/// The families that write platforms, with the kind each writes.
pub const FAMILIES: &[(&str, &str)] = &[("vvft", "vm"), ("vcft", "container")];

/// The kind of platform a family writes.
pub fn kind_of(family: &str) -> Option<&'static str> {
    FAMILIES.iter().find(|(f, _)| *f == family).map(|(_, k)| *k)
}

/// The family that writes a kind of platform.
pub fn family_of(kind: &str) -> Option<&'static str> {
    FAMILIES.iter().find(|(_, k)| *k == kind).map(|(f, _)| *f)
}

/// One family's old registry taken over.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Imported {
    pub at: String,
    pub by: String,
    /// the old registry's file
    pub file: String,
    /// how many platforms it held
    pub platforms: usize,
    /// `import registry`, or `first change` (carried over by the family)
    #[serde(default)]
    pub how: String,
}

/// The registry's file.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Registry {
    #[serde(default)]
    pub platforms: Vec<Platform>,
    /// the families' old registries taken over, by family
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub imported: BTreeMap<String, Imported>,
}

impl Registry {
    pub fn find(&self, uri: &str) -> Option<&Platform> {
        self.platforms.iter().find(|p| p.uri == uri)
    }
    /// The platforms of one kind.
    pub fn of_kind(&self, kind: &str) -> Vec<Platform> {
        self.platforms
            .iter()
            .filter(|p| p.kind == kind)
            .cloned()
            .collect()
    }
}

/// The platforms of one kind as a family sees them, and where they came
/// from: the registry, or — not imported yet — the family's old registry.
#[derive(Debug, Clone, Default)]
pub struct Kinded {
    pub platforms: Vec<Platform>,
    /// read from the family's old registry (not imported yet)
    pub legacy: Option<PathBuf>,
}

/// The registry held for one change (dropped = released).
pub struct Held(#[allow(dead_code)] std::fs::File);

const HEAD: &str = "# THE ESTATE'S PLATFORMS (family invt) — the VM platforms vvft registers\n# (kind vm) and the container engines vcft registers (kind container),\n# written through invt's library by `aoex vvft add|update|remove platform`,\n# `aoex vcft add platform|engine`, `remove platform` and\n# `aoex invt import registry`; `aoex invt list platforms` reads it.\n";

/// A family's old registry read as it stands: vvft's `platforms:` entries
/// {uri, name, cluster, labels, added, by, reach, credentials}, vcft's
/// `engines:` (or `platforms:`) entries {uri, name, labels, added, by, reach}.
/// An absent file is none.
pub fn read_legacy(family: &str, file: &Path) -> Result<Vec<Platform>, String> {
    let kind = kind_of(family).ok_or_else(|| format!("{family} keeps no platforms"))?;
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let v: serde_yaml::Value =
        serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let s = |e: &serde_yaml::Value, k: &str| e[k].as_str().unwrap_or("").trim().to_string();
    let keys: &[&str] = if family == "vcft" {
        &["engines", "platforms"]
    } else {
        &["platforms"]
    };
    let mut out: Vec<Platform> = Vec::new();
    for key in keys {
        for e in v[*key].as_sequence().cloned().unwrap_or_default() {
            let uri = s(&e, "uri");
            if uri.is_empty() || out.iter().any(|p| p.uri == uri) {
                continue;
            }
            let labels = e["labels"]
                .as_mapping()
                .map(|m| {
                    m.iter()
                        .filter_map(|(k, x)| {
                            let val = match x {
                                serde_yaml::Value::String(s) => s.clone(),
                                serde_yaml::Value::Bool(b) => b.to_string(),
                                serde_yaml::Value::Number(n) => n.to_string(),
                                _ => String::new(),
                            };
                            Some((k.as_str()?.to_string(), val))
                        })
                        .collect()
                })
                .unwrap_or_default();
            out.push(Platform {
                ptype: type_of(&uri),
                kind: kind.into(),
                node: node_of(&uri),
                name: s(&e, "name"),
                cluster: s(&e, "cluster"),
                labels,
                reach: s(&e, "reach"),
                credentials: s(&e, "credentials"),
                added: s(&e, "added"),
                by: s(&e, "by"),
                source: family.into(),
                uri,
                ..Platform::default()
            });
        }
    }
    Ok(out)
}

/// What an import did (or would do).
#[derive(Debug, Clone, Default, Serialize)]
pub struct ImportOutcome {
    pub family: String,
    pub file: String,
    /// platforms of the old registry
    pub found: usize,
    /// new in the registry
    pub added: Vec<String>,
    /// there already (by URI) — the registry's row stays
    pub kept: Vec<String>,
    /// there already with other values (the registry's row stays)
    pub differ: Vec<String>,
    /// imported before (the note)
    pub before: Option<Imported>,
}

impl Store {
    /// The registry's lock file.
    pub fn lock_file(&self) -> PathBuf {
        self.dir.join("platforms.yaml.lock")
    }

    /// Hold the registry for one change: an exclusive lock, kept until the
    /// value is dropped. The `invt/` directory is made inside the store
    /// (the store itself is the operator's).
    pub fn hold(&self) -> Result<Held, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let l = self.lock_file();
        let f = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&l)
            .map_err(|e| format!("{}: {e}", l.display()))?;
        f.lock().map_err(|e| format!("{}: {e}", l.display()))?;
        Ok(Held(f))
    }

    /// The registry as it is written (an absent or empty file = none).
    pub fn registry(&self) -> Result<Registry, String> {
        let p = self.platforms_file();
        match std::fs::read_to_string(&p) {
            Ok(t) if t.trim().is_empty() => Ok(Registry::default()),
            Ok(t) => serde_yaml::from_str(&t)
                .map_err(|e| format!("{}: does not parse: {e}", p.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Registry::default()),
            Err(e) => Err(format!("{}: {e}", p.display())),
        }
    }

    /// Write the registry whole (hold it first).
    pub fn save_registry(&self, r: &Registry) -> Result<(), String> {
        let text = serde_yaml::to_string(r).map_err(|e| e.to_string())?;
        write_atomic(&self.platforms_file(), &format!("{HEAD}{text}"))
    }

    /// A family's old registry, where it is.
    pub fn legacy_file(&self, family: &str) -> Option<&PathBuf> {
        self.legacy.get(family)
    }

    /// The platforms of one kind as its family sees them: the registry's
    /// rows of that kind; not imported yet, the family's old registry as
    /// it stands.
    pub fn platforms_of(&self, kind: &str) -> Result<Kinded, String> {
        let r = self.registry()?;
        let family = family_of(kind).unwrap_or("");
        if !r.imported.contains_key(family) {
            if let Some(f) = self.legacy_file(family).filter(|f| f.is_file()) {
                let mut rows = read_legacy(family, f)?;
                // a row the registry holds already is the registry's
                for p in r.of_kind(kind) {
                    match rows.iter_mut().find(|x| x.uri == p.uri) {
                        Some(x) => *x = p,
                        None => rows.push(p),
                    }
                }
                return Ok(Kinded {
                    platforms: rows,
                    legacy: Some(f.clone()),
                });
            }
        }
        Ok(Kinded {
            platforms: r.of_kind(kind),
            legacy: None,
        })
    }

    /// Write the platforms of one kind — the whole set its family holds
    /// (hold the registry first). Rows of the other kind stay. A family not
    /// imported yet: its old registry's rows came with `rows` (read by
    /// [`Store::platforms_of`]), the import is noted.
    pub fn put_platforms(&self, kind: &str, rows: Vec<Platform>, by: &str) -> Result<(), String> {
        let family =
            family_of(kind).ok_or_else(|| format!("no family writes platforms of kind {kind}"))?;
        let mut r = self.registry()?;
        if !r.imported.contains_key(family) {
            if let Some(f) = self.legacy_file(family).filter(|f| f.is_file()) {
                let n = read_legacy(family, f).map(|v| v.len()).unwrap_or(0);
                r.imported.insert(
                    family.into(),
                    Imported {
                        at: crate::now(),
                        by: by.into(),
                        file: f.display().to_string(),
                        platforms: n,
                        how: "first change".into(),
                    },
                );
            }
        }
        r.platforms.retain(|p| p.kind != kind);
        for mut p in rows {
            p.kind = kind.into();
            if p.ptype.is_empty() {
                p.ptype = type_of(&p.uri);
            }
            if p.node.is_empty() {
                p.node = node_of(&p.uri);
            }
            p.source = family.into();
            // live state is no registry's
            p.state.clear();
            p.reason.clear();
            p.seen.clear();
            r.platforms.push(p);
        }
        self.save_registry(&r)
    }

    /// Add a platform, or replace the one with its URI (hold the registry
    /// first). `added` and `by` are kept from the row it replaces; the kind
    /// says the family. true = it was new.
    pub fn add_platform(&self, mut p: Platform, by: &str) -> Result<bool, String> {
        let kind = p.kind.clone();
        let mut rows = self.platforms_of(&kind)?.platforms;
        let new = match rows.iter_mut().find(|x| x.uri == p.uri) {
            Some(x) => {
                if p.added.is_empty() {
                    p.added = x.added.clone();
                }
                if p.by.is_empty() {
                    p.by = x.by.clone();
                }
                *x = p;
                false
            }
            None => {
                if p.added.is_empty() {
                    p.added = crate::now();
                }
                if p.by.is_empty() {
                    p.by = by.into();
                }
                rows.push(p);
                true
            }
        };
        self.put_platforms(&kind, rows, by)?;
        Ok(new)
    }

    /// Change a platform in place (hold the registry first); false = no
    /// platform of that kind has the URI.
    pub fn update_platform(
        &self,
        kind: &str,
        uri: &str,
        by: &str,
        change: impl FnOnce(&mut Platform),
    ) -> Result<bool, String> {
        let mut rows = self.platforms_of(kind)?.platforms;
        let Some(x) = rows.iter_mut().find(|x| x.uri == uri) else {
            return Ok(false);
        };
        change(x);
        self.put_platforms(kind, rows, by)?;
        Ok(true)
    }

    /// Take a platform off (hold the registry first); false = it was not there.
    pub fn remove_platform(&self, kind: &str, uri: &str, by: &str) -> Result<bool, String> {
        let mut rows = self.platforms_of(kind)?.platforms;
        let before = rows.len();
        rows.retain(|x| x.uri != uri);
        if rows.len() == before {
            return Ok(false);
        }
        self.put_platforms(kind, rows, by)?;
        Ok(true)
    }

    /// TAKE OVER A FAMILY'S OLD REGISTRY (`aoex invt import registry`):
    /// every platform of `file` (default: where the family kept it) not in
    /// the registry yet is added; one there already stays as the registry
    /// has it. The import is noted. Idempotent: a second run adds nothing.
    /// `dry`: say it, write nothing (no hold needed). Hold the registry
    /// otherwise.
    pub fn import_registry(
        &self,
        family: &str,
        file: Option<&Path>,
        by: &str,
        dry: bool,
    ) -> Result<ImportOutcome, String> {
        let kind = kind_of(family)
            .ok_or_else(|| format!("`{family}` keeps no platform registry (vvft or vcft)"))?;
        let f = match file {
            Some(f) => f.to_path_buf(),
            None => self
                .legacy_file(family)
                .cloned()
                .ok_or_else(|| format!("where {family} kept its registry is not known here"))?,
        };
        if !f.is_file() {
            return Err(format!(
                "{}: no such file — {family} has no registry here to import",
                f.display()
            ));
        }
        let old = read_legacy(family, &f)?;
        let mut r = self.registry()?;
        let mut out = ImportOutcome {
            family: family.into(),
            file: f.display().to_string(),
            found: old.len(),
            before: r.imported.get(family).cloned(),
            ..ImportOutcome::default()
        };
        for p in old {
            match r.find(&p.uri) {
                Some(have) => {
                    let same = have.name == p.name
                        && have.cluster == p.cluster
                        && have.labels == p.labels
                        && have.reach == p.reach
                        && have.credentials == p.credentials;
                    if same {
                        out.kept.push(p.uri.clone());
                    } else {
                        out.differ.push(p.uri.clone());
                    }
                }
                None => {
                    out.added.push(p.uri.clone());
                    r.platforms.push(p);
                }
            }
        }
        if dry {
            return Ok(out);
        }
        r.imported.insert(
            family.into(),
            Imported {
                at: crate::now(),
                by: by.into(),
                file: out.file.clone(),
                platforms: out.found,
                how: "import registry".into(),
            },
        );
        let _ = kind;
        self.save_registry(&r)?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(d: &Path) -> Store {
        let mut s = Store::at(&d.join("invt"));
        s.legacy
            .insert("vvft".into(), d.join("vvft/platforms.yaml"));
        s.legacy
            .insert("vcft".into(), d.join("vcft/platforms.yaml"));
        s
    }

    const VV: &str = "# head\nplatforms:\n- uri: proxmox://pve1.example.internal:8006\n  name: pve1\n  cluster: ''\n  labels:\n    class: test\n    lab: anna\n  added: 2026-11-01T10:00:00Z\n  by: aoadm\n  credentials: estate:vvft/credentials/pve1.example.internal_8006.env\n- uri: libvirt+node://n2/system\n  name: n2-libvirt\n  cluster: ''\n  labels:\n    class: lab\n  added: 2026-11-01T10:00:01Z\n  by: aoadm\n";

    // tests: import registry
    #[test]
    fn an_old_registry_is_read_as_it_stands_and_imported_once() {
        let d = tempfile::tempdir().unwrap();
        let st = store(d.path());
        std::fs::create_dir_all(d.path().join("vvft")).unwrap();
        std::fs::write(d.path().join("vvft/platforms.yaml"), VV).unwrap();
        // not imported: the family reads its old registry
        let k = st.platforms_of("vm").unwrap();
        assert!(k.legacy.is_some());
        assert_eq!(k.platforms.len(), 2);
        assert_eq!(k.platforms[1].node, "n2");
        assert_eq!(k.platforms[0].ptype, "proxmox");
        assert_eq!(
            k.platforms[0].credentials,
            "estate:vvft/credentials/pve1.example.internal_8006.env"
        );
        // dry run: nothing written
        let o = st.import_registry("vvft", None, "t", true).unwrap();
        assert_eq!((o.found, o.added.len()), (2, 2));
        assert!(!st.platforms_file().exists());
        let o = st.import_registry("vvft", None, "t", false).unwrap();
        assert_eq!(o.added.len(), 2);
        let r = st.registry().unwrap();
        assert_eq!(r.imported["vvft"].platforms, 2);
        assert_eq!(r.imported["vvft"].how, "import registry");
        // again: nothing new, every row kept
        let o = st.import_registry("vvft", None, "t", false).unwrap();
        assert_eq!((o.added.len(), o.kept.len()), (0, 2));
        assert!(o.before.is_some());
        assert_eq!(st.registry().unwrap().platforms.len(), 2);
        // imported: the registry is read, the old file no longer
        std::fs::write(d.path().join("vvft/platforms.yaml"), "platforms: []\n").unwrap();
        let k = st.platforms_of("vm").unwrap();
        assert!(k.legacy.is_none());
        assert_eq!(k.platforms.len(), 2);
        // a row changed in the registry is not overwritten by a later import
        std::fs::write(d.path().join("vvft/platforms.yaml"), VV).unwrap();
        let _h = st.hold().unwrap();
        st.update_platform("vm", "libvirt+node://n2/system", "t", |p| {
            p.labels.insert("class".into(), "service".into());
        })
        .unwrap();
        let o = st.import_registry("vvft", None, "t", false).unwrap();
        assert_eq!(o.differ, vec!["libvirt+node://n2/system"]);
        assert_eq!(
            st.registry()
                .unwrap()
                .find("libvirt+node://n2/system")
                .unwrap()
                .labels["class"],
            "service"
        );
    }

    // tests: import registry
    #[test]
    fn a_vcft_registry_holds_engines_and_a_missing_file_is_said() {
        let d = tempfile::tempdir().unwrap();
        let st = store(d.path());
        assert!(st
            .import_registry("vcft", None, "t", true)
            .unwrap_err()
            .contains("no such file"));
        assert!(st.import_registry("prot", None, "t", true).is_err());
        std::fs::create_dir_all(d.path().join("vcft")).unwrap();
        std::fs::write(d.path().join("vcft/platforms.yaml"), "engines:\n- uri: kubernetes://kind-lab:16443\n  name: kind-lab\n  labels: {class: test, lab: anna}\n  added: t\n  by: aoadm\n  reach: n1\n").unwrap();
        let o = st.import_registry("vcft", None, "t", false).unwrap();
        assert_eq!(o.added, vec!["kubernetes://kind-lab:16443"]);
        let p = &st.registry().unwrap().platforms[0];
        assert_eq!(
            (
                p.kind.as_str(),
                p.ptype.as_str(),
                p.reach.as_str(),
                p.source.as_str()
            ),
            ("container", "kubernetes", "n1", "vcft")
        );
    }

    // tests: list platforms
    #[test]
    fn the_families_write_their_kind_and_never_each_others() {
        let d = tempfile::tempdir().unwrap();
        let st = store(d.path());
        std::fs::create_dir_all(d.path().join("vvft")).unwrap();
        std::fs::write(d.path().join("vvft/platforms.yaml"), VV).unwrap();
        let _h = st.hold().unwrap();
        // vcft adds an engine: vvft's old registry is not touched, not imported
        let new = st
            .add_platform(
                Platform {
                    uri: "docker://dk1:2376".into(),
                    name: "dk1".into(),
                    kind: "container".into(),
                    engine: "oci".into(),
                    ..Platform::default()
                },
                "anna",
            )
            .unwrap();
        assert!(new);
        let r = st.registry().unwrap();
        assert_eq!(r.platforms.len(), 1);
        assert_eq!(r.platforms[0].by, "anna");
        assert!(!r.platforms[0].added.is_empty());
        assert!(!r.imported.contains_key("vvft"));
        // vvft's first change carries its old rows over and notes it
        assert!(st
            .remove_platform("vm", "proxmox://pve1.example.internal:8006", "bob")
            .unwrap());
        let r = st.registry().unwrap();
        assert_eq!(r.imported["vvft"].how, "first change");
        assert_eq!(r.of_kind("vm").len(), 1);
        assert_eq!(r.of_kind("container").len(), 1);
        assert_eq!(r.of_kind("container")[0].engine, "oci");
        // replacing keeps added and by
        let first = r.of_kind("vm")[0].clone();
        assert!(!st
            .add_platform(
                Platform {
                    uri: first.uri.clone(),
                    name: "renamed".into(),
                    kind: "vm".into(),
                    ..Platform::default()
                },
                "carl"
            )
            .unwrap());
        let again = st.registry().unwrap().of_kind("vm")[0].clone();
        assert_eq!(
            (again.name.as_str(), again.added.as_str(), again.by.as_str()),
            ("renamed", first.added.as_str(), first.by.as_str())
        );
        assert!(!st.remove_platform("vm", "nosuch://x", "bob").unwrap());
        assert!(!st
            .update_platform("vm", "nosuch://x", "bob", |_| {})
            .unwrap());
    }
}
