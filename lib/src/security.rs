//! THE SECURITY TABLE — one row per node, VM and container, READ ONLY (no
//! fixes; a row offers the families' commands that fix):
//!
//! | column | read from | without it |
//! |---|---|---|
//! | certificates | the cert family's inventory (`$AO_DATA/cert/inventory/*.json`): the records naming the row, their earliest expiry | `unknown — needs cert` |
//! | secrets not in safe | the env and yaml files under `$AO_HOME/config` holding a secret-named key with a literal value (names only, never a value) — safe's rule | `unknown — needs safe` |
//! | sudo | `/etc/sudoers` and `/etc/sudoers.d` (a node's collection; the files, else the answer of the node's root-owned read helper as the node publishes it, `/run/ao-read`): who has rules, NOPASSWD ALL flagged | `unknown — <why not read>` and how to install the helper |
//! | ports | `ss -Htlnu` against the active firewalld zones (`firewall-cmd`): what listens and is open, what listens behind the firewall, what is open with nothing listening | `unknown — <why>` |
//! | four eyes | user's requirements (`requirements.yaml` beside the roles file, `$AO_HOME/config`), read as the router reads it (`usrl_lib::requirements::four_eyes_summary`): production, the rules asking four eyes | `unknown — needs user` |
//! | patches | iclm's compliance report (`aoex iclm host compliance`): the errata the row's operating system lacks, by severity, with their CVEs; a VM is the host of its name | `unknown — needs iclm`, or why it was not judged |
//! | break-glass | user's account store (`$AO_DATA/ao/users.toml`, `AO_USERS_FILE`) as `aoex usrm show break-glass` sees it (`usrl_lib::break_glass::view`): sealed, open, disabled, missing, none | `unknown — needs user` |

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::collect::Runner;
use crate::model::Inventory;
use crate::Roots;

pub use fndn_noderead::ports::{loopback, opened, parse_ss, ports, Listen, Ports};
pub use fndn_noderead::sudoers::{parse_helper, parse_sudoers, published_reading, read_sudoers, Sudo, SudoRule, HELPER_HEADER, HELPER_HINT, PUBLISHED_MAX_AGE_S};

/// A node's collected security state.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct NodeSecurity {
    pub at: String,
    pub sudo: Sudo,
    pub ports: Ports,
}

// ── sudoers ─────────────────────────────────────────────────────────────

/// Where the sudoers are (AO_ESTM_SUDOERS names another file: a test's).
pub fn sudoers_path() -> PathBuf {
    fndn_noderead::sudoers::sudoers_path("AO_ESTM_SUDOERS")
}

/// A node's sudoers, as the collector reads them: the files, else the read
/// helper's answer as the node publishes it; else, for a login shell on a
/// host with an older kit's sudoers rule, `sudo -n <helper>`.
pub fn read_node_sudoers(r: &dyn Runner, main: &Path, helper: &str, readings: &Path) -> Sudo {
    fndn_noderead::sudoers::read_node_sudoers(r, main, helper, readings, fndn_noderead::sudoers::Ask::Sudo)
}

/// THE NODE'S SECURITY STATE, collected on the node.
pub fn collect_node(
    r: &dyn Runner,
    _roots: &Roots,
    at: &str,
    sudoers_helper: &str,
    readings: &str,
) -> NodeSecurity {
    NodeSecurity {
        at: at.into(),
        sudo: read_node_sudoers(r, &sudoers_path(), sudoers_helper, Path::new(readings)),
        ports: ports(r),
    }
}

// ── the estate's state: certificates, secrets, four eyes, break-glass ───

/// One certificate of the cert family's inventory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cert {
    pub id: String,
    pub not_after: String,
    pub status: String,
    /// the record as text (a row is matched by its name in it)
    pub text: String,
}

/// The cert family's inventory, or why there is none to read.
pub fn certs(roots: &Roots, installed: &dyn Fn(&str) -> bool) -> Result<Vec<Cert>, String> {
    if !installed("cert") {
        return Err("unknown — needs cert".into());
    }
    let dir = roots.data.join("cert").join("inventory");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return Err("unknown — no certificate inventory yet (aoex cert import certificate)".into());
    };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let Ok(text) = std::fs::read_to_string(e.path()) else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let id = v["spec"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| v["spec"].to_string());
        out.push(Cert {
            id,
            not_after: v["not_after"].as_str().unwrap_or("").to_string(),
            status: v["status"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| v["status"].to_string()),
            text,
        });
    }
    out.sort_by(|a, b| a.not_after.cmp(&b.not_after));
    Ok(out)
}

/// The certificates of a row (those naming it), said: the earliest expiry,
/// days left, expiring within `warn` days.
pub fn cert_cell(
    all: &Result<Vec<Cert>, String>,
    name: &str,
    warn: i64,
    now: chrono::DateTime<chrono::Utc>,
) -> Value {
    let list = match all {
        Err(why) => return json!({ "state": "unknown", "text": why }),
        Ok(l) => l,
    };
    let mine: Vec<&Cert> = list
        .iter()
        .filter(|c| {
            !name.is_empty()
                && (c.text.contains(&format!("\"{name}"))
                    || c.text.contains(&format!("{name}."))
                    || c.text.contains(&format!("{name}:")))
        })
        .collect();
    let Some(first) = mine.first() else {
        return json!({ "state": "none", "count": 0, "text": "none recorded" });
    };
    let days = chrono::DateTime::parse_from_rfc3339(&first.not_after)
        .map(|t| (t.with_timezone(&chrono::Utc) - now).num_days())
        .ok();
    let state = match days {
        Some(d) if d < 0 => "expired",
        Some(d) if d <= warn => "expiring",
        Some(_) => "valid",
        None => "unknown",
    };
    let text = match days {
        Some(d) if d < 0 => format!("{} expired {} d ago", first.id, -d),
        Some(d) => format!(
            "{} expires in {d} d ({})",
            first.id,
            &first.not_after[..first.not_after.len().min(10)]
        ),
        None => format!("{}: expiry not read", first.id),
    };
    json!({ "state": state, "count": mine.len(), "earliest": first.not_after, "days": days, "certificate": first.id, "text": if mine.len() > 1 { format!("{text}; {} more", mine.len() - 1) } else { text } })
}

