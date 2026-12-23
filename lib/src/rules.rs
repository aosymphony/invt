//! THE DECLARED RULES — beside the five built-in class rules, rules an
//! operator writes, and the placements and rows the estate is declared to
//! have, checked against what was collected (drift). One file,
//! `$AO_HOME/config/estm/rules.yaml` (estm.rules.file names another):
//!
//! ```yaml
//! rules:                    # each row `when` selects must hold `require`
//!   - name: service-owner
//!     kind: vm              # vm | container | any (default any)
//!     when: class=service   # a --where expression; empty = every row
//!     require: owner!=      # the expression each selected row must hold
//!     severity: fail        # warn | fail (default warn)
//!     finding: a service VM without an owner
//! placements:               # a service's declared placement
//!   - service: shop         # the rows labelled service=shop
//!     kind: vm
//!     min: 2                # at least this many rows running
//!     nodes: 2              # on at least this many nodes
//!     only: [ao01, ao03]    # never elsewhere (optional)
//!     never: [ao02]         # never there (optional)
//!     severity: fail
//! expect:                   # rows the estate is declared to have
//!   - row: web01            # a URI or a name
//!     state: running        # optional: the state it must be in
//!     node: ao01            # optional: where it must run
//!     severity: fail
//! ```
//!
//! Each finding is a row of `check classes` like a built-in one: rule
//! `declared:<name>`, `placement:<service>`, `expect:<row>`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::query;

fn warn() -> String {
    "warn".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Rule {
    pub name: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub when: String,
    pub require: String,
    #[serde(default = "warn")]
    pub severity: String,
    #[serde(default)]
    pub finding: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Placement {
    pub service: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub min: Option<usize>,
    #[serde(default)]
    pub nodes: Option<usize>,
    #[serde(default)]
    pub only: Vec<String>,
    #[serde(default)]
    pub never: Vec<String>,
    #[serde(default = "warn")]
    pub severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Expect {
    pub row: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub node: String,
    #[serde(default = "warn")]
    pub severity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct Rules {
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub placements: Vec<Placement>,
    #[serde(default)]
    pub expect: Vec<Expect>,
}

/// Where the declared rules are: the setting's file, else `$AO_HOME/config/estm/rules.yaml`.
pub fn file(home: &Path, set: &str) -> PathBuf {
    let set = set.trim();
    if set.is_empty() {
        home.join("config").join("estm").join("rules.yaml")
    } else if Path::new(set).is_absolute() {
        PathBuf::from(set)
    } else {
        home.join(set)
    }
}

/// Read and check the declared rules; none there = none declared. What
/// does not hold is said, whole: every problem at once.
pub fn load(f: &Path) -> Result<Rules, String> {
    let text = match std::fs::read_to_string(f) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Rules::default()),
        Err(e) => return Err(format!("{}: {e}", f.display())),
    };
    let r: Rules = serde_yaml::from_str(&text).map_err(|e| format!("{}: {e}", f.display()))?;
    let mut bad = Vec::new();
    let sev = |s: &str| matches!(s, "warn" | "fail");
    let kind = |k: &str| matches!(k, "" | "any" | "vm" | "container");
    let mut names = BTreeSet::new();
    for x in &r.rules {
        if x.name.trim().is_empty() || !names.insert(x.name.clone()) {
            bad.push(format!("rule {:?}: a rule needs a name of its own", x.name));
        }
        if let Err(e) = query::parse(&x.when) {
            bad.push(format!("rule {}: when: {e}", x.name));
        }
        match query::parse(&x.require) {
            Err(e) => bad.push(format!("rule {}: require: {e}", x.name)),
            Ok(q) if q.is_empty() => bad.push(format!("rule {}: require is empty", x.name)),
            Ok(_) => {}
        }
        if !sev(&x.severity) || !kind(&x.kind) {
            bad.push(format!("rule {}: severity is warn or fail, kind vm, container or any", x.name));
        }
    }
    for p in &r.placements {
        if p.service.trim().is_empty() || !sev(&p.severity) || !kind(&p.kind) {
            bad.push(format!("placement {:?}: a service, severity warn or fail, kind vm, container or any", p.service));
        }
    }
    for e in &r.expect {
        if e.row.trim().is_empty() || !sev(&e.severity) {
            bad.push(format!("expect {:?}: a row, severity warn or fail", e.row));
        }
    }
    if bad.is_empty() {
        Ok(r)
    } else {
        Err(format!("{}: {}", f.display(), bad.join("; ")))
    }
}

fn kind_hit(want: &str, have: &str) -> bool {
    want.is_empty() || want == "any" || want == have
}

fn s<'a>(r: &'a Value, k: &str) -> &'a str {
    r[k].as_str().unwrap_or("")
}

