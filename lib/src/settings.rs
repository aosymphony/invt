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

    /// A duration setting in seconds (`300`, `300s`, `5m`, `1h`, `1d`, or
    /// a sum like `1h30m`), else `dflt`.
    pub fn duration_secs(&self, key: &str, dflt: u64) -> u64 {
        parse_duration(&self.get(key)).unwrap_or(dflt)
    }

    /// A list setting: its comma-separated words, trimmed, empties left out.
    pub fn list(&self, key: &str) -> Vec<String> {
        self.get(key)
            .split(',')
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(str::to_string)
            .collect()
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

/// A duration in seconds: `300` (seconds), `300s`, `5m`, `1h`, `1d`, or a
/// sum like `1h30m`; None when it does not hold or is zero.
pub fn parse_duration(v: &str) -> Option<u64> {
    let v = v.trim();
    if v.is_empty() {
        return None;
    }
    if let Ok(n) = v.parse::<u64>() {
        return (n > 0).then_some(n);
    }
    let (mut total, mut num) = (0u64, String::new());
    for c in v.chars() {
        if c.is_ascii_digit() {
            num.push(c);
            continue;
        }
        let unit = match c {
            's' => 1,
            'm' => 60,
            'h' => 3600,
            'd' => 86_400,
            _ => return None,
        };
        let n: u64 = num.parse().ok()?;
        total = total.checked_add(n.checked_mul(unit)?)?;
        num.clear();
    }
    (num.is_empty() && total > 0).then_some(total)
}

/// Seconds said the short way: `45s`, `5m`, `2h 10m`, `3d 4h`.
pub fn say_secs(s: u64) -> String {
    match s {
        0..=59 => format!("{s}s"),
        60..=3599 => format!("{}m", s / 60),
        3600..=86_399 if s % 3600 / 60 == 0 => format!("{}h", s / 3600),
        3600..=86_399 => format!("{}h {}m", s / 3600, s % 3600 / 60),
        _ if s % 86_400 / 3600 == 0 => format!("{}d", s / 86_400),
        _ => format!("{}d {}h", s / 86_400, s % 86_400 / 3600),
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
        assert_eq!(s.duration_secs("invt.collect.interval", 0), 300);
        assert_eq!(s.list("invt.class.service.single-node-fail"), vec!["ao02"]);
        assert_eq!(
            s.get("invt.collect.sudoers-helper"),
            "/usr/local/libexec/ao-invt-sudoers-read"
        );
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
    fn durations_and_their_words() {
        assert_eq!(parse_duration("5m"), Some(300));
        assert_eq!(parse_duration("300"), Some(300));
        assert_eq!(parse_duration("90s"), Some(90));
        assert_eq!(parse_duration("1h30m"), Some(5400));
        assert_eq!(parse_duration("1d"), Some(86_400));
        assert_eq!(parse_duration(""), None);
        assert_eq!(parse_duration("0"), None);
        assert_eq!(parse_duration("5 minutes"), None);
        assert_eq!(parse_duration("m"), None);
        assert_eq!(parse_duration("5"), Some(5));
        assert_eq!(say_secs(42), "42s");
        assert_eq!(say_secs(900), "15m");
        assert_eq!(say_secs(7200), "2h");
        assert_eq!(say_secs(7800), "2h 10m");
        assert_eq!(say_secs(90_000), "1d 1h");
        let mut s = Settings::default();
        s.set("invt.collect.interval", "ten minutes");
        assert_eq!(
            s.duration_secs("invt.collect.interval", 300),
            300,
            "a value that does not hold is the default"
        );
    }

    // tests: collect, collect node
    #[test]
    fn the_collect_card_fires_by_its_schedule_at_the_default_interval() {
        let card: serde_yaml::Value =
            serde_yaml::from_str(include_str!("../../specs/run/wf/base/collect.yaml")).unwrap();
        let sched: serde_yaml::Value =
            serde_yaml::from_str(include_str!("../../specs/run/schedules/invt-collect.yaml"))
                .unwrap();
        assert_eq!(card["name"], "collect");
        assert_eq!(
            card["kind"], "atomic",
            "an atomic card keeps the verb compiled"
        );
        let b = &card["scheduled"];
        assert_eq!(b["schedule"], sched["name"]);
        assert_eq!(b["parameters"]["subcommand"], "node");
        assert_eq!(
            (b["enabled"].as_bool(), b["activate"].as_bool()),
            (Some(true), Some(true))
        );
        assert!(card["tasks"][0]["command"]
            .as_str()
            .unwrap()
            .starts_with("aoex invt collect \"${SUBCOMMAND}\""));
        // the schedule fires at the interval the tables judge the age by
        let every = sched["calendar"]
            .as_str()
            .unwrap()
            .strip_prefix("every ")
            .unwrap();
        let s = Settings::load_with(Path::new("/nonexistent"), &|_| None);
        assert_eq!(
            parse_duration(every),
            Some(s.duration_secs("invt.collect.interval", 0))
        );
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
            // a duration (cfgs has no duration type: a string of the grammar) defaults to one
            if k.ends_with(".interval") {
                assert!(
                    parse_duration(s["default"].as_str().unwrap()).is_some(),
                    "{k}"
                );
            }
        }
    }
}
