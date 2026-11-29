//! THE SETTINGS of invt (specs/configs/settings.yaml): every one lives in
//! `$AO_HOME/config/invt/invt.env`; a value in the process environment
//! wins; else the catalogue's default.
//!
//! THE OLD NAMES (one release): the settings vvft and vcft kept of their own
//! for the estate store, the classes and the rootful Podman are invt's now
//! ([`ALIASES`]). Where the invt setting is not set (neither in the
//! environment nor in invt.env) and the old one is — in the environment or
//! in its family's env file — the old value is in force and the use is
//! noted ([`Settings::deprecated`]); every command says it
//! (INVT1018W). The next release reads only the invt names.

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
    /// a renamed variable's former name, read after it until its release
    #[serde(default)]
    env_legacy: Option<Former>,
    #[serde(default)]
    default: serde_yaml::Value,
}

#[derive(Debug, Clone, Deserialize)]
struct Former {
    name: String,
    until: String,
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

/// One old name of an invt setting: the family's key, its environment
/// variable and its env file under $AO_HOME.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alias {
    /// the invt setting
    pub key: &'static str,
    /// the old setting (`vvft.class.lab.nodes`)
    pub old: &'static str,
    /// its environment variable
    pub env: &'static str,
    /// its env file, relative to $AO_HOME
    pub file: &'static str,
    /// the variable counts in the file only — in the environment it means
    /// something else (`AO_ESTATE_STORE` is the estate's own, read beside)
    pub file_only: bool,
}

const VV: &str = "config/vvft/vvft.env";
const VC: &str = "config/vcft/vcft.env";

const fn al(key: &'static str, old: &'static str, env: &'static str, file: &'static str) -> Alias {
    Alias {
        key,
        old,
        env,
        file,
        file_only: false,
    }
}

/// THE OLD NAMES still read for one release, the first that is set wins
/// (vvft's before vcft's).
pub const ALIASES: &[Alias] = &[
    Alias {
        key: "invt.estate.store",
        old: "vvft.estate.store",
        env: "AO_ESTATE_STORE",
        file: VV,
        file_only: true,
    },
    al(
        "invt.estate.store",
        "vcft.estate.store",
        "AO_VCFT_ESTATE_STORE",
        VC,
    ),
    al(
        "invt.collect.system-podman",
        "vcft.estate.system-podman",
        "AO_VCFT_ESTATE_SYSTEM_PODMAN",
        VC,
    ),
    // vcft.estate.system-podman under its former variable (until v1.1.40)
    al(
        "invt.collect.system-podman",
        "vcft.estate.system-podman",
        "AO_VCFT_SYSTEM_PODMAN",
        VC,
    ),
    al(
        "invt.class.lab.nodes",
        "vvft.class.lab.nodes",
        "AO_VVFT_CLASS_LAB_NODES",
        VV,
    ),
    al(
        "invt.class.test.nodes",
        "vvft.class.test.nodes",
        "AO_VVFT_CLASS_TEST_NODES",
        VV,
    ),
    al(
        "invt.class.service.nodes",
        "vvft.class.service.nodes",
        "AO_VVFT_CLASS_SERVICE_NODES",
        VV,
    ),
    al(
        "invt.class.lab.spread",
        "vvft.class.lab.spread",
        "AO_VVFT_CLASS_LAB_SPREAD",
        VV,
    ),
    al(
        "invt.class.test.spread",
        "vvft.class.test.spread",
        "AO_VVFT_CLASS_TEST_SPREAD",
        VV,
    ),
    al(
        "invt.class.service.spread",
        "vvft.class.service.spread",
        "AO_VVFT_CLASS_SERVICE_SPREAD",
        VV,
    ),
    al(
        "invt.class.infra.nodes",
        "vcft.class.infra.nodes",
        "AO_VCFT_CLASS_INFRA_NODES",
        VC,
    ),
    al(
        "invt.class.service.nodes",
        "vcft.class.service.nodes",
        "AO_VCFT_CLASS_SERVICE_NODES",
        VC,
    ),
    al(
        "invt.class.lab.nodes",
        "vcft.class.lab.nodes",
        "AO_VCFT_CLASS_LAB_NODES",
        VC,
    ),
    al(
        "invt.class.test.nodes",
        "vcft.class.test.nodes",
        "AO_VCFT_CLASS_TEST_NODES",
        VC,
    ),
    al(
        "invt.class.infra.acts",
        "vcft.class.infra.acts",
        "AO_VCFT_CLASS_INFRA_ACTS",
        VC,
    ),
    al(
        "invt.class.service.acts",
        "vcft.class.service.acts",
        "AO_VCFT_CLASS_SERVICE_ACTS",
        VC,
    ),
    al(
        "invt.class.lab.acts",
        "vcft.class.lab.acts",
        "AO_VCFT_CLASS_LAB_ACTS",
        VC,
    ),
    al(
        "invt.class.test.acts",
        "vcft.class.test.acts",
        "AO_VCFT_CLASS_TEST_ACTS",
        VC,
    ),
    al(
        "invt.class.infra.match",
        "vcft.class.infra.match",
        "AO_VCFT_CLASS_INFRA_MATCH",
        VC,
    ),
    al(
        "invt.class.service.match",
        "vcft.class.service.match",
        "AO_VCFT_CLASS_SERVICE_MATCH",
        VC,
    ),
    al(
        "invt.class.test.match",
        "vcft.class.test.match",
        "AO_VCFT_CLASS_TEST_MATCH",
        VC,
    ),
];

