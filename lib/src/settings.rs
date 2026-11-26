//! THE SETTINGS of invt (specs/configs/settings.yaml): every one lives in
//! `$AO_HOME/config/invt/invt.env`; a value in the process environment
//! wins; else the catalogue's default.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

/// The catalogue, as shipped.
pub const CATALOGUE: &str = include_str!("../../specs/configs/settings.yaml");

#[derive(Debug, Clone, Deserialize)]
struct Entry {
    key: String,
    #[serde(default)]
    env: String,
    #[serde(default)]
    default: serde_yaml::Value,
}

#[derive(Debug, Clone, Deserialize)]
struct Catalogue {
    settings: Vec<Entry>,
}

fn word(v: &serde_yaml::Value) -> String {
    match v {
        serde_yaml::Value::String(s) => s.clone(),
        serde_yaml::Value::Bool(b) => b.to_string(),
        serde_yaml::Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// The settings in force: the catalogue's defaults, the env file, the
/// environment — by key.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    values: BTreeMap<String, String>,
}

impl Settings {
    /// Read from the env file under `home` and the process environment.
    pub fn load(home: &Path) -> Settings {
        Self::load_with(home, &|k| std::env::var(k).ok())
    }

    /// Read from the env file under `home` and `env`.
    pub fn load_with(home: &Path, env: &dyn Fn(&str) -> Option<String>) -> Settings {
        let cat: Catalogue = serde_yaml::from_str(CATALOGUE).unwrap_or(Catalogue {
            settings: Vec::new(),
        });
        let file: BTreeMap<String, String> =
            std::fs::read_to_string(home.join("config/invt/invt.env"))
                .unwrap_or_default()
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.starts_with('#'))
                .filter_map(|l| l.split_once('='))
                .map(|(k, v)| {
                    (
                        k.trim().trim_start_matches("export ").trim().to_string(),
                        v.trim().trim_matches('"').trim_matches('\'').to_string(),
                    )
                })
                .collect();
        let mut values = BTreeMap::new();
        for e in cat.settings {
            let v = env(&e.env)
                .or_else(|| file.get(&e.env).cloned())
                .unwrap_or_else(|| word(&e.default));
            values.insert(e.key, v.trim().to_string());
        }
        Settings { values }
    }

    /// A setting's value ("" when unknown).
    pub fn get(&self, key: &str) -> String {
        self.values.get(key).cloned().unwrap_or_default()
    }

    /// A bool setting (true unless it says false/off/no/0).
    pub fn on(&self, key: &str) -> bool {
        !matches!(
            self.get(key).to_ascii_lowercase().as_str(),
            "false" | "off" | "no" | "0"
        )
    }

    /// A number setting, else `dflt`.
    pub fn int(&self, key: &str, dflt: i64) -> i64 {
        self.get(key).parse().unwrap_or(dflt)
    }

    /// Set one value (tests, the CLI's flags).
    pub fn set(&mut self, key: &str, value: &str) {
        self.values.insert(key.to_string(), value.to_string());
    }

    /// Every key with its value.
    pub fn all(&self) -> &BTreeMap<String, String> {
        &self.values
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_stand_the_file_and_the_environment_win() {
        let d = tempfile::tempdir().unwrap();
        let s = Settings::load_with(d.path(), &|_| None);
        assert!(s.on("invt.collect.libvirt") && s.on("invt.collect.podman"));
        assert_eq!(s.get("invt.collect.system-podman"), "sudo");
        assert_eq!(s.get("invt.class.infra.acts"), "none");
        assert_eq!(s.int("invt.security.cert-warn-days", 0), 30);
        std::fs::create_dir_all(d.path().join("config/invt")).unwrap();
        std::fs::write(
            d.path().join("config/invt/invt.env"),
            "AO_INVT_COLLECT_LIBVIRT=false\nAO_INVT_CLASS_SERVICE_NODES=!ao02\n",
        )
        .unwrap();
        let s = Settings::load_with(d.path(), &|k| {
            (k == "AO_INVT_CLASS_SERVICE_NODES").then(|| "ao01,ao03".to_string())
        });
        assert!(!s.on("invt.collect.libvirt"));
        assert_eq!(s.get("invt.class.service.nodes"), "ao01,ao03");
    }

    #[test]
    fn every_setting_has_its_env_and_a_default_of_its_type() {
        let cat: serde_yaml::Value = serde_yaml::from_str(CATALOGUE).unwrap();
        for s in cat["settings"].as_sequence().unwrap() {
            let k = s["key"].as_str().unwrap();
            assert!(k.starts_with("invt."), "{k}");
            assert!(s["env"].as_str().unwrap().starts_with("AO_INVT_"), "{k}");
            assert_eq!(
                s["scope"].as_str(),
                Some("estate"),
                "{k}: an env-file setting is the estate's"
            );
            match s["type"].as_str().unwrap() {
                "bool" => assert!(s["default"].is_bool(), "{k}"),
                "int" => assert!(s["default"].is_i64(), "{k}"),
                "enum" => {
                    let d = word(&s["default"]);
                    assert!(
                        s["values"]
                            .as_sequence()
                            .unwrap()
                            .iter()
                            .any(|v| word(&v["value"]) == d),
                        "{k}: {d}"
                    );
                }
                _ => assert!(s["default"].is_string(), "{k}"),
            }
        }
    }
}
