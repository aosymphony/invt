//! THE RELATIONS between the inventory's objects, to query: what runs on
//! what, who owns it, which service, lab and pod it belongs to, which image
//! and storage it uses. Nothing is stored: every relation is read from a
//! field a row already has, so a field a source does not say makes no
//! relation.
//!
//! | relation | from | to | read from |
//! |---|---|---|---|
//! | `on-platform` | VM, container, cloud resource | platform | the row's `platform` (a cloud resource's account) |
//! | `runs-on` | VM, container, platform | node | `node` |
//! | `in-cluster` | platform | cluster | `cluster` |
//! | `owned-by` | VM, container | account | the row's owner (overlay, lab, label) |
//! | `in-service` | VM, container | service | the label `service` |
//! | `in-lab` | VM, container | lab | a lab's row: the lab's owner names it |
//! | `in-pod` | container | pod | `pod` |
//! | `uses-image` | container | image | `image` |
//! | `stores-on` | VM | storage | each disk's `source` |
//!
//! An end is named by its id: a row's or a platform's URI, else
//! `<kind>:<name>` (`node:ao01`, `account:anna`, `service:shop`).

use std::collections::BTreeSet;

use serde_json::{json, Value};

/// The relations, in the order of the table.
pub const RELATIONS: &[&str] = &["on-platform", "runs-on", "in-cluster", "owned-by", "in-service", "in-lab", "in-pod", "uses-image", "stores-on"];

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").trim().to_string()
}

fn edge(out: &mut Vec<Value>, from: &Value, from_kind: &str, relation: &str, to_kind: &str, to: String, to_name: &str) {
    if to_name.is_empty() {
        return;
    }
    out.push(json!({
        "from": text(from, "uri"),
        "from_kind": from_kind,
        "from_name": text(from, "name"),
        "relation": relation,
        "to": to,
        "to_kind": to_kind,
        "to_name": to_name,
        "node": text(from, "node"),
        "source": text(from, "source"),
    }));
}

/// Every relation of these VM and container rows (as the listings show
/// them: with `kind`, `owner`, `lab`, `platform_name`) and platforms.
pub fn derive(rows: &[Value], platforms: &[Value]) -> Vec<Value> {
    let mut out = Vec::new();
    for r in rows {
        let kind = text(r, "kind");
        let platform = text(r, "platform");
        let pname = text(r, "platform_name");
        edge(&mut out, r, &kind, "on-platform", "platform", platform.clone(), if pname.is_empty() { &platform } else { &pname });
        let node = text(r, "node");
        edge(&mut out, r, &kind, "runs-on", "node", format!("node:{node}"), &node);
        let owner = text(r, "owner");
        edge(&mut out, r, &kind, "owned-by", "account", format!("account:{owner}"), &owner);
        let service = r["labels"]["service"].as_str().unwrap_or("").trim().to_string();
        edge(&mut out, r, &kind, "in-service", "service", format!("service:{service}"), &service);
        // a lab is named by its owner (the row says `lab: true` and whose)
        let lab = if r["lab"] == true { text(r, "lab_owner") } else { String::new() };
        edge(&mut out, r, &kind, "in-lab", "lab", format!("lab:{lab}"), &lab);
        let pod = text(r, "pod");
        edge(&mut out, r, &kind, "in-pod", "pod", format!("pod:{platform}/{pod}"), &pod);
        let image = text(r, "image");
        edge(&mut out, r, &kind, "uses-image", "image", format!("image:{image}"), &image);
        let mut seen = BTreeSet::new();
        for d in r["disks"].as_array().map(Vec::as_slice).unwrap_or(&[]) {
            let s = text(d, "source");
            if seen.insert(s.clone()) {
                edge(&mut out, r, &kind, "stores-on", "storage", format!("storage:{s}"), &s);
            }
        }
    }
    for p in platforms {
        let node = text(p, "node");
        edge(&mut out, p, "platform", "runs-on", "node", format!("node:{node}"), &node);
        let cluster = text(p, "cluster");
        edge(&mut out, p, "platform", "in-cluster", "cluster", format!("cluster:{cluster}"), &cluster);
    }
    out
}

/// The ends a word names: an id (a URI, a row's reference `estm:<URI>`,
/// `<kind>:<name>`), else every end of that name — ids, sorted, once each.
pub fn ends(edges: &[Value], word: &str) -> Vec<String> {
    let w = word.trim();
    let w = w.strip_prefix(crate::model::REF_SCHEME).unwrap_or(w);
    let mut ids = BTreeSet::new();
    let mut named = BTreeSet::new();
    for e in edges {
        for (id, name) in [("from", "from_name"), ("to", "to_name")] {
            if e[id] == w {
                ids.insert(w.to_string());
            }
            if e[name] == w {
                named.insert(text(e, id));
            }
        }
    }
    if ids.is_empty() { named } else { ids }.into_iter().collect()
}

