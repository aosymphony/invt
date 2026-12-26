//! THE CHANGE EVENTS — a row that appeared, vanished or changed (its state,
//! node, class or labels), a node's security state that changed: handed to
//! the shared notifier, family ntfr (`aoex ntfr send`, through
//! `fndn_prim::call::ntfr`: `AO_NOTIFY_BIN`, else ntfr's binary by the
//! fleet's one search order), which routes them by
//! `$AO_HOME/config/estm/notify.toml` over the central file — a webhook, a
//! chat, a mail, a service desk. Nobody polls a listing.
//!
//! | event | severity | when |
//! |---|---|---|
//! | `estm.row.appeared` | info | a VM, container or platform appeared |
//! | `estm.row.vanished` | warning | a VM, container or platform vanished |
//! | `estm.row.changed` | info | its state, node, class, owner or another field changed |
//! | `estm.security.changed` | warning | a node's sudo, NOPASSWD ALL, listening ports or firewall changed |
//! | `estm.rows.changed` | info | more changes at once than estm.events.max: one notice that counts them |
//!
//! The first collection of a source raises nothing (every row would be
//! new). A process call: raising never fails the collection or the import;
//! what went wrong is one line on stderr. estm.events.enabled false: none raised.

use fndn_prim::call::ntfr;

use crate::history::{Change, Record};

/// The events estm raises: name, severity, what it says.
pub const EVENTS: &[(&str, &str, &str)] = &[
    ("estm.row.appeared", "info", "a VM, container or platform appeared in a collection or import"),
    ("estm.row.vanished", "warning", "a VM, container or platform is no longer in its source's collection or import"),
    ("estm.row.changed", "info", "a row's state, node, class, owner or another field changed"),
    ("estm.security.changed", "warning", "a node's sudo, NOPASSWD ALL, listening ports or firewall changed"),
    ("estm.rows.changed", "info", "more changes at once than estm.events.max: one notice that counts them"),
];

pub fn severity_of(event: &str) -> &'static str {
    EVENTS.iter().find(|(e, _, _)| *e == event).map(|(_, s, _)| *s).unwrap_or("info")
}

/// The event of one change.
pub fn event_of(c: &Change) -> &'static str {
    match (c.kind.as_str(), c.change.as_str()) {
        ("node", _) => "estm.security.changed",
        (_, "appeared") => "estm.row.appeared",
        (_, "vanished") => "estm.row.vanished",
        _ => "estm.row.changed",
    }
}

/// The notices of a record: one per change, or one that counts them when
/// they are more than `max`; none for a source's first write (`before`
/// empty).
pub fn notices(r: &Record, max: usize) -> Vec<ntfr::Notice> {
    if r.before.is_empty() || r.changes.is_empty() {
        return Vec::new();
    }
    if r.changes.len() > max {
        let count = |w: &str| r.changes.iter().filter(|c| c.change == w).count().to_string();
        let ev = "estm.rows.changed";
        return vec![ntfr::Notice::new(ev, severity_of(ev), format!("{} changes in {}", r.changes.len(), r.source))
            .text(format!("{} appeared, {} vanished, {} changed — aoex estm list changes --since {}", count("appeared"), count("vanished"), count("changed"), r.before))
            .label("source", &r.source)
            .field("appeared", count("appeared"))
            .field("vanished", count("vanished"))
            .field("changed", count("changed"))
            .field("at", &r.at)];
    }
    r.changes
        .iter()
        .map(|c| {
            let ev = event_of(c);
            let what = crate::history::fields_text(&serde_json::to_value(c).unwrap_or_default());
            let title = match c.change.as_str() {
                "changed" if c.kind == "node" => format!("the security state of {} changed", c.node),
                "changed" => format!("{} {} changed", c.kind, c.name),
                w => format!("{} {} {w}", c.kind, c.name),
            };
            ntfr::Notice::new(ev, severity_of(ev), title)
                .text(what.clone())
                .label("row", &c.row)
                .label("source", &r.source)
                .field("kind", &c.kind)
                .field("node", &c.node)
                .field("change", &c.change)
                .field("fields", what)
                .field("at", &r.at)
                .dedup(format!("estm:{}:{}:{}", c.row, c.change, r.at))
        })
        .collect()
}

/// Raise the notices, each within `limit`; the report lines (what was
/// sent where, what not and why — nothing routed is silence).
pub fn raise(list: &[ntfr::Notice], limit: std::time::Duration) -> Vec<String> {
    let style = ntfr::Style { prefix: "estm notify", sent: true, last_line: Some("the notifier refused") };
    list.iter().flat_map(|n| ntfr::send_within(n, limit).lines(n, style)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Change;

    fn rec(before: &str, n: usize) -> Record {
        Record {
            source: "collect:n1".into(),
            at: "2026-12-23T10:05:00Z".into(),
            by: "aoadm".into(),
            before: before.into(),
            changes: (0..n)
                .map(|i| Change { kind: "vm".into(), row: format!("x://h/v{i}"), name: format!("v{i}"), node: "n1".into(), change: if i == 0 { "vanished".into() } else { "appeared".into() }, ..Change::default() })
                .collect(),
        }
    }

    // tests: collect node, import findings
    #[test]
    fn each_change_is_an_event_of_its_kind_and_many_are_one_that_counts_them() {
        let n = notices(&rec("2026-12-23T10:00:00Z", 2), 20);
        assert_eq!(n.len(), 2);
        assert_eq!((n[0].event.as_str(), n[0].severity.as_str()), ("estm.row.vanished", "warning"));
        assert_eq!(n[1].event, "estm.row.appeared");
        assert!(n[0].labels.contains(&("row".to_string(), "x://h/v0".to_string())));
        let many = notices(&rec("2026-12-23T10:00:00Z", 5), 3);
        assert_eq!(many.len(), 1);
        assert_eq!(many[0].event, "estm.rows.changed");
        assert!(many[0].fields.contains(&("appeared".to_string(), "4".to_string())));
        assert!(notices(&rec("", 5), 20).is_empty(), "a source's first write raises nothing");
        let sec = Change { kind: "node".into(), change: "changed".into(), ..Change::default() };
        assert_eq!(event_of(&sec), "estm.security.changed");
        assert!(EVENTS.iter().all(|(e, s, _)| e.starts_with("estm.") && ["info", "warning"].contains(s)));
    }
}
