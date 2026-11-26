//! THE CLASSES of the estate's VMs and containers — what a row is for, and
//! the rules that follow from it:
//!
//! | class | what | its rules |
//! |---|---|---|
//! | `lab` | a user's lab VM or container | an owner (`lab=<owner>`); only on the nodes invt.class.lab.nodes allows |
//! | `test` | a provider test lab | an owner; only on the nodes invt.class.test.nodes allows |
//! | `service` | what AO delivers or runs for the estate | spread over the nodes; each service placed on a second node (`service=<name>` names its placements; one node alone: WARN, FAIL on invt.class.service.single-node-fail, ao02); only on the nodes invt.class.service.nodes allows (`!ao02`: never on the public front door) |
//! | `infra` | AO's own infrastructure (Ceph, the login cluster, Pomerium …) | read only: its rows offer no act (invt.class.infra.acts) |
//!
//! Every class has its nodes (invt.class.<class>.nodes) and its acts on
//! containers (invt.class.<class>.acts: none · restart · all); the VM
//! classes lab, test and service their spread (invt.class.<class>.spread).
//! THEY ARE THE ESTATE'S CLASSES, one set: vvft places and gates VMs by
//! them, vcft gates containers by them, `check classes` holds the rows to
//! them.
//!
//! A row's class is its label `class=<class>`, else its platform's, else
//! `lab` for a lab row (`lab=<owner>`, `env=lab`, a user's session), else
//! for a container the class its name or image is recognised as
//! (invt.class.<class>.match), else none. `class=none` says it has none.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};

use crate::model::{Inventory, Platform, CLASSES};
use crate::settings::Settings;

fn label<'a>(m: &'a BTreeMap<String, String>, k: &str) -> Option<&'a str> {
    m.get(k).map(|v| v.trim()).filter(|v| !v.is_empty())
}

fn flag(v: &str) -> bool {
    matches!(v, "true" | "yes" | "1")
}

/// The lab of a row: (is a lab, its owner). `lab=<owner>` on the row or its
/// platform (the row's wins); `lab=false` = no lab; `env=lab` with
/// `owner=<account>`; a user's session engine (`…/user?account=<a>`).
pub fn lab_of(
    row: &BTreeMap<String, String>,
    platform: Option<&Platform>,
) -> (bool, Option<String>) {
    let empty = BTreeMap::new();
    let plat = platform.map(|p| &p.labels).unwrap_or(&empty);
    for m in [row, plat] {
        if let Some(l) = label(m, "lab") {
            if l == "false" || l == "no" {
                return (false, None);
            }
            let who = if flag(l) {
                label(m, "owner")
                    .or_else(|| label(plat, "owner"))
                    .map(str::to_string)
            } else {
                Some(l.to_string())
            };
            return (true, who);
        }
        if label(m, "env") == Some("lab") {
            return (
                true,
                label(m, "owner")
                    .or_else(|| label(plat, "owner"))
                    .map(str::to_string),
            );
        }
    }
    (false, None)
}

/// A `*` pattern (any run of characters), the whole of `s`.
pub fn glob(p: &str, s: &str) -> bool {
    fn go(p: &[u8], s: &[u8]) -> bool {
        match (p.first(), s.first()) {
            (None, None) => true,
            (Some(b'*'), _) => go(&p[1..], s) || (!s.is_empty() && go(p, &s[1..])),
            (Some(b'['), Some(c)) => {
                // a character class like [0-9]
                let Some(end) = p.iter().position(|b| *b == b']') else {
                    return false;
                };
                let set = &p[1..end];
                let hit = set
                    .windows(3)
                    .any(|w| w[1] == b'-' && w[0] <= *c && *c <= w[2])
                    || set.contains(c);
                hit && go(&p[end + 1..], &s[1..])
            }
            (Some(a), Some(b)) if a == b => go(&p[1..], &s[1..]),
            _ => false,
        }
    }
    go(p.as_bytes(), s.as_bytes())
}

/// The class a container's name or image is recognised as.
pub fn recognised(s: &Settings, name: &str, image: &str) -> Option<String> {
    let repo = image.split('@').next().unwrap_or("");
    let repo = match repo.rsplit_once(':') {
        Some((r, tag)) if !tag.contains('/') => r,
        _ => repo,
    };
    for c in ["infra", "service", "test"] {
        for p in s
            .get(&format!("invt.class.{c}.match"))
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
        {
            let hit = if p.contains('/') {
                glob(p, repo)
            } else {
                glob(p, name)
            };
            if hit {
                return Some(c.to_string());
            }
        }
    }
    None
}