/// THE FINDINGS of the declared rules over the listing rows (VMs and
/// containers with class, owner, labels): `{kind, target, class, node,
/// rule, severity, finding}` as the built-in rules'.
pub fn findings(r: &Rules, rows: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for x in &r.rules {
        let (Ok(when), Ok(req)) = (query::parse(&x.when), query::parse(&x.require)) else { continue };
        for row in rows.iter().filter(|row| kind_hit(&x.kind, s(row, "kind")) && when.matches(row)) {
            if !req.matches(row) {
                let what = if x.finding.is_empty() { format!("does not hold {}", x.require) } else { x.finding.clone() };
                out.push(json!({ "kind": s(row, "kind"), "target": s(row, "uri"), "class": row["class"], "node": s(row, "node"), "rule": format!("declared:{}", x.name), "severity": x.severity, "finding": format!("{} {}: {what}", s(row, "kind"), s(row, "name")) }));
            }
        }
    }
    for p in &r.placements {
        let mine: Vec<&Value> = rows.iter().filter(|row| kind_hit(&p.kind, s(row, "kind")) && row["labels"]["service"].as_str().map(str::trim) == Some(p.service.as_str())).collect();
        let running: Vec<&&Value> = mine.iter().filter(|row| crate::model::running(s(row, "state"))).collect();
        let nodes: BTreeSet<&str> = running.iter().map(|row| s(row, "node")).filter(|n| !n.is_empty()).collect();
        let mut say = |target: &str, node: &str, what: String| {
            out.push(json!({ "kind": if p.kind.is_empty() || p.kind == "any" { "service" } else { p.kind.as_str() }, "target": target, "class": "service", "node": node, "rule": format!("placement:{}", p.service), "severity": p.severity, "finding": what }));
        };
        if let Some(m) = p.min {
            if running.len() < m {
                say("", "", format!("service {} runs {} of the {m} declared", p.service, running.len()));
            }
        }
        if let Some(n) = p.nodes {
            if nodes.len() < n {
                say("", "", format!("service {} runs on {} node(s) ({}), {n} declared", p.service, nodes.len(), nodes.iter().copied().collect::<Vec<_>>().join(", ")));
            }
        }
        for row in &mine {
            let node = s(row, "node");
            if node.is_empty() {
                continue;
            }
            if p.never.iter().any(|n| n == node) || (!p.only.is_empty() && !p.only.iter().any(|n| n == node)) {
                say(s(row, "uri"), node, format!("service {}: {} {} runs on {node}, not a declared place", p.service, s(row, "kind"), s(row, "name")));
            }
        }
    }
    for e in &r.expect {
        let hits: Vec<&Value> = rows.iter().filter(|row| s(row, "uri") == e.row || s(row, "name") == e.row).collect();
        let mut say = |target: &str, node: &str, what: String| {
            out.push(json!({ "kind": "expected", "target": target, "class": Value::Null, "node": node, "rule": format!("expect:{}", e.row), "severity": e.severity, "finding": what }));
        };
        if hits.is_empty() {
            say(&e.row, &e.node, format!("{} is declared but not in the inventory", e.row));
            continue;
        }
        for row in hits {
            if !e.state.is_empty() && !s(row, "state").eq_ignore_ascii_case(&e.state) {
                say(s(row, "uri"), s(row, "node"), format!("{} is {}, declared {}", s(row, "name"), s(row, "state"), e.state));
            }
            if !e.node.is_empty() && s(row, "node") != e.node {
                say(s(row, "uri"), s(row, "node"), format!("{} runs on {}, declared on {}", s(row, "name"), s(row, "node"), e.node));
            }
        }
    }
    out
}