/// Is this value a reference, a placeholder or nothing (no secret value)?
/// A reference is one of the fleet's (`fndn_prim::secret`: env: · file: ·
/// vault: · credential: · safe://), well formed or not, or one of the
/// secret stores' key schemes (keyfile:, vault-kv:, vault-transit:).
fn not_a_value(v: &str) -> bool {
    use fndn_prim::secret::{RefError, SecretRef};
    let v = v.trim().trim_matches('"').trim_matches('\'');
    v.is_empty()
        || matches!(SecretRef::parse(v), Ok(_) | Err(RefError::Malformed { .. }))
        || ["keyfile:", "vault-kv:", "vault-transit:", "$", "/", "~", "<", "{{"].iter().any(|p| v.starts_with(p))
        || matches!(v.to_ascii_lowercase().as_str(), "true" | "false" | "none" | "null" | "changeme" | "required" | "example" | "redacted" | "xxx")
        || (v.len() <= 6 && v.chars().all(|c| c.is_ascii_digit()))
}

/// Does a key of an env or yaml file name a secret? The fleet's one
/// secret-name rule (`fndn_prim::secret::is_secret_name`, semantics owned
/// by safe).
fn secret_named(k: &str) -> bool {
    fndn_prim::is_secret_name(k)
}

/// The secrets of AO's configuration not in safe: a secret-named key with
/// a literal value in an env or yaml file under `$AO_HOME/config` (names
/// and files only — a value is never read out).
pub fn secrets(roots: &Roots, installed: &dyn Fn(&str) -> bool) -> Value {
    if !installed("safe") {
        return json!({ "state": "unknown", "text": "unknown — needs safe" });
    }
    let mut found = Vec::new();
    let mut stack = vec![roots.home.join("config")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
                continue;
            }
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if !(name.ends_with(".env") || name.ends_with(".yaml") || name.ends_with(".yml")) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else {
                continue;
            };
            for l in text.lines() {
                let t = l.trim();
                if t.starts_with('#') || t.contains("safe-scan: allow") {
                    continue;
                }
                let Some((k, v)) = t.split_once('=').or_else(|| t.split_once(": ")) else {
                    continue;
                };
                let k = k
                    .trim()
                    .trim_start_matches("export ")
                    .trim()
                    .trim_start_matches("- ")
                    .to_ascii_lowercase();
                if secret_named(&k) && !not_a_value(v) {
                    let rel = p
                        .strip_prefix(&roots.home)
                        .unwrap_or(&p)
                        .display()
                        .to_string();
                    found.push(format!("{rel}: {}", k.to_ascii_uppercase()));
                }
            }
        }
    }
    found.sort();
    let text = if found.is_empty() {
        "none — every secret is a reference".to_string()
    } else {
        format!(
            "{} not in safe: {}",
            found.len(),
            found.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
        ) + if found.len() > 3 { " …" } else { "" }
    };
    json!({ "state": if found.is_empty() { "ok" } else { "found" }, "count": found.len(), "secrets": found, "text": text })
}

/// The four eyes in force: user's requirements file (production, the rules
/// asking four eyes) — the built-in rule on a production estate. Read as the
/// router reads it ([`usrl_lib::requirements::four_eyes_summary`]); a file
/// the router refuses is `unknown` with the reason (the router fails closed
/// on it).
pub fn four_eyes(roots: &Roots, installed: &dyn Fn(&str) -> bool) -> Value {
    if !installed("usrm") && !installed("idpr") {
        return json!({ "state": "unknown", "text": "unknown — needs usrm" });
    }
    let f = usrl_lib::requirements::requirements_file_in(&roots.home);
    let s = match usrl_lib::requirements::four_eyes_summary(&f) {
        Ok(s) => s,
        Err(e) => return json!({ "state": "unknown", "text": format!("unknown — {e}") }),
    };
    let (production, extra) = (s.production, s.rules);
    if !production && extra == 0 {
        return json!({ "state": "off", "production": false, "rules": 0, "text": "off — a laboratory estate (production: false), no rule asks four eyes" });
    }
    let text = match (production, extra) {
        (true, 0) => {
            "on — the built-in rule: a platform administrator's destructive command".to_string()
        }
        (true, n) => format!("on — the built-in rule and {n} rule(s) of requirements.yaml"),
        (false, n) => format!("on — {n} rule(s) of requirements.yaml (a laboratory estate)"),
    };
    json!({ "state": "on", "production": production, "rules": extra, "text": text })
}

/// The break-glass account as the usrm family sees it
/// ([`usrl_lib::break_glass::view`] of the store `$AO_DATA/ao/users.toml`,
/// `AO_USERS_FILE` overrides): sealed, open (its seal broken — when),
/// disabled, missing (gone, or administers no more), none defined; a store
/// that cannot be read here is `unknown` with the reason.
pub fn break_glass(roots: &Roots, installed: &dyn Fn(&str) -> bool) -> Value {
    if !installed("usrm") {
        return json!({ "state": "unknown", "text": "unknown — needs usrm" });
    }
    let v = match usrl_lib::break_glass::view_in(&roots.home, &roots.data) {
        Ok(Some(v)) => v,
        Ok(None) => return json!({ "state": "none", "text": "none defined (aoex usrm define break-glass)" }),
        Err(e) => return json!({ "state": "unknown", "text": format!("unknown — the account store is not readable here ({e})") }),
    };
    let said = match v.state.as_str() {
        "sealed" => "sealed".to_string(),
        "open" => format!(
            "the seal is broken (since {}) — check break-glass, then seal it again",
            chrono::DateTime::from_timestamp(v.opened_at as i64, 0).map_or_else(|| v.opened_at.to_string(), |t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string())
        ),
        "disabled" => "disabled — it would not open when it is needed".to_string(),
        _ => "gone or administers no more — define one (aoex usrm define break-glass)".to_string(),
    };
    json!({ "state": v.state, "account": v.account, "opened_at": v.opened_at, "text": format!("{}: {said}", v.account) })
}