/// A row's class: its label, its platform's, `lab` for a lab row, a
/// container's recognised class; None = none.
pub fn class_of(
    labels: &BTreeMap<String, String>,
    platform: Option<&Platform>,
    lab: bool,
    container: Option<(&Settings, &str, &str)>,
) -> Option<String> {
    let known = |c: &str| CLASSES.contains(&c).then(|| c.to_string());
    if label(labels, "class") == Some("none") {
        return None;
    }
    label(labels, "class")
        .and_then(known)
        .or_else(|| {
            platform
                .and_then(|p| label(&p.labels, "class"))
                .and_then(known)
        })
        .or_else(|| lab.then(|| "lab".to_string()))
        .or_else(|| container.and_then(|(s, n, i)| recognised(s, n, i)))
}

/// The nodes a class may run on, from `invt.class.<class>.nodes`: (only, never).
pub fn nodes_rule(s: &Settings, class: &str) -> (Vec<String>, Vec<String>) {
    let v = s.get(&format!("invt.class.{class}.nodes"));
    let names = |not: bool| {
        v.split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty() && *n != "all" && n.starts_with('!') == not)
            .map(|n| n.trim_start_matches('!').to_string())
            .collect::<Vec<_>>()
    };
    (names(false), names(true))
}

/// What a class allows on its containers when its setting does not hold:
/// infra none, every other all.
pub fn default_acts(class: &str) -> &'static str {
    if class == "infra" {
        "none"
    } else {
        "all"
    }
}

/// What the container rows of a class offer (invt.class.<class>.acts):
/// none · restart · all; no class = all.
pub fn acts(s: &Settings, class: Option<&str>) -> String {
    match class {
        Some(c) => {
            let v = s.get(&format!("invt.class.{c}.acts"));
            if matches!(v.as_str(), "none" | "restart" | "all") {
                v
            } else {
                default_acts(c).into()
            }
        }
        None => "all".into(),
    }
}

/// What the VM rows of a class offer: the infra class's acts, every other
/// all (a VM's class gates are vvft's: caps, protect, reset, move).
pub fn vm_acts(s: &Settings, class: Option<&str>) -> String {
    match class {
        Some("infra") => acts(s, class),
        _ => "all".into(),
    }
}

/// One service's VMs (URI, name) and the nodes they run on.
type Placements = (Vec<(String, String)>, BTreeSet<String>);