/// An old name in force: which, its value, where it was found — and the
/// other old names of the same setting that said something else (left
/// unread).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deprecated {
    pub key: String,
    pub old: String,
    pub value: String,
    /// `environment` or the env file's path
    pub found: String,
    /// the other old names set to another value, not in force
    pub overruled: Vec<String>,
}

/// An env file's `NAME=value` lines.
fn env_file(path: &Path) -> BTreeMap<String, String> {
    // the fleet's one env dialect (fndn_prim::read: the last assignment wins,
    // matched quotes only, `export `, an inline ` #` comment)
    fndn_prim::read::read_env(&fndn_prim::read::Source::path(path), &fndn_prim::read::Opts::default()).ok().flatten().map(|m| (*m).clone().into_map()).unwrap_or_default()
}

/// The settings in force: the catalogue's defaults, the env file, the
/// environment — by key.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    values: BTreeMap<String, String>,
    /// the keys set in the environment or in invt.env
    explicit: std::collections::BTreeSet<String>,
    /// the old names in force
    deprecated: Vec<Deprecated>,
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
        let file = env_file(&home.join("config/invt/invt.env"));
        let mut values = BTreeMap::new();
        let mut explicit = std::collections::BTreeSet::new();
        for e in cat.settings {
            // a renamed variable: the derived name first, its former one after
            // until its release, with a warning (`aoex cfgs migrate envs`
            // renames it in invt.env)
            let one = |k: &str| env(k).or_else(|| file.get(k).cloned());
            let set = match &e.env_legacy {
                Some(f) => fndn_prim::envname::lookup_renamed(one, &e.env, &f.name, &f.until),
                None => one(&e.env),
            };
            if set.is_some() {
                explicit.insert(e.key.clone());
            }
            let v = set.unwrap_or_else(|| word(&e.default));
            values.insert(e.key, v.trim().to_string());
        }
        // the old names, where the invt name is not set
        let mut files: BTreeMap<&str, BTreeMap<String, String>> = BTreeMap::new();
        let mut deprecated: Vec<Deprecated> = Vec::new();
        for a in ALIASES {
            if explicit.contains(a.key) {
                continue;
            }
            let from_env = (!a.file_only)
                .then(|| env(a.env))
                .flatten()
                .map(|v| (v, "environment".to_string()));
            let found = from_env.or_else(|| {
                let f = files
                    .entry(a.file)
                    .or_insert_with(|| env_file(&home.join(a.file)));
                f.get(a.env)
                    .cloned()
                    .map(|v| (v, home.join(a.file).display().to_string()))
            });
            let Some((v, where_)) = found else { continue };
            let v = v.trim().to_string();
            match deprecated.iter_mut().find(|d| d.key == a.key) {
                Some(first) => {
                    if first.value != v {
                        first.overruled.push(format!("{}={v}", a.old));
                    }
                }
                None => {
                    values.insert(a.key.to_string(), v.clone());
                    deprecated.push(Deprecated {
                        key: a.key.into(),
                        old: a.old.into(),
                        value: v,
                        found: where_,
                        overruled: Vec::new(),
                    });
                }
            }
        }
        Settings {
            values,
            explicit,
            deprecated,
        }
    }

    /// The old names in force (one release; see [`ALIASES`]).
    pub fn deprecated(&self) -> &[Deprecated] {
        &self.deprecated
    }

    /// Is the setting set by its invt name (environment or invt.env)?
    pub fn explicit(&self, key: &str) -> bool {
        self.explicit.contains(key)
    }

    /// The old name in force for this setting, if any.
    pub fn aliased(&self, key: &str) -> Option<&Deprecated> {
        self.deprecated.iter().find(|d| d.key == key)
    }

    /// The deprecation lines to say, one per old name in force.
    pub fn deprecation_lines(&self) -> Vec<String> {
        self.deprecated
            .iter()
            .map(|d| {
                let over = if d.overruled.is_empty() {
                    String::new()
                } else {
                    format!(" (not read: {})", d.overruled.join(", "))
                };
                format!(
                    "the setting {} ({}) is deprecated — it is read as {} = {} this release only; set {} in $AO_HOME/config/invt/invt.env{over}",
                    d.old, d.found, d.key, d.value, d.key
                )
            })
            .collect()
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
        self.explicit.insert(key.to_string());
        self.deprecated.retain(|d| d.key != key);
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
    fn a_renamed_variable_is_read_under_its_former_name_until_its_release() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("config/invt")).unwrap();
        std::fs::write(d.path().join("config/invt/invt.env"), "AO_INVT_CERT_WARN_DAYS=12\nAO_INVT_READINGS=/r\nAO_INVT_COLLECT_READINGS=/new\n").unwrap();
        let s = Settings::load_with(d.path(), &|_| None);
        assert_eq!(s.int("invt.security.cert-warn-days", 0), 12, "the former name, nothing else set");
        assert_eq!(s.get("invt.collect.readings"), "/new", "the variable wins over its former name");
        let s = Settings::load_with(d.path(), &|k| (k == "AO_INVT_LIBVIRT_URI").then(|| "test:///default".to_string()));
        assert_eq!(s.get("invt.collect.libvirt-uri"), "test:///default", "the former name in the environment");
        let cat: serde_yaml::Value = serde_yaml::from_str(CATALOGUE).unwrap();
        let formers = cat["settings"].as_sequence().unwrap().iter().filter(|e| e["env_legacy"].is_mapping()).count();
        assert_eq!(formers, 5, "the five renamed variables of invt");
    }

    // tests: list vms, list containers, check classes, collect node
    #[test]
    fn the_old_names_of_vvft_and_vcft_are_read_one_release_where_invt_says_nothing() {
        let d = tempfile::tempdir().unwrap();
        let h = d.path();
        std::fs::create_dir_all(h.join("config/vvft")).unwrap();
        std::fs::create_dir_all(h.join("config/vcft")).unwrap();
        std::fs::write(
            h.join("config/vvft/vvft.env"),
            "AO_ESTATE_STORE=/est\nAO_VVFT_CLASS_LAB_NODES=ao02\n",
        )
        .unwrap();
        std::fs::write(
            h.join("config/vcft/vcft.env"),
            "AO_VCFT_SYSTEM_PODMAN=socket\nAO_VCFT_CLASS_LAB_NODES=ao03\nAO_VCFT_CLASS_INFRA_ACTS=restart\n",
        )
        .unwrap();
        let s = Settings::load_with(h, &|_| None);
        assert_eq!(s.get("invt.estate.store"), "/est");
        assert_eq!(s.get("invt.collect.system-podman"), "socket");
        assert_eq!(s.get("invt.class.infra.acts"), "restart");
        assert_eq!(
            s.get("invt.class.lab.nodes"),
            "ao02",
            "vvft's before vcft's"
        );
        let lab = s.aliased("invt.class.lab.nodes").unwrap();
        assert_eq!(lab.old, "vvft.class.lab.nodes");
        assert_eq!(lab.overruled, vec!["vcft.class.lab.nodes=ao03"]);
        assert_eq!(s.deprecated().len(), 4);
        assert!(s
            .deprecation_lines()
            .iter()
            .any(|l| l.contains("vcft.estate.system-podman")
                && l.contains("invt.collect.system-podman = socket")));
        assert!(!s.explicit("invt.estate.store"));
        // AO_ESTATE_STORE in the environment is the estate's own, no old name
        let s = Settings::load_with(d.path().join("none").as_path(), &|k| {
            (k == "AO_ESTATE_STORE" || k == "AO_VVFT_CLASS_TEST_SPREAD")
                .then(|| "nodes".to_string())
        });
        assert_eq!(s.get("invt.estate.store"), "");
        assert_eq!(s.get("invt.class.test.spread"), "nodes");
        // the invt name set: the old one is not read
        let s = Settings::load_with(h, &|k| {
            (k == "AO_INVT_CLASS_LAB_NODES").then(|| "all".to_string())
        });
        assert_eq!(s.get("invt.class.lab.nodes"), "all");
        assert!(s.aliased("invt.class.lab.nodes").is_none());
        // every alias names a setting of the catalogue
        let cat: serde_yaml::Value = serde_yaml::from_str(CATALOGUE).unwrap();
        for a in ALIASES {
            assert!(
                cat["settings"]
                    .as_sequence()
                    .unwrap()
                    .iter()
                    .any(|e| e["key"] == a.key),
                "{}",
                a.key
            );
        }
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
