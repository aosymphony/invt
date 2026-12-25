//! THE HISTORY OF THE ROWS — what changed, when, from which source. Every
//! collection and every import is compared with the one it replaces; its
//! differences are kept beside the whole file, one record per change of
//! the store:
//!
//! | file | what |
//! |---|---|
//! | `estm/history/<source>/<time>.yaml` | one record: the source (`collect:<node>`, `import:<name>`), when, by whom, and its changes |
//!
//! A change: a row (VM, container, platform, a node's security state)
//! `appeared`, `vanished` or `changed`, with the fields that changed and
//! their values before and after. A record without changes is not written.
//! Records older than `estm.history.keep` (default 90d) are deleted when
//! their source writes its next one.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::Part;
use crate::store::Store;

/// One change of a row.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Change {
    /// vm | container | platform | node
    pub kind: String,
    /// the row's URI (a node's: its name)
    pub row: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub node: String,
    /// appeared | vanished | changed
    pub change: String,
    /// the fields that changed: name → {from, to}
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, FromTo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct FromTo {
    #[serde(default)]
    pub from: Value,
    #[serde(default)]
    pub to: Value,
}

/// One record: the changes one write of a source brought.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Record {
    pub source: String,
    pub at: String,
    #[serde(default)]
    pub by: String,
    /// when the part it replaced was written (empty: the first)
    #[serde(default)]
    pub before: String,
    pub changes: Vec<Change>,
}

/// The fields compared per kind (the identity, `source` and `seen` aside).
const VM_FIELDS: &[&str] = &["state", "node", "platform", "cpus", "memory_mib", "disks", "labels", "addresses", "uuid"];
const CONTAINER_FIELDS: &[&str] = &["state", "node", "platform", "image", "ports", "pod", "labels", "id"];
const PLATFORM_FIELDS: &[&str] = &["state", "reason", "name", "node", "cluster", "labels", "kind", "type"];

fn rows<T: Serialize>(list: &[T]) -> BTreeMap<String, Value> {
    list.iter()
        .filter_map(|x| serde_json::to_value(x).ok())
        .filter_map(|v| v["uri"].as_str().map(|u| (u.to_string(), v.clone())))
        .collect()
}

fn compare(kind: &str, fields: &[&str], old: &BTreeMap<String, Value>, new: &BTreeMap<String, Value>, out: &mut Vec<Change>) {
    let base = |v: &Value, change: &str| Change {
        kind: kind.into(),
        row: v["uri"].as_str().unwrap_or("").into(),
        name: v["name"].as_str().unwrap_or("").into(),
        node: v["node"].as_str().unwrap_or("").into(),
        change: change.into(),
        fields: BTreeMap::new(),
    };
    for (u, n) in new {
        match old.get(u) {
            None => out.push(base(n, "appeared")),
            Some(o) => {
                let mut c = base(n, "changed");
                for f in fields {
                    let (a, b) = (o.get(*f).cloned().unwrap_or(Value::Null), n.get(*f).cloned().unwrap_or(Value::Null));
                    let empty = |v: &Value| v.is_null() || v == &json!("") || v == &json!([]) || v == &json!({});
                    if a != b && !(empty(&a) && empty(&b)) {
                        c.fields.insert(f.to_string(), FromTo { from: a, to: b });
                    }
                }
                if !c.fields.is_empty() {
                    out.push(c);
                }
            }
        }
    }
    for (u, o) in old {
        if !new.contains_key(u) {
            out.push(base(o, "vanished"));
        }
    }
}

/// What a node's security state says in short: the sudo state and who has
/// NOPASSWD ALL, the listening ports, what the firewall opens.
fn security_digest(p: &Part) -> BTreeMap<String, Value> {
    let Some(s) = &p.security else { return BTreeMap::new() };
    let mut out = BTreeMap::new();
    out.insert("sudo".to_string(), json!(s.sudo.state));
    out.insert("nopasswd-all".to_string(), json!(s.sudo.nopasswd_all));
    out.insert("listening".to_string(), json!(s.ports.listening.iter().map(|l| format!("{}/{} {}", l.port, l.proto, l.addr)).collect::<Vec<_>>()));
    out.insert("firewall".to_string(), json!(s.ports.firewall));
    out.insert("open".to_string(), json!(s.ports.open));
    out
}