/// THE FINDINGS over the rows (`kind`, `uri`, `name`, `class`, `node`,
/// `lab_owner`, `labels`), each with its `severity` — `warn` or `fail`:
///
/// | rule | finding | severity |
/// |---|---|---|
/// | `owner` | a lab or test row without an owner | warn |
/// | `nodes` | a row on a node its class may not run on (invt.class.<class>.nodes) | warn |
/// | `spread` | every VM of a class that spreads (invt.class.<class>.spread nodes; service by default) on one node | warn |
/// | `single-node` | a service with no placement on another node: its VMs (the same `service=<name>` label; a VM without one is a service of its own) all on one node | warn; fail on a node of invt.class.service.single-node-fail (ao02) |
/// | `read-only` | an infra container that offers acts | warn |
pub fn findings(rows: &[Value], s: &Settings) -> Vec<Value> {
    let mut out = Vec::new();
    let spreads = |c: &str| s.get(&format!("invt.class.{c}.spread")) == "nodes";
    let spread = spreads("service");
    let fail_on = s.list("invt.class.service.single-node-fail");
    // per class that spreads: its VMs counted and their nodes
    let mut class_nodes: BTreeMap<String, (usize, BTreeSet<String>)> = BTreeMap::new();
    // a service's placements: service name → (its VMs, their nodes)
    let mut services: BTreeMap<String, Placements> = BTreeMap::new();
    for r in rows {
        let Some(c) = r["class"].as_str() else {
            continue;
        };
        let kind = r["kind"].as_str().unwrap_or("");
        let uri = r["uri"].as_str().unwrap_or("");
        let node = r["node"].as_str().unwrap_or("");
        let mut say = |rule: &str, what: String| {
            out.push(json!({ "kind": kind, "target": uri, "class": c, "node": node, "rule": rule, "severity": "warn", "finding": what }))
        };
        if matches!(c, "lab" | "test") && r["lab_owner"].as_str().is_none_or(str::is_empty) {
            say(
                "owner",
                format!("a {c} {kind} without an owner — label it lab=<owner>"),
            );
        }
        let (only, never) = nodes_rule(s, c);
        if node.is_empty() {
            // where it runs is not known: no node rule
        } else if never.iter().any(|n| n == node) {
            say(
                "nodes",
                format!("a {c} {kind} may not run on {node} (invt.class.{c}.nodes)"),
            );
        } else if !only.is_empty() && !only.iter().any(|n| n == node) {
            say(
                "nodes",
                format!(
                    "a {c} {kind} runs on {} only, not on {node} (invt.class.{c}.nodes)",
                    only.join(", ")
                ),
            );
        }
        if kind == "vm" && c != "infra" && spreads(c) {
            let e = class_nodes.entry(c.to_string()).or_default();
            e.0 += 1;
            e.1.insert(node.to_string());
        }
        if c == "service" && kind == "vm" && !node.is_empty() {
            let name = r["labels"]["service"]
                .as_str()
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(|x| format!("service:{x}"))
                .unwrap_or_else(|| format!("vm:{uri}"));
            let e = services.entry(name).or_default();
            e.0.push((
                uri.to_string(),
                r["name"].as_str().unwrap_or(uri).to_string(),
            ));
            e.1.insert(node.to_string());
        }
        if c == "infra" && kind == "container" && acts(s, Some("infra")) != "none" {
            say("read-only", format!("an infra container offers acts ({}) — infra containers are read only (invt.class.infra.acts none)", acts(s, Some("infra"))));
        }
    }
    for (c, (count, nodes)) in class_nodes {
        if count > 1 && nodes.len() == 1 {
            let n = nodes.into_iter().next().unwrap_or_default();
            out.push(json!({ "kind": "vm", "target": "", "class": c, "node": n, "rule": "spread", "severity": "warn", "finding": format!("every {c} VM runs on {n} alone — spread them over the nodes (a node's maintenance or loss takes them all)") }));
        }
    }
    if spread {
        for (key, (vms, nodes)) in services {
            if nodes.len() != 1 {
                continue;
            }
            let n = nodes.into_iter().next().unwrap_or_default();
            let fail = fail_on.contains(&n);
            let what = match key.strip_prefix("service:") {
                Some(svc) => format!("service {svc} runs on {n} only ({} VM(s)) — no placement on another node", vms.len()),
                None => format!("service VM {} runs on {n} only — no second placement on another node (label the placements service=<name>)", vms[0].1),
            };
            let tail = if fail {
                format!("; FAIL on {n} (invt.class.service.single-node-fail)")
            } else {
                String::new()
            };
            for (uri, _) in &vms {
                out.push(json!({ "kind": "vm", "target": uri, "class": "service", "node": n, "rule": "single-node", "severity": if fail { "fail" } else { "warn" }, "finding": format!("{what}{tail}") }));
            }
        }
    }
    out
}

/// The findings counted by severity: (warn, fail).
pub fn counts(f: &[Value]) -> (usize, usize) {
    let fail = f.iter().filter(|x| x["severity"] == "fail").count();
    (f.len() - fail, fail)
}