/// The relations within `depth` steps of the ends `start`, followed in both
/// directions; each with `hops`, the step that reached it (1 = a relation
/// of a start end itself). The order of `edges` is kept.
pub fn reach(edges: &[Value], start: &[String], depth: usize) -> Vec<Value> {
    let mut known: BTreeSet<String> = start.iter().cloned().collect();
    let mut hops: Vec<Option<usize>> = vec![None; edges.len()];
    for step in 1..=depth.max(1) {
        let mut next = BTreeSet::new();
        for (i, e) in edges.iter().enumerate() {
            if hops[i].is_some() {
                continue;
            }
            let (f, t) = (text(e, "from"), text(e, "to"));
            if known.contains(&f) || known.contains(&t) {
                hops[i] = Some(step);
                next.insert(f);
                next.insert(t);
            }
        }
        if next.is_subset(&known) {
            break;
        }
        known.extend(next);
    }
    edges
        .iter()
        .zip(hops)
        .filter_map(|(e, h)| {
            h.map(|h| {
                let mut e = e.clone();
                e["hops"] = json!(h);
                e
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows() -> Vec<Value> {
        vec![
            json!({"kind": "vm", "uri": "libvirt+node://n1/system/web01", "name": "web01", "platform": "libvirt+node://n1/system", "platform_name": "n1-system", "node": "n1",
                   "owner": "anna", "lab": false, "labels": {"service": "shop"}, "source": "collect:n1",
                   "disks": [{"source": "/img/web01.qcow2"}, {"source": "/img/web01.qcow2"}, {"source": ""}]}),
            json!({"kind": "container", "uri": "podman+node://n1/system/db", "name": "db", "platform": "podman+node://n1/system", "platform_name": "", "node": "n1",
                   "owner": "", "labels": {"service": "shop"}, "image": "postgres:17", "pod": "data", "source": "collect:n1"}),
            json!({"kind": "vm", "uri": "proxmox://pve/vm/web01", "name": "web01", "platform": "proxmox://pve", "platform_name": "pve", "node": "", "owner": "bob", "lab": true, "lab_owner": "bob", "labels": {}}),
        ]
    }

    fn platforms() -> Vec<Value> {
        vec![
            json!({"uri": "libvirt+node://n1/system", "name": "n1-system", "kind": "vm", "node": "n1", "cluster": ""}),
            json!({"uri": "proxmox://pve", "name": "pve", "kind": "vm", "node": "", "cluster": "east"}),
        ]
    }

    fn has(e: &[Value], from: &str, rel: &str, to: &str) -> bool {
        e.iter().any(|x| x["from_name"] == from && x["relation"] == rel && x["to"] == to)
    }

    #[test]
    fn every_relation_is_read_from_a_field_and_an_empty_field_makes_none() {
        let e = derive(&rows(), &platforms());
        assert!(has(&e, "web01", "on-platform", "libvirt+node://n1/system"));
        assert!(has(&e, "web01", "runs-on", "node:n1"));
        assert!(has(&e, "web01", "owned-by", "account:anna"));
        assert!(has(&e, "web01", "in-service", "service:shop"));
        assert!(has(&e, "web01", "in-lab", "lab:bob"));
        assert_eq!(e.iter().filter(|x| x["relation"] == "in-lab").count(), 1);
        assert!(has(&e, "db", "in-pod", "pod:podman+node://n1/system/data"));
        assert!(has(&e, "db", "uses-image", "image:postgres:17"));
        assert!(has(&e, "n1-system", "runs-on", "node:n1"));
        assert!(has(&e, "pve", "in-cluster", "cluster:east"));
        // one disk source twice is one relation; the empty source none
        assert_eq!(e.iter().filter(|x| x["relation"] == "stores-on").count(), 1);
        // db has no owner, the Proxmox VM no node, n1-system no cluster
        assert!(!e.iter().any(|x| x["from_name"] == "db" && x["relation"] == "owned-by"));
        assert!(!e.iter().any(|x| x["from"] == "proxmox://pve/vm/web01" && x["relation"] == "runs-on"));
        assert_eq!(e.iter().filter(|x| x["relation"] == "in-cluster").count(), 1);
        // a platform without a name of its own is named by its URI
        assert!(e.iter().any(|x| x["from_name"] == "db" && x["relation"] == "on-platform" && x["to_name"] == "podman+node://n1/system"));
        assert!(e.iter().all(|x| RELATIONS.contains(&x["relation"].as_str().unwrap())));
        assert_eq!(e.iter().find(|x| x["from_name"] == "n1-system").unwrap()["from_kind"], "platform");
    }

    #[test]
    fn a_word_names_an_end_by_id_reference_or_name() {
        let e = derive(&rows(), &platforms());
        assert_eq!(ends(&e, "node:n1"), ["node:n1"]);
        assert_eq!(ends(&e, "n1"), ["node:n1"]);
        assert_eq!(ends(&e, "estm:proxmox://pve/vm/web01"), ["proxmox://pve/vm/web01"]);
        // a name two rows have names both
        assert_eq!(ends(&e, "web01"), ["libvirt+node://n1/system/web01", "proxmox://pve/vm/web01"]);
        assert_eq!(ends(&e, "shop"), ["service:shop"]);
        assert!(ends(&e, "nothing").is_empty());
    }

    #[test]
    fn reach_follows_both_directions_step_by_step() {
        let e = derive(&rows(), &platforms());
        let one = reach(&e, &["service:shop".to_string()], 1);
        assert_eq!(one.len(), 2);
        assert!(one.iter().all(|x| x["relation"] == "in-service" && x["hops"] == 1));
        let two = reach(&e, &["service:shop".to_string()], 2);
        // the two members' other relations, at the second step
        assert!(has(&two, "db", "uses-image", "image:postgres:17"));
        assert!(has(&two, "web01", "runs-on", "node:n1"));
        assert!(two.iter().any(|x| x["relation"] == "runs-on" && x["hops"] == 2));
        // the Proxmox VM shares nothing with the service within two steps
        assert!(!two.iter().any(|x| x["from"] == "proxmox://pve/vm/web01"));
        // the platform's node is reached at the third step through node:n1, not before
        assert!(!two.iter().any(|x| x["from_name"] == "n1-system" && x["relation"] == "in-cluster"));
        let far = reach(&e, &["service:shop".to_string()], 8);
        assert!(far.len() >= two.len() && far.len() < e.len());
        assert!(reach(&e, &["none".to_string()], 3).is_empty());
    }
}