/// THE DIFFERENCES of a part against the one it replaces (`None`: the
/// first — every row appeared).
pub fn diff(old: Option<&Part>, new: &Part) -> Vec<Change> {
    let empty = Part::default();
    let old = old.unwrap_or(&empty);
    let mut out = Vec::new();
    compare("vm", VM_FIELDS, &rows(&old.vms), &rows(&new.vms), &mut out);
    compare("container", CONTAINER_FIELDS, &rows(&old.containers), &rows(&new.containers), &mut out);
    compare("platform", PLATFORM_FIELDS, &rows(&old.platforms), &rows(&new.platforms), &mut out);
    if !new.node.is_empty() && (old.security.is_some() || new.security.is_some()) {
        let (a, b) = (security_digest(old), security_digest(new));
        let mut c = Change { kind: "node".into(), row: new.node.clone(), name: new.node.clone(), node: new.node.clone(), change: "changed".into(), fields: BTreeMap::new() };
        if old.security.is_none() {
            c.change = "appeared".into();
        } else {
            for k in a.keys().chain(b.keys()).collect::<std::collections::BTreeSet<_>>() {
                let (x, y) = (a.get(k).cloned().unwrap_or(Value::Null), b.get(k).cloned().unwrap_or(Value::Null));
                if x != y {
                    c.fields.insert(format!("security.{k}"), FromTo { from: x, to: y });
                }
            }
        }
        if c.change == "appeared" || !c.fields.is_empty() {
            out.push(c);
        }
    }
    out
}

/// A source as a directory name (`collect:ao01` → `collect-ao01`).
pub fn source_dir(source: &str) -> String {
    source.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' }).collect()
}

/// A time as a file name (`2026-12-23T10:00:00Z` → `20261223T100000Z`).
fn stamp(at: &str) -> String {
    at.chars().filter(|c| c.is_ascii_alphanumeric()).collect()
}

/// When a record was written, from its `at`.
fn when(at: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(at).ok().map(|t| t.with_timezone(&chrono::Utc))
}

impl Store {
    pub fn history_dir(&self) -> PathBuf {
        self.dir.join("history")
    }

    /// The part a file holds now (none, or one that does not read: None).
    pub fn read_part(&self, file: &Path) -> Option<Part> {
        std::fs::read_to_string(file).ok().and_then(|t| serde_yaml::from_str(&t).ok())
    }

    /// Keep one record (whole, renamed into place) and delete this source's
    /// records older than `keep_s`. Returns the file written (none without
    /// changes) and how many old ones were deleted.
    pub fn record_history(&self, r: &Record, keep_s: u64) -> Result<(Option<PathBuf>, usize), String> {
        let dir = self.history_dir().join(source_dir(&r.source));
        let mut written = None;
        if !r.changes.is_empty() {
            let mut f = dir.join(format!("{}.yaml", stamp(&r.at)));
            let mut n = 1;
            while f.exists() {
                n += 1;
                f = dir.join(format!("{}-{n}.yaml", stamp(&r.at)));
            }
            let text = serde_yaml::to_string(r).map_err(|e| e.to_string())?;
            crate::store::write_atomic(&f, &text)?;
            written = Some(f);
        }
        let mut pruned = 0;
        if let Some(now) = when(&r.at) {
            for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "yaml") || Some(&p) == written.as_ref() {
                    continue;
                }
                let old = std::fs::read_to_string(&p).ok().and_then(|t| serde_yaml::from_str::<Record>(&t).ok()).and_then(|x| when(&x.at));
                if old.is_some_and(|t| (now - t).num_seconds() > keep_s as i64) && std::fs::remove_file(&p).is_ok() {
                    pruned += 1;
                }
            }
        }
        Ok((written, pruned))
    }

    /// Every record kept, oldest first; `since`: only those written after it.
    /// A file that does not read is said (`unread`).
    pub fn history(&self, since: Option<chrono::DateTime<chrono::Utc>>) -> (Vec<Record>, Vec<String>) {
        let mut out = Vec::new();
        let mut unread = Vec::new();
        for d in std::fs::read_dir(self.history_dir()).into_iter().flatten().flatten() {
            for e in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
                let p = e.path();
                if p.extension().is_none_or(|x| x != "yaml") {
                    continue;
                }
                match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_yaml::from_str::<Record>(&t).map_err(|e| e.to_string())) {
                    Ok(r) => {
                        if since.is_none_or(|s| when(&r.at).is_some_and(|t| t > s)) {
                            out.push(r);
                        }
                    }
                    Err(e) => unread.push(format!("{}: {e}", p.display())),
                }
            }
        }
        out.sort_by(|a, b| a.at.cmp(&b.at).then(a.source.cmp(&b.source)));
        (out, unread)
    }
}

/// `--since`: a time (RFC 3339, or a date `2026-12-23`) or a duration back
/// from now (`2h`, `7d`).
pub fn parse_since(v: &str, now: chrono::DateTime<chrono::Utc>) -> Result<chrono::DateTime<chrono::Utc>, String> {
    let v = v.trim();
    if let Some(t) = when(v) {
        return Ok(t);
    }
    if let Ok(d) = chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d") {
        return Ok(d.and_hms_opt(0, 0, 0).expect("midnight").and_utc());
    }
    crate::settings::parse_duration(v)
        .map(|s| now - chrono::Duration::seconds(s as i64))
        .ok_or_else(|| format!("{v:?}: a time (2026-12-23T10:00:00Z, 2026-12-23) or a duration back from now (90m, 2h, 7d)"))
}

/// [`parse_since`] now.
pub fn parse_since_now(v: &str) -> Result<chrono::DateTime<chrono::Utc>, String> {
    parse_since(v, chrono::Utc::now())
}