/// The rules in force as rows: the five built-in, then the declared.
pub fn listed(r: &Rules) -> Vec<Value> {
    let mut out: Vec<Value> = [
        ("owner", "a lab or test row has an owner", "warn"),
        ("nodes", "a row runs only on the nodes its class may run on (estm.class.<class>.nodes)", "warn"),
        ("spread", "the VMs of a class that spreads are not all on one node", "warn"),
        ("single-node", "a service has a placement on a second node", "warn; fail on estm.class.service.single-node-fail"),
        ("read-only", "an infra container offers no act", "warn"),
    ]
    .iter()
    .map(|(n, w, sv)| json!({ "rule": n, "source": "built-in", "what": w, "severity": sv }))
    .collect();
    for x in &r.rules {
        out.push(json!({ "rule": format!("declared:{}", x.name), "source": "declared", "what": format!("{}{} must hold {}", if x.kind.is_empty() || x.kind == "any" { "every row".to_string() } else { format!("every {}", x.kind) }, if x.when.is_empty() { String::new() } else { format!(" where {}", x.when) }, x.require), "severity": x.severity }));
    }
    for p in &r.placements {
        let mut w = vec![];
        if let Some(m) = p.min { w.push(format!("at least {m} running")); }
        if let Some(n) = p.nodes { w.push(format!("on at least {n} nodes")); }
        if !p.only.is_empty() { w.push(format!("only on {}", p.only.join(", "))); }
        if !p.never.is_empty() { w.push(format!("never on {}", p.never.join(", "))); }
        out.push(json!({ "rule": format!("placement:{}", p.service), "source": "declared", "what": format!("service {}: {}", p.service, w.join(", ")), "severity": p.severity }));
    }
    for e in &r.expect {
        out.push(json!({ "rule": format!("expect:{}", e.row), "source": "declared", "what": format!("{} is there{}{}", e.row, if e.state.is_empty() { String::new() } else { format!(", {}", e.state) }, if e.node.is_empty() { String::new() } else { format!(", on {}", e.node) }), "severity": e.severity }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Value> {
        vec![
            json!({ "kind": "vm", "uri": "x://n1/shop-a", "name": "shop-a", "node": "ao02", "state": "running", "class": "service", "owner": "", "labels": { "service": "shop" } }),
            json!({ "kind": "vm", "uri": "x://n1/shop-b", "name": "shop-b", "node": "ao02", "state": "shut off", "class": "service", "owner": "anna", "labels": { "service": "shop" } }),
            json!({ "kind": "container", "uri": "p://n1/db", "name": "db", "node": "ao01", "state": "running", "class": "infra", "owner": "", "labels": {} }),
        ]
    }

    fn rules() -> Rules {
        serde_yaml::from_str(
            "rules:\n- name: service-owner\n  kind: vm\n  when: class=service\n  require: owner!=\n  severity: fail\n  finding: a service VM without an owner\nplacements:\n- service: shop\n  kind: vm\n  min: 2\n  nodes: 2\n  never: [ao02]\n  severity: fail\nexpect:\n- row: db\n  state: running\n  node: ao03\n- row: mail01\n",
        )
        .unwrap()
    }

    // tests: check classes
    #[test]
    fn declared_rules_placements_and_expected_rows_are_findings() {
        let f = findings(&rules(), &rows());
        let by = |rule: &str| f.iter().filter(|x| x["rule"] == rule).collect::<Vec<_>>();
        let own = by("declared:service-owner");
        assert_eq!(own.len(), 1, "{f:?}");
        assert_eq!((own[0]["target"].as_str(), own[0]["severity"].as_str()), (Some("x://n1/shop-a"), Some("fail")));
        assert!(own[0]["finding"].as_str().unwrap().ends_with("a service VM without an owner"));
        let pl = by("placement:shop");
        assert_eq!(pl.len(), 4, "1 of 2 running, on 1 node, two on ao02: {pl:?}");
        let ex = by("expect:db");
        assert_eq!(ex.len(), 1, "db runs, but on ao01");
        assert!(ex[0]["finding"].as_str().unwrap().contains("declared on ao03"));
        assert!(by("expect:mail01")[0]["finding"].as_str().unwrap().contains("not in the inventory"));
        assert_eq!(listed(&rules()).len(), 5 + 3 + 1);
    }

    // tests: check classes
    #[test]
    fn a_rules_file_that_does_not_hold_says_every_problem_and_none_is_none() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("rules.yaml");
        assert_eq!(load(&f).unwrap(), Rules::default(), "no file: none declared");
        std::fs::write(&f, "rules:\n- name: a\n  require: class\n- name: a\n  require: owner!=\n  severity: never\nplacements:\n- service: ''\n").unwrap();
        let e = load(&f).unwrap_err();
        for w in ["rule a: require", "a rule needs a name of its own", "severity is warn or fail", "placement"] {
            assert!(e.contains(w), "{w}: {e}");
        }
        assert_eq!(super::file(Path::new("/h"), ""), PathBuf::from("/h/config/estm/rules.yaml"));
        assert_eq!(super::file(Path::new("/h"), "/r.yaml"), PathBuf::from("/r.yaml"));
    }
}