/// The class-related fields of the inventory's rows, by URI: class, lab,
/// lab_owner, acts.
pub fn enrich(inv: &Inventory, s: &Settings) -> (BTreeMap<String, Value>, BTreeMap<String, Value>) {
    let mut vms = BTreeMap::new();
    for v in &inv.vms {
        let p = inv.platform(&v.platform);
        let (lab, owner) = lab_of(&v.labels, p);
        let class = class_of(&v.labels, p, lab, None);
        vms.insert(v.uri.clone(), json!({ "class": class, "lab": lab, "lab_owner": owner, "acts": vm_acts(s, class.as_deref()) }));
    }
    let mut cts = BTreeMap::new();
    for c in &inv.containers {
        let p = inv.platform(&c.platform);
        let (mut lab, mut owner) = lab_of(&c.labels, p);
        if !lab {
            if let Some(a) = c.platform.split("/user?account=").nth(1) {
                // a user's own rootless Podman is that account's
                if !a.is_empty() && !matches!(a, "aoadm" | "root") {
                    lab = true;
                    owner = Some(a.to_string());
                }
            }
        }
        let class = class_of(&c.labels, p, lab, Some((s, &c.name, &c.image)));
        cts.insert(c.uri.clone(), json!({ "class": class, "lab": lab, "lab_owner": owner, "acts": acts(s, class.as_deref()) }));
    }
    (vms, cts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(pairs: &[(&str, &str)]) -> Settings {
        let mut s = Settings::load_with(std::path::Path::new("/nonexistent"), &|_| None);
        for (k, v) in pairs {
            s.set(k, v);
        }
        s
    }

    fn m(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    // tests: list containers
    #[test]
    fn a_class_is_the_rows_then_the_platforms_then_lab_then_recognised() {
        let p = Platform {
            labels: m(&[("class", "test")]),
            ..Platform::default()
        };
        let s = st(&[]);
        assert_eq!(
            class_of(&m(&[("class", "service")]), Some(&p), false, None).as_deref(),
            Some("service")
        );
        assert_eq!(
            class_of(&m(&[]), Some(&p), true, None).as_deref(),
            Some("test")
        );
        assert_eq!(class_of(&m(&[]), None, true, None).as_deref(), Some("lab"));
        assert_eq!(class_of(&m(&[("class", "prod")]), None, false, None), None);
        assert_eq!(
            class_of(&m(&[("class", "none")]), Some(&p), true, None),
            None
        );
        assert_eq!(
            class_of(
                &m(&[]),
                None,
                false,
                Some((&s, "ceph-abc-mon-ao02", "quay.io/ceph/ceph:v19"))
            )
            .as_deref(),
            Some("infra")
        );
        assert_eq!(
            class_of(
                &m(&[]),
                None,
                false,
                Some((&s, "x", "quay.io/ceph/ceph@sha256:1"))
            )
            .as_deref(),
            Some("infra")
        );
        assert_eq!(
            class_of(
                &m(&[]),
                None,
                false,
                Some((&s, "ao-greptime", "docker.io/greptime/greptimedb:v0.9"))
            )
            .as_deref(),
            Some("service")
        );
        assert_eq!(
            class_of(
                &m(&[]),
                None,
                false,
                Some((&s, "kind-worker2", "kindest/node"))
            )
            .as_deref(),
            Some("test")
        );
        assert_eq!(
            class_of(&m(&[]), None, false, Some((&s, "web", "nginx"))),
            None
        );
    }

    // tests: list vms
    #[test]
    fn the_lab_and_its_owner() {
        let p = Platform {
            labels: m(&[("owner", "anna")]),
            ..Platform::default()
        };
        assert_eq!(
            lab_of(&m(&[("lab", "bs29")]), None),
            (true, Some("bs29".into()))
        );
        assert_eq!(
            lab_of(&m(&[("lab", "true")]), Some(&p)),
            (true, Some("anna".into()))
        );
        assert_eq!(
            lab_of(&m(&[("env", "lab"), ("owner", "x")]), None),
            (true, Some("x".into()))
        );
        assert_eq!(lab_of(&m(&[("lab", "false")]), None), (false, None));
        assert_eq!(lab_of(&m(&[]), None), (false, None));
    }

    fn row(kind: &str, uri: &str, class: &str, node: &str, owner: Option<&str>) -> Value {
        json!({ "kind": kind, "uri": uri, "class": class, "node": node, "lab_owner": owner })
    }

    // tests: check classes
    #[test]
    fn a_service_vm_never_only_on_one_node_nor_on_a_node_it_may_not_run_on() {
        let s = st(&[("invt.class.service.nodes", "!ao02")]);
        let rows = vec![
            row("vm", "a", "service", "ao02", None),
            row("vm", "b", "service", "ao02", None),
            row("vm", "l", "lab", "ao03", None),
            row("vm", "t", "test", "ao01", Some("bs29")),
        ];
        let f = findings(&rows, &s);
        let rules: Vec<&str> = f.iter().map(|x| x["rule"].as_str().unwrap()).collect();
        assert_eq!(
            rules,
            vec![
                "nodes",
                "nodes",
                "owner",
                "spread",
                "single-node",
                "single-node"
            ],
            "{f:?}"
        );
        assert!(f[3]["finding"].as_str().unwrap().contains("ao02 alone"));
        let s = st(&[("invt.class.service.nodes", "ao01,ao03")]);
        let f = findings(
            &[svc("a", "ao01", Some("web")), svc("b", "ao03", Some("web"))],
            &s,
        );
        assert!(
            f.is_empty(),
            "two placements of one service on two nodes: {f:?}"
        );
        let f = findings(&[row("vm", "a", "service", "ao02", None)], &st(&[]));
        assert_eq!(
            (f.len(), &f[0]["rule"]),
            (1, &json!("single-node")),
            "one service VM alone on one node is a finding too: {f:?}"
        );
        assert!(findings(
            &[row("vm", "a", "service", "ao02", None)],
            &st(&[("invt.class.service.spread", "any")])
        )
        .is_empty());
    }

    fn svc(uri: &str, node: &str, service: Option<&str>) -> Value {
        let mut r = row("vm", uri, "service", node, None);
        r["name"] = json!(uri);
        if let Some(x) = service {
            r["labels"] = json!({ "service": x });
        }
        r
    }

    // tests: check classes
    #[test]
    fn a_service_without_a_second_placement_warns_and_fails_on_the_fail_nodes() {
        let rows = vec![
            svc("web-1", "ao01", Some("web")),
            svc("web-2", "ao03", Some("web")),
            svc("db-1", "ao01", Some("db")),
            svc("db-2", "ao01", Some("db")),
            svc("solo", "ao03", None),
            svc("front", "ao02", None),
        ];
        let f = findings(&rows, &st(&[]));
        let got: Vec<(&str, &str, &str)> = f
            .iter()
            .map(|x| {
                (
                    x["rule"].as_str().unwrap(),
                    x["target"].as_str().unwrap(),
                    x["severity"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                ("single-node", "db-1", "warn"),
                ("single-node", "db-2", "warn"),
                ("single-node", "front", "fail"),
                ("single-node", "solo", "warn"),
            ],
            "web is placed on two nodes; db twice but on ao01 alone; front on ao02 (the default fail node): {f:?}"
        );
        assert!(f[0]["finding"]
            .as_str()
            .unwrap()
            .contains("service db runs on ao01 only (2 VM(s))"));
        assert!(f[2]["finding"]
            .as_str()
            .unwrap()
            .contains("FAIL on ao02 (invt.class.service.single-node-fail)"));
        assert_eq!(counts(&f), (3, 1));
        // the fail nodes are a setting: none = a warning everywhere, ao03 fails solo
        let f = findings(&rows, &st(&[("invt.class.service.single-node-fail", "")]));
        assert_eq!(counts(&f), (4, 0));
        let f = findings(
            &rows,
            &st(&[("invt.class.service.single-node-fail", "ao03, ao02")]),
        );
        assert_eq!(counts(&f), (2, 2));
        // a VM with no node said (an import) is no placement finding
        assert!(findings(&[svc("x", "", None)], &st(&[])).is_empty());
    }

    // tests: check classes
    #[test]
    fn infra_containers_are_read_only() {
        let rows = vec![row(
            "container",
            "podman+node://ao02/system/ceph-mon",
            "infra",
            "ao02",
            None,
        )];
        assert!(findings(&rows, &st(&[])).is_empty());
        let f = findings(&rows, &st(&[("invt.class.infra.acts", "restart")]));
        assert_eq!(f[0]["rule"], "read-only");
        assert_eq!(acts(&st(&[]), Some("infra")), "none");
        assert_eq!(acts(&st(&[]), Some("service")), "all");
    }

    #[test]
    fn globs() {
        assert!(glob("*-worker[0-9]*", "kind-worker2"));
        assert!(glob("ceph-*", "ceph-x"));
        assert!(!glob("ceph-*", "xceph-x"));
        assert!(glob("*/ceph/ceph*", "quay.io/ceph/ceph"));
    }

    // tests: check classes
    #[test]
    fn every_class_has_its_nodes_its_spread_and_its_acts() {
        let rows = vec![
            row("vm", "a", "lab", "ao01", Some("anna")),
            row("vm", "b", "lab", "ao01", Some("bob")),
            row("container", "c", "test", "ao03", Some("anna")),
        ];
        let s = st(&[
            ("invt.class.lab.nodes", "ao02"),
            ("invt.class.lab.spread", "nodes"),
            ("invt.class.test.nodes", "!ao03"),
        ]);
        let f = findings(&rows, &s);
        let rules: Vec<(&str, &str)> = f
            .iter()
            .map(|x| (x["rule"].as_str().unwrap(), x["target"].as_str().unwrap()))
            .collect();
        assert_eq!(
            rules,
            vec![
                ("nodes", "a"),
                ("nodes", "b"),
                ("nodes", "c"),
                ("spread", "")
            ]
        );
        assert!(f[0]["finding"]
            .as_str()
            .unwrap()
            .contains("invt.class.lab.nodes"));
        assert!(
            findings(&rows, &st(&[])).is_empty(),
            "the defaults: every node, no lab spread"
        );
        assert_eq!(acts(&st(&[]), Some("lab")), "all");
        assert_eq!(
            acts(&st(&[("invt.class.lab.acts", "restart")]), Some("lab")),
            "restart"
        );
        assert_eq!(
            acts(&st(&[("invt.class.test.acts", "bogus")]), Some("test")),
            "all"
        );
        assert_eq!(
            vm_acts(&st(&[("invt.class.service.acts", "none")]), Some("service")),
            "all",
            "a VM's gates are vvft's"
        );
    }
}