/// A node's ports, said in one cell.
pub fn ports_cell(p: &Ports) -> Value {
    if p.state != "read" {
        return json!({ "state": "unknown", "text": format!("unknown — {}", p.reason) });
    }
    let outside = p.listening.iter().filter(|l| !loopback(&l.addr)).count();
    // openings nobody was told stop nothing: every outside listener counts as reachable
    let fw_up = p.openings_told();
    let said = fndn_noderead::ports::said_with(p, fw_up);
    let (exposed, behind, stale) = (said.exposed, said.behind, said.stale);
    let state = if !fw_up && !exposed.is_empty() {
        "exposed"
    } else if !stale.is_empty() {
        "stale"
    } else {
        "ok"
    };
    let mut text = format!(
        "{} listening ({} outside loopback)",
        p.listening.len(),
        outside
    );
    if fw_up {
        text.push_str(&format!(
            "; zone {}: {} open and listening",
            p.zones.join(","),
            exposed.len()
        ));
        if !behind.is_empty() {
            text.push_str(&format!(", {} behind the firewall", behind.len()));
        }
        if !stale.is_empty() {
            text.push_str(&format!(
                "; opened but nothing listens: {}",
                stale.join(" ")
            ));
        }
    } else {
        text.push_str(&format!(
            "; firewall {} — {} reachable: {}",
            p.firewall,
            exposed.len(),
            exposed.join(" ")
        ));
    }
    if !p.reason.is_empty() {
        text.push_str(&format!(" ({})", p.reason));
    }
    json!({ "state": state, "firewall": p.firewall, "zones": p.zones, "open_and_listening": exposed, "behind_firewall": behind, "open_not_listening": stale, "text": text })
}

/// A node's sudo, said in one cell.
pub fn sudo_cell(s: &Sudo) -> Value {
    if s.state != "read" {
        return json!({ "state": "unknown", "text": format!("unknown — {}", s.reason) });
    }
    let who: BTreeSet<String> = s.rules.iter().map(|r| r.who.clone()).collect();
    let state = if s.nopasswd_all.is_empty() {
        "ok"
    } else {
        "flagged"
    };
    let mut text = format!(
        "{} with rules: {}",
        who.len(),
        who.iter().cloned().collect::<Vec<_>>().join(", ")
    );
    if !s.nopasswd_all.is_empty() {
        text.push_str(&format!("; NOPASSWD ALL: {}", s.nopasswd_all.join(", ")));
    }
    if !s.visudo.is_empty() && s.visudo != "ok" {
        text.push_str(&format!(" (visudo -c: {})", s.visudo));
    }
    if !s.reason.is_empty() {
        text.push_str(&format!(" ({})", s.reason));
    }
    json!({ "state": state, "accounts": who, "nopasswd_all": s.nopasswd_all, "via": s.via, "visudo": s.visudo, "text": text })
}

/// A container's published ports against its node's firewall.
pub fn container_ports_cell(published: &[String], node: Option<&NodeSecurity>) -> Value {
    if published.is_empty() {
        return json!({ "state": "ok", "text": "none published" });
    }
    let Some(ns) = node.filter(|n| n.ports.state == "read") else {
        return json!({ "state": "unknown", "published": published, "text": format!("{} published; the node's firewall not read", published.len()) });
    };
    let fw_up = ns.ports.openings_told();
    let mut reachable = Vec::new();
    for p in published {
        // 0.0.0.0:8080->80/tcp
        let host = p.split("->").next().unwrap_or("");
        let proto = p.rsplit('/').next().unwrap_or("tcp");
        let (addr, port) = host.rsplit_once(':').unwrap_or(("0.0.0.0", host));
        let port: u16 = port.parse().unwrap_or(0);
        if !loopback(addr) && (!fw_up || opened(&ns.ports.open, port, proto)) {
            reachable.push(format!("{port}/{proto}"));
        }
    }
    json!({ "state": if reachable.is_empty() { "ok" } else { "reachable" }, "published": published, "reachable": reachable, "text": if reachable.is_empty() { format!("{} published, none reachable from outside", published.len()) } else { format!("{} published, reachable from outside: {}", published.len(), reachable.join(" ")) } })
}

/// THE SECURITY ROWS: one per node, VM and container of the inventory.
pub fn rows(
    inv: &Inventory,
    roots: &Roots,
    warn_days: i64,
    installed: &dyn Fn(&str) -> bool,
) -> Vec<Value> {
    let now = chrono::Utc::now();
    let certs = certs(roots, installed);
    let secrets = secrets(roots, installed);
    let eyes = four_eyes(roots, installed);
    let glass = break_glass(roots, installed);
    let not_node = json!({ "state": "n/a", "text": "-" });
    let mut out = Vec::new();
    let mut nodes: BTreeSet<String> = inv.nodes.iter().map(|n| n.node.clone()).collect();
    nodes.extend(inv.security.keys().cloned());
    for n in &nodes {
        let ns = inv.security.get(n);
        let (sudo, ports, at) = match ns {
            Some(s) => (sudo_cell(&s.sudo), ports_cell(&s.ports), s.at.clone()),
            None => {
                let c = json!({ "state": "unknown", "text": format!("not collected — aoex estm collect on {n}") });
                (c.clone(), c, String::new())
            }
        };
        out.push(json!({ "kind": "node", "target": n, "name": n, "node": n, "certificates": cert_cell(&certs, n, warn_days, now), "secrets": secrets, "sudo": sudo, "ports": ports, "four_eyes": eyes, "break_glass": glass, "seen": at }));
    }
    for v in &inv.vms {
        let guest = json!({ "state": "unknown", "text": "inside the guest — not read" });
        out.push(json!({ "kind": "vm", "target": v.uri, "name": v.name, "node": v.node, "certificates": cert_cell(&certs, &v.name, warn_days, now), "secrets": not_node, "sudo": guest, "ports": guest, "four_eyes": eyes, "break_glass": not_node, "seen": v.seen }));
    }
    for c in &inv.containers {
        out.push(json!({ "kind": "container", "target": c.uri, "name": c.name, "node": c.node, "certificates": cert_cell(&certs, &c.name, warn_days, now), "secrets": not_node, "sudo": not_node, "ports": container_ports_cell(&c.ports, inv.security.get(&c.node)), "four_eyes": eyes, "break_glass": not_node, "seen": c.seen }));
    }
    out
}