/// The changes of the records as rows: `{at, source, by, kind, row, name, node, change, fields}`.
pub fn change_rows(records: &[Record]) -> Vec<Value> {
    let mut out = Vec::new();
    for r in records {
        for c in &r.changes {
            let mut v = serde_json::to_value(c).unwrap_or(Value::Null);
            v["at"] = json!(r.at);
            v["source"] = json!(r.source);
            v["by"] = json!(r.by);
            if v.get("fields").is_none() {
                v["fields"] = json!({});
            }
            out.push(v);
        }
    }
    out
}

/// The fields of a change in words: `state running → shut off, cpus 2 → 4`.
pub fn fields_text(c: &Value) -> String {
    let say = |v: &Value| match v {
        Value::Null => "-".to_string(),
        Value::String(s) if s.is_empty() => "-".to_string(),
        Value::String(s) => s.clone(),
        o => o.to_string(),
    };
    c["fields"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(k, x)| format!("{k} {} → {}", say(&x["from"]), say(&x["to"])))
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Container, Vm};

    fn vm(name: &str, state: &str, cpus: u64) -> Vm {
        Vm { uri: format!("libvirt+node://n1/system/{name}"), name: name.into(), node: "n1".into(), state: state.into(), cpus: Some(cpus), seen: "t".into(), ..Vm::default() }
    }

    fn part(at: &str, vms: Vec<Vm>, containers: Vec<Container>) -> Part {
        Part { source: "collect:n1".into(), node: "n1".into(), at: at.into(), vms, containers, ..Part::default() }
    }

    // tests: show history, list changes
    #[test]
    fn a_collection_against_the_one_it_replaces_says_what_appeared_vanished_and_changed() {
        let a = part("2026-12-23T10:00:00Z", vec![vm("web01", "running", 2), vm("old", "running", 1)], vec![]);
        let mut b = part("2026-12-23T10:05:00Z", vec![vm("web01", "shut off", 4), vm("new", "running", 1)], vec![]);
        b.vms[0].seen = "later".into();
        let c = diff(Some(&a), &b);
        let by: BTreeMap<_, _> = c.iter().map(|x| (x.name.as_str(), x)).collect();
        assert_eq!(by["new"].change, "appeared");
        assert_eq!(by["old"].change, "vanished");
        let w = by["web01"];
        assert_eq!(w.change, "changed");
        assert_eq!(w.fields.keys().collect::<Vec<_>>(), ["cpus", "state"], "seen is no change");
        assert_eq!(w.fields["state"].to, json!("shut off"));
        assert!(diff(Some(&b), &b).is_empty(), "the same again: nothing");
        assert_eq!(diff(None, &a).len(), 2, "the first: every row appeared");
    }

    // tests: show history, list changes
    #[test]
    fn records_are_kept_per_source_read_since_and_pruned_after_keep() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        let rec = |at: &str, n: usize| Record { source: "collect:n1".into(), at: at.into(), by: "op".into(), before: String::new(), changes: vec![Change { kind: "vm".into(), row: format!("x://h/{n}"), change: "appeared".into(), ..Change::default() }] };
        let (f, _) = s.record_history(&rec("2026-12-01T00:00:00Z", 1), 86_400 * 90).unwrap();
        assert!(f.unwrap().ends_with("history/collect-n1/20261201T000000Z.yaml"));
        s.record_history(&rec("2026-12-20T00:00:00Z", 2), 86_400 * 90).unwrap();
        let none = Record { changes: vec![], ..rec("2026-12-20T00:00:01Z", 3) };
        assert_eq!(s.record_history(&none, 86_400).unwrap(), (None, 1), "nothing new written; the record of 12-01 older than a day deleted");
        let (all, unread) = s.history(None);
        assert!(unread.is_empty());
        assert_eq!(all.len(), 1);
        let since = parse_since("2026-12-19", chrono::Utc::now()).unwrap();
        assert_eq!(s.history(Some(since)).0.len(), 1);
        let since = parse_since("2026-12-21T00:00:00Z", chrono::Utc::now()).unwrap();
        assert!(s.history(Some(since)).0.is_empty());
        let rows = change_rows(&all);
        assert_eq!(rows[0]["source"], "collect:n1");
        assert_eq!(rows[0]["row"], "x://h/2");
    }

    // tests: list changes
    #[test]
    fn since_is_a_time_a_date_or_a_duration_back() {
        let now = chrono::DateTime::parse_from_rfc3339("2026-12-23T12:00:00Z").unwrap().with_timezone(&chrono::Utc);
        assert_eq!(parse_since("2h", now).unwrap().to_rfc3339(), "2026-12-23T10:00:00+00:00");
        assert_eq!(parse_since("7d", now).unwrap().to_rfc3339(), "2026-12-16T12:00:00+00:00");
        assert!(parse_since("last week", now).is_err());
        let c = json!({ "fields": { "state": { "from": "running", "to": "shut off" }, "cpus": { "from": 2, "to": 4 } } });
        assert_eq!(fields_text(&c), "cpus 2 → 4, state running → shut off");
    }
}