/// WHAT A NODE OR A VM LACKS OF PATCHES, from iclm's compliance report, or
/// why there is none. The host is the one of its name: equal without case,
/// or one of the two names is the other's short form.
pub fn patches_cell(report: &Result<Value, String>, name: &str) -> Value {
    let unknown = |why: &str| json!({ "state": "unknown", "text": format!("unknown — {why}") });
    let r = match report {
        Ok(r) => r,
        Err(why) => return unknown(why),
    };
    let is_it = |host: &str| {
        let (a, b) = (host.to_ascii_lowercase(), name.to_ascii_lowercase());
        let short = |x: &str, y: &str| !x.contains('.') && y.split_once('.').is_some_and(|(s, _)| s == x);
        a == b || short(&a, &b) || short(&b, &a)
    };
    let Some(h) = r["hosts"].as_array().into_iter().flatten().find(|h| h["host"].as_str().is_some_and(is_it)) else {
        let skipped = r["skipped"].as_object().and_then(|s| s.iter().find(|(h, _)| is_it(h))).and_then(|(_, why)| why.as_str());
        return unknown(skipped.unwrap_or("iclm has no inventory of it (aoex iclm host inventory)"));
    };
    let count = |k: &str| h["missing"][k].as_u64().unwrap_or(0);
    let by: Vec<(&str, u64)> = ["critical", "important", "moderate", "low"].iter().map(|k| (*k, count(k))).collect();
    let errata = h["errata"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let cves: BTreeSet<&str> = errata.iter().flat_map(|e| e["cves"].as_array().into_iter().flatten()).filter_map(Value::as_str).collect();
    let missing: u64 = by.iter().map(|(_, n)| n).sum();
    let text = match missing {
        0 => "none missing".to_string(),
        n => {
            let each: Vec<String> = by.iter().filter(|(_, n)| *n > 0).map(|(k, n)| format!("{n} {k}")).collect();
            format!("{n} missing ({}), {} CVE(s)", each.join(", "), cves.len())
        }
    };
    let state = match (missing, count("critical")) {
        (0, _) => "ok",
        (_, 0) => "missing",
        _ => "critical",
    };
    let ids: Vec<&str> = errata.iter().filter_map(|e| e["id"].as_str()).collect();
    json!({ "state": state, "text": text, "missing": missing, "critical": count("critical"), "important": count("important"), "errata": ids, "cves": cves, "host": h["host"], "os": h["os"], "packages_read": h["collected_at"] })
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: list security
    #[test]
    fn a_vm_s_patches_are_those_of_the_host_of_its_name() {
        let r = Ok(json!({
            "hosts": [
                {"host": "web-01.example.org", "os": "rhel", "collected_at": "t", "missing": {"critical": 1, "important": 2, "moderate": 0, "low": 0},
                 "errata": [{"id": "E1", "cves": ["CVE-1", "CVE-2"]}, {"id": "E2", "cves": ["CVE-2"]}, {"id": "E3"}]},
                {"host": "db", "missing": {"critical": 0, "important": 0, "moderate": 0, "low": 0}, "errata": []}
            ],
            "skipped": {"new": "bound to no content view"}
        }));
        let c = patches_cell(&r, "WEB-01");
        assert_eq!((c["state"].as_str(), c["text"].as_str()), (Some("critical"), Some("3 missing (1 critical, 2 important), 2 CVE(s)")), "{c}");
        assert_eq!((c["errata"].clone(), c["cves"].clone()), (json!(["E1", "E2", "E3"]), json!(["CVE-1", "CVE-2"])));
        assert_eq!(patches_cell(&r, "db")["state"], "ok");
        // not judged is never "none missing"
        for (n, why) in [("new", "bound to no"), ("web", "no inventory"), ("web-01.other.org", "no inventory")] {
            let c = patches_cell(&r, n);
            assert!(c["state"] == "unknown" && c["text"].as_str().unwrap().contains(why), "{n}: {c}");
        }
        assert_eq!(patches_cell(&Err("needs iclm".into()), "db")["text"], "unknown — needs iclm");
    }

    /// The rules this crate had before the fleet's one secret-name rule and
    /// reference grammar.
    mod legacy {
        pub const SECRET_WORDS: &[&str] = &[
            "password",
            "passwd",
            "pwd",
            "secret",
            "token",
            "api_key",
            "apikey",
            "secret_key",
            "private_key",
            "passphrase",
            "client_secret",
            "hmac_secret",
        ];

        /// Is this value a reference, a placeholder or nothing (no secret value)?
        pub fn not_a_value(v: &str) -> bool {
            let v = v.trim().trim_matches('"').trim_matches('\'');
            v.is_empty()
                || [
                    "safe://",
                    "env:",
                    "file:",
                    "vault:",
                    "keyfile:",
                    "vault-kv:",
                    "vault-transit:",
                    "$",
                    "/",
                    "~",
                    "<",
                    "{{",
                ]
                .iter()
                .any(|p| v.starts_with(p))
                || matches!(
                    v.to_ascii_lowercase().as_str(),
                    "true"
                        | "false"
                        | "none"
                        | "null"
                        | "changeme"
                        | "required"
                        | "example"
                        | "redacted"
                        | "xxx"
                )
                || (v.len() <= 6 && v.chars().all(|c| c.is_ascii_digit()))
        }

        pub fn secret_named(k: &str) -> bool {
            SECRET_WORDS.iter().any(|w| k == *w || k.ends_with(&format!("_{w}")) || k.ends_with(&format!("-{w}")) || k.ends_with(&format!(".{w}")))
                && !k.ends_with("_file")
                && !k.ends_with("_ref")
                && !k.ends_with("_env")
        }
    }

    /// The old rules and the fleet's differ only by the expected
    /// divergences (fndn-prim fixtures/expected-divergences.tsv). The key
    /// arrives lower-cased, as `secrets` reads it.
    #[test]
    fn the_secret_name_rule_differs_only_by_its_expected_divergences() {
        use fndn_prim::fixtures;
        let mut expected = vec![];
        for n in ["mysapsso2", "sap_mysapsso2", "x509cert", "sap_x509cert"] {
            expected.push((n, "x509cert, mysapsso2 are no secret"));
        }
        for n in ["pgpassword", "dbpasswd", "ssh_keypassphrase", "clientsecret", "authtoken", "accesstoken", "access_key", "aws_secret_access_key", "_password_", "api-key", "secret-key"] {
            expected.push((n, "PGPASSWORD, pgpassword, dbpasswd"));
        }
        expected.push(("db_password_prod", "DB_PASSWORD_PROD is no secret"));
        let mut names: Vec<String> = fixtures::secret_names().iter().map(|n| n.to_ascii_lowercase()).collect();
        names.sort();
        names.dedup();
        fixtures::assert_divergences("secret-names", "op/estm security.rs", &names, legacy::secret_named, secret_named, &expected);
        let values: Vec<String> = ["", "safe://bao/kv/x#pw", "env:A", "file:/x", "file:rel", "vault:c/p#f", "credential:db", "keyfile:x", "$X", "/p", "<x>", "{{ x }}", "changeme", "1234", "hunter2", "s3cr3t-value", "env", "ldap:x"].iter().map(|s| s.to_string()).collect();
        fixtures::assert_divergences("secret-ref", "op/estm security.rs not_a_value", &values, legacy::not_a_value, not_a_value, &[("credential:db", "credential: is a value")]);
    }
    use crate::collect::fake::Fake;

    // tests: list security
    #[test]
    fn sudoers_with_includes_flag_nopasswd_all() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("sudoers.d")).unwrap();
        std::fs::write(d.path().join("sudoers"), "Defaults env_reset\nroot ALL=(ALL) ALL\n%wheel ALL=(ALL) ALL\nCmnd_Alias EVERY = ALL\n#includedir sudoers.d\n").unwrap();
        std::fs::write(
            d.path().join("sudoers.d/aoadm"),
            "aoadm ALL=(ALL) NOPASSWD: ALL\n",
        )
        .unwrap();
        std::fs::write(d.path().join("sudoers.d/ao-vcft-podman-ro"), "aoadm ALL=(root) NOPASSWD: /usr/bin/podman ps --all --format json, \\\n  /usr/bin/podman container inspect *\n").unwrap();
        std::fs::write(
            d.path().join("sudoers.d/ops"),
            "ops ALL = (root) NOPASSWD:SETENV: EVERY\n",
        )
        .unwrap();
        std::fs::write(
            d.path().join("sudoers.d/skip.rpmsave"),
            "evil ALL=(ALL) NOPASSWD: ALL\n",
        )
        .unwrap();
        let s = read_sudoers(&d.path().join("sudoers"));
        assert_eq!(s.state, "read");
        assert_eq!(
            s.nopasswd_all,
            vec!["aoadm".to_string(), "ops".to_string()],
            "{s:?}"
        );
        let ro = s
            .rules
            .iter()
            .find(|r| r.file.ends_with("ao-vcft-podman-ro"))
            .unwrap();
        assert_eq!(ro.commands.len(), 2);
        assert!(ro.nopasswd);
        assert!(
            !s.rules.iter().any(|r| r.who == "evil"),
            "a file with a dot is not included"
        );
        let cell = sudo_cell(&s);
        assert_eq!(cell["state"], "flagged");
        assert!(cell["text"]
            .as_str()
            .unwrap()
            .contains("NOPASSWD ALL: aoadm, ops"));
    }

    // tests: collect node
    #[test]
    fn unreadable_sudoers_are_unknown_with_the_reason() {
        let s = read_sudoers(Path::new("/nonexistent/sudoers"));
        assert_eq!(s.state, "unknown");
        assert!(sudo_cell(&s)["text"]
            .as_str()
            .unwrap()
            .starts_with("unknown — /nonexistent/sudoers"));
    }

    // tests: collect node
    #[test]
    fn unreadable_sudoers_are_read_through_the_nodes_helper() {
        let d = tempfile::tempdir().unwrap();
        let helper = d.path().join("ao-invt-sudoers-read");
        std::fs::write(&helper, "#!/bin/sh\n").unwrap();
        let h = helper.display().to_string();
        let out = format!(
            "{HELPER_HEADER}\nvisudo: ok\n=== file /etc/sudoers\n| Defaults env_reset\n| root ALL=(ALL) ALL\n| #includedir /etc/sudoers.d\n=== file /etc/sudoers.d/aoadm\n| aoadm ALL=(ALL) NOPASSWD: ALL\n=== file /etc/sudoers.d/ao-invt-sudoers-ro\n| aoadm ALL=(root) NOPASSWD: {h} \"\"\n=== file /etc/sudoers.d/x.rpmsave\n| ops ALL=(ALL) NOPASSWD: ALL\n"
        );
        let r = Fake::default().on(&format!("sudo -n {h}"), &out);
        // the sudoers are not readable by the test's account: the helper
        // answers, its first file is its main file
        let main = d.path().join("no/sudoers");
        let s = read_node_sudoers(&r, &main, &h, &d.path().join("readings"));
        assert_eq!(s.state, "read", "{s:?}");
        assert_eq!(s.via, format!("sudo -n {h}"));
        assert_eq!(s.visudo, "ok");
        assert_eq!(
            s.nopasswd_all,
            vec!["aoadm"],
            "x.rpmsave is not read, as sudo does not: {s:?}"
        );
        assert_eq!(s.rules.len(), 3, "{:?}", s.rules);
        let c = sudo_cell(&s);
        assert_eq!(c["state"], "flagged");
        assert!(
            c["text"].as_str().unwrap().contains("NOPASSWD ALL: aoadm"),
            "{c}"
        );
        // visudo's complaint is said in the cell
        let bad = out
            .replace(
                "visudo: ok",
                "visudo: failed /etc/sudoers.d/ops: syntax error near line 2",
            )
            .replace("/etc/sudoers", &main.display().to_string());
        let s = read_node_sudoers(
            &Fake::default().on(&format!("sudo -n {h}"), &bad),
            &main,
            &h,
            &d.path().join("readings"),
        );
        assert!(
            sudo_cell(&s)["text"]
                .as_str()
                .unwrap()
                .contains("(visudo -c: failed"),
            "{s:?}"
        );
    }

    // tests: collect node
    #[test]
    fn the_published_reading_is_taken_without_sudo_and_an_old_one_is_said() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("no/sudoers");
        let readings = d.path().join("ao-read");
        std::fs::create_dir_all(&readings).unwrap();
        let h = "/usr/local/libexec/ao-invt-sudoers-read";
        let file = readings.join("ao-invt-sudoers-read.out");
        std::fs::write(
            &file,
            format!("{HELPER_HEADER}\nvisudo: ok\n=== file /etc/sudoers\n| root ALL=(ALL) ALL\n| aoadm ALL=(ALL) NOPASSWD: ALL\n"),
        )
        .unwrap();
        // the runner answers nothing: sudo is never asked (the engine's
        // units have NoNewPrivileges — it could not work)
        let s = read_node_sudoers(&Fake::default(), &main, h, &readings);
        assert_eq!(s.state, "read", "{s:?}");
        assert_eq!(s.via, file.display().to_string());
        assert_eq!(s.nopasswd_all, vec!["aoadm"]);
        // older than the limit: not taken; the reason names its age and the timer
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * PUBLISHED_MAX_AGE_S);
        std::fs::File::options().write(true).open(&file).unwrap().set_modified(then).unwrap();
        let s = read_node_sudoers(&Fake::default(), &main, h, &readings);
        assert_eq!(s.state, "unknown");
        assert!(
            s.reason.contains("s old (limit 1200 s)") && s.reason.contains("ao-invt-sudoers-read.timer") && s.reason.contains(HELPER_HINT),
            "{s:?}"
        );
        // an answer of another shape is refused, not misread
        std::fs::write(&file, "root ALL=(ALL) ALL\n").unwrap();
        let s = read_node_sudoers(&Fake::default(), &main, h, &readings);
        assert!(s.state == "unknown" && s.reason.contains("does not start with"), "{s:?}");
    }

    // tests: collect node
    #[test]
    fn no_helper_or_a_refusal_is_unknown_with_the_hint() {
        let d = tempfile::tempdir().unwrap();
        let main = d.path().join("no/sudoers");
        // no helper installed
        let s = read_node_sudoers(&Fake::default(), &main, "/nonexistent/ao-invt-sudoers-read", &d.path().join("readings"));
        assert_eq!(s.state, "unknown");
        let t = sudo_cell(&s)["text"].as_str().unwrap().to_string();
        assert!(
            t.contains("no read helper /nonexistent/ao-invt-sudoers-read")
                && t.contains("invt-sudoers-ro.sh --apply"),
            "{t}"
        );
        // the helper there, sudo refusing (no drop-in)
        let helper = d.path().join("helper");
        std::fs::write(&helper, "").unwrap();
        let h = helper.display().to_string();
        let r = Fake::default().fails(
            &format!("sudo -n {h}"),
            &format!("sudo -n {h}: sudo: a password is required"),
        );
        let s = read_node_sudoers(&r, &main, &h, &d.path().join("readings"));
        assert_eq!(s.state, "unknown");
        assert!(
            s.reason.contains("a password is required") && s.reason.contains(HELPER_HINT),
            "{s:?}"
        );
        // no helper configured: the hint alone
        let s = read_node_sudoers(&Fake::default(), &main, "", &d.path().join("readings"));
        assert!(s.reason.ends_with(HELPER_HINT), "{s:?}");
        // an answer of another shape is refused, not misread
        let r = Fake::default().on(&format!("sudo -n {h}"), "root ALL=(ALL) ALL\n");
        let s = read_node_sudoers(&r, &main, &h, &d.path().join("readings"));
        assert!(
            s.state == "unknown" && s.reason.contains("does not start with"),
            "{s:?}"
        );
        // readable files need no helper (and the runner is not asked)
        std::fs::write(d.path().join("sudoers"), "root ALL=(ALL) ALL\n").unwrap();
        let s = read_node_sudoers(&Fake::default(), &d.path().join("sudoers"), &h, &d.path().join("readings"));
        assert_eq!((s.state.as_str(), s.via.as_str()), ("read", ""));
    }

    const SS: &str = "tcp   LISTEN 0 4096 0.0.0.0:22 0.0.0.0:*\ntcp LISTEN 0 128 127.0.0.1:5432 0.0.0.0:*\ntcp LISTEN 0 128 [::]:7899 [::]:*\nudp UNCONN 0 0 0.0.0.0:323 0.0.0.0:*\ntcp LISTEN 0 128 192.168.201.11:9000 0.0.0.0:*\n";

    // tests: list security
    #[test]
    fn ports_against_the_zone() {
        let r = Fake::default()
            .on("ss -Htlnu", SS)
            .on("firewall-cmd --state", "running")
            .on(
                "firewall-cmd --get-active-zones",
                "public\n  interfaces: eno1\n",
            )
            .on(
                "firewall-cmd --zone=public --list-ports",
                "7899/tcp 8443/tcp\n",
            )
            .on("firewall-cmd --zone=public --list-services", "ssh\n")
            .on(
                "firewall-cmd --info-service=ssh",
                "ssh\n  ports: 22/tcp\n  protocols: \n",
            );
        let p = ports(&r);
        assert_eq!(p.listening.len(), 5);
        assert_eq!(p.open, vec!["22/tcp", "7899/tcp", "8443/tcp"]);
        let c = ports_cell(&p);
        assert_eq!(c["open_and_listening"], json!(["22/tcp", "7899/tcp"]));
        assert_eq!(c["behind_firewall"], json!(["323/udp", "9000/tcp"]));
        assert_eq!(c["open_not_listening"], json!(["8443/tcp"]));
        assert_eq!(c["state"], "stale");
    }

    // tests: list security
    #[test]
    fn no_firewall_means_every_outside_listener_is_reachable() {
        let r = Fake::default()
            .on("ss -Htlnu", SS)
            .fails("firewall-cmd --state", "firewall-cmd --state: not running");
        let c = ports_cell(&ports(&r));
        assert_eq!(c["state"], "exposed");
        assert_eq!(c["open_and_listening"].as_array().unwrap().len(), 4);
    }

    // tests: list security
    #[test]
    fn a_firewall_that_does_not_tell_its_openings_stops_nothing() {
        const REFUSED: &str = "firewall-cmd --state: Make sure polkit agent is running or run the application as superuser.";
        // it runs, its zones are told to everybody, what they open to root only
        let runs = Fake::default()
            .on("ss -Htlnu", SS)
            .fails("firewall-cmd --state", REFUSED)
            .on("firewall-cmd --get-active-zones", "public\n  interfaces: eno1\n");
        let refused = Fake::default().on("ss -Htlnu", SS).fails("firewall-cmd --state", REFUSED);
        for (r, why) in [(runs, "what its zones open is not told"), (refused, "polkit agent")] {
            let p = ports(&r);
            let c = ports_cell(&p);
            assert_eq!(c["state"], "exposed", "{c}");
            assert_eq!(c["open_and_listening"].as_array().unwrap().len(), 4, "{c}");
            assert!(c["text"].as_str().unwrap().contains(why), "{c}");
            let ns = NodeSecurity { ports: p, ..NodeSecurity::default() };
            assert_eq!(container_ports_cell(&["0.0.0.0:8080->80/tcp".into()], Some(&ns))["state"], "reachable");
        }
    }

    fn installed(list: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |f: &str| list.contains(&f)
    }

    // tests: list security
    #[test]
    fn certificates_secrets_four_eyes_and_break_glass_from_the_families_files() {
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "ao01");
        // nothing installed: every cell names the family it needs
        let none = installed(&[]);
        assert_eq!(
            cert_cell(&certs(&roots, &none), "ao01", 30, chrono::Utc::now())["text"],
            "unknown — needs cert"
        );
        assert_eq!(secrets(&roots, &none)["text"], "unknown — needs safe");
        assert_eq!(four_eyes(&roots, &none)["text"], "unknown — needs usrm");
        assert_eq!(break_glass(&roots, &none)["text"], "unknown — needs usrm");
        let all = installed(&["cert", "safe", "usrm"]);
        std::fs::create_dir_all(roots.data.join("cert/inventory")).unwrap();
        let soon = (chrono::Utc::now() + chrono::Duration::days(10))
            .format("%Y-%m-%dT%H:%M:%SZ")
            .to_string();
        std::fs::write(roots.data.join("cert/inventory/gui.json"), format!("{{\"spec\":\"gui-ao01\",\"not_after\":\"{soon}\",\"status\":\"deployed\",\"deployed_to\":[{{\"file\":{{\"cert_path\":\"/etc/x\",\"serves\":\"ao01.aomation.net:443\"}}}}]}}")).unwrap();
        let c = cert_cell(&certs(&roots, &all), "ao01", 30, chrono::Utc::now());
        assert_eq!(c["state"], "expiring", "{c}");
        assert_eq!(
            cert_cell(&certs(&roots, &all), "ao02", 30, chrono::Utc::now())["text"],
            "none recorded"
        );
        std::fs::create_dir_all(roots.config("prvd")).unwrap();
        std::fs::write(roots.config("prvd/conn.env"), "SNOW_PASSWORD=Xy7-long-enough-1\nSNOW_PASSWORD_FILE=/x\nAPI_TOKEN=safe://openbao/prvd/snow#token\n").unwrap();
        let s = secrets(&roots, &all);
        assert_eq!(s["count"], 1, "{s}");
        assert!(!s.to_string().contains("Xy7"), "a value is never read out");
        std::fs::write(
            roots.config("requirements.yaml"),
            "production: true\nrules:\n- {name: r, need: {four_eyes: true}}\n",
        )
        .unwrap();
        assert!(four_eyes(&roots, &all)["text"]
            .as_str()
            .unwrap()
            .contains("1 rule(s)"));
        // estm never reads $AO_HOME/config/users.toml (the old, wrong file)
        std::fs::write(
            roots.config("users.toml"),
            "[break_glass]\naccount = \"aoroot\"\nsealed = true\nbroken_at = 0\n",
        )
        .unwrap();
        if std::env::var_os("AO_USERS_FILE").is_none() {
            assert_eq!(break_glass(&roots, &all)["state"], "none", "the store is user's, under AO_DATA");
        }
    }

    /// user's account store, written as user writes it (its own types).
    fn write_store(roots: &Roots, bg: Option<usrl_lib::break_glass::BreakGlassRec>, disabled: bool) {
        let st = usrl_lib::UserStore {
            users: vec![usrl_lib::UserRec {
                name: "aoroot".into(),
                password: "$pbkdf2-sha256$x".into(),
                totp: "JBSWY3DPEHPK3PXP".into(),
                roles: vec!["admin".into()],
                disabled,
                ..Default::default()
            }],
            break_glass: bg,
            ..Default::default()
        };
        let f = roots.data.join("ao/users.toml");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, toml::to_string_pretty(&st).unwrap()).unwrap();
    }

    // tests: list security
    #[test]
    fn the_break_glass_column_is_users_view_of_its_own_store() {
        if std::env::var_os("AO_USERS_FILE").is_some() || std::env::var_os("AO_ROLES_FILE").is_some() {
            return; // the runner points at another store: this test is about the roots
        }
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "ao01");
        let all = installed(&["usrm"]);
        // no store: none defined
        assert_eq!(break_glass(&roots, &all)["state"], "none");
        let rec = |sealed: bool, opened_at: u64| usrl_lib::break_glass::BreakGlassRec {
            account: "aoroot".into(),
            sealed,
            sealed_at: 1_764_000_000,
            sealed_by: "root".into(),
            opened_at,
            uses: u32::from(opened_at > 0),
            last_use: opened_at,
            last_via: if opened_at > 0 { "cli".into() } else { String::new() },
        };
        write_store(&roots, None, false);
        assert_eq!(break_glass(&roots, &all)["state"], "none");
        // sealed
        write_store(&roots, Some(rec(true, 0)), false);
        let c = break_glass(&roots, &all);
        assert_eq!((c["state"].as_str(), c["text"].as_str()), (Some("sealed"), Some("aoroot: sealed")), "{c}");
        // opened: user writes sealed = false and opened_at (never `broken_at`)
        write_store(&roots, Some(rec(false, 1_764_300_000)), false);
        let c = break_glass(&roots, &all);
        assert_eq!(c["state"], "open", "{c}");
        assert_eq!(c["opened_at"], 1_764_300_000u64);
        assert!(c["text"].as_str().unwrap().contains("the seal is broken (since 2025-11-28T03:20:00Z)"), "{c}");
        // disabled, and an account that administers no more
        write_store(&roots, Some(rec(true, 0)), true);
        assert_eq!(break_glass(&roots, &all)["state"], "disabled");
        std::fs::create_dir_all(roots.config("")).unwrap();
        std::fs::write(roots.config("roles.yaml"), "roles:\n  - name: admin\n    permissions: [read]\n").unwrap();
        write_store(&roots, Some(rec(true, 0)), false);
        assert_eq!(break_glass(&roots, &all)["state"], "missing");
        std::fs::remove_file(roots.config("roles.yaml")).unwrap();
        // unknown: the store is there and cannot be read or parsed here
        std::fs::write(roots.data.join("ao/users.toml"), "[break_glass\n").unwrap();
        let c = break_glass(&roots, &all);
        assert_eq!(c["state"], "unknown", "{c}");
        assert!(c["text"].as_str().unwrap().starts_with("unknown — the account store is not readable here"), "{c}");
        std::fs::remove_file(roots.data.join("ao/users.toml")).unwrap();
        std::fs::create_dir_all(roots.data.join("ao/users.toml")).unwrap();
        assert_eq!(break_glass(&roots, &all)["state"], "unknown");
    }

    // tests: list security
    #[test]
    fn the_four_eyes_column_reads_requirements_as_the_router_does() {
        if std::env::var_os("AO_ROLES_FILE").is_some() {
            return;
        }
        let d = tempfile::tempdir().unwrap();
        let roots = Roots::new(d.path().join("home"), d.path().join("data"), "ao01");
        let all = installed(&["usrm"]);
        assert_eq!(four_eyes(&roots, &all)["text"], "on — the built-in rule: a platform administrator's destructive command");
        std::fs::create_dir_all(roots.config("")).unwrap();
        std::fs::write(roots.config("requirements.yaml"), "production: false\n").unwrap();
        assert_eq!(four_eyes(&roots, &all)["state"], "off");
        // a nested `production: false` is a rule's, not the estate's
        std::fs::write(roots.config("requirements.yaml"), "rules:\n- name: r\n  what: {production: false}\n  need: {four_eyes: true}\n").unwrap();
        let c = four_eyes(&roots, &all);
        assert_eq!((c["state"].as_str(), c["production"].as_bool(), c["rules"].as_u64()), (Some("on"), Some(true), Some(1)), "{c}");
        // a file the router refuses: unknown with the reason (it was "off" before)
        std::fs::write(roots.config("requirements.yaml"), "production: false\nunknown_key: 1\n").unwrap();
        let c = four_eyes(&roots, &all);
        assert_eq!(c["state"], "unknown", "{c}");
        assert!(c["text"].as_str().unwrap().contains("unknown_key"), "{c}");
    }

    // tests: list security
    #[test]
    fn a_containers_published_ports_against_its_nodes_zone() {
        let ns = NodeSecurity {
            at: "t".into(),
            sudo: Sudo::default(),
            ports: Ports {
                state: "read".into(),
                firewall: "running".into(),
                zones: vec!["public".into()],
                open: vec!["8443/tcp".into()],
                ..Ports::default()
            },
        };
        let c = container_ports_cell(
            &[
                "0.0.0.0:8443->443/tcp".into(),
                "127.0.0.1:5433->5432/tcp".into(),
                "0.0.0.0:9000->9000/tcp".into(),
            ],
            Some(&ns),
        );
        assert_eq!(c["reachable"], json!(["8443/tcp"]));
        assert_eq!(container_ports_cell(&[], None)["text"], "none published");
    }
}
