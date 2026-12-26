//! THE QUERIES — a filter with fields and operators on every listing
//! (`--where`), saved by name (`set query`, `--query NAME`), and the rows
//! as CSV (`--output csv`).
//!
//! The grammar: clauses joined by `and`, alternatives by `or` (an `and`
//! binds closer); a clause is `<field> <op> <value>`:
//!
//! | op | holds when |
//! |---|---|
//! | `=` | the field is the value (one of `a\|b\|c`); case aside |
//! | `!=` | it is none of them |
//! | `~` | it contains the value |
//! | `!~` | it does not contain it |
//! | `>` `<` `>=` `<=` | as numbers (both read as numbers), else as text |
//!
//! A field is a key of the row (`class`, `node`, `state`, `cpus`,
//! `memory_mib`, `image`, `owner`, …), `labels.<name>` a label, a dotted
//! path a nested value (`backup.state`). A list field holds when one of its
//! items does (`ports~443`, `addresses=10.0.0.5`). A field the row does not
//! have is empty. A value with spaces is quoted: `name='web 01'`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::store::Store;

#[derive(Debug, Clone, PartialEq)]
pub struct Clause {
    pub field: String,
    pub op: String,
    pub value: String,
}

/// A query: alternatives (or) of clauses that must all hold (and).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Query {
    pub any: Vec<Vec<Clause>>,
}

const OPS: &[&str] = &["!=", "!~", ">=", "<=", "=", "~", ">", "<"];

/// The words of an expression: quoted values kept whole.
fn words(expr: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    for c in expr.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => cur.push(c),
            None if c == '\'' || c == '"' => quote = Some(c),
            None if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => cur.push(c),
        }
    }
    if quote.is_some() {
        return Err("a quote is not closed".into());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

fn clause(w: &str) -> Result<Clause, String> {
    // the first operator in the word, the longer one first where both start there
    let mut best: Option<(usize, &str)> = None;
    for op in OPS {
        if let Some(i) = w.find(op) {
            if best.is_none_or(|(j, o)| i < j || (i == j && op.len() > o.len())) {
                best = Some((i, op));
            }
        }
    }
    let (i, op) = best.ok_or_else(|| format!("{w:?}: <field><op><value> expected (op one of {})", OPS.join(" ")))?;
    let field = w[..i].trim().to_string();
    if field.is_empty() || !field.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')) {
        return Err(format!("{w:?}: {field:?} is not a field"));
    }
    Ok(Clause { field, op: op.to_string(), value: w[i + op.len()..].to_string() })
}

/// Read an expression; empty = every row.
pub fn parse(expr: &str) -> Result<Query, String> {
    let ws = words(expr)?;
    let mut q = Query::default();
    let mut all: Vec<Clause> = Vec::new();
    let mut want_clause = true;
    // a clause may be written with spaces around its operator: `class = service`
    let mut i = 0;
    while i < ws.len() {
        let w = &ws[i];
        let lw = w.to_ascii_lowercase();
        if !want_clause && (lw == "and" || lw == "or") {
            if lw == "or" {
                q.any.push(std::mem::take(&mut all));
            }
            want_clause = true;
            i += 1;
            continue;
        }
        if !want_clause {
            return Err(format!("{w:?}: and or or expected between clauses"));
        }
        let joined = if OPS.contains(&ws.get(i + 1).map(String::as_str).unwrap_or("")) && i + 2 < ws.len() {
            let j = format!("{}{}{}", w, ws[i + 1], ws[i + 2]);
            i += 3;
            j
        } else if OPS.iter().any(|o| w.ends_with(o)) && i + 1 < ws.len() && !OPS.iter().any(|o| ws[i + 1].contains(o)) {
            let j = format!("{w}{}", ws[i + 1]);
            i += 2;
            j
        } else {
            i += 1;
            w.clone()
        };
        all.push(clause(&joined)?);
        want_clause = false;
    }
    if want_clause && !all.is_empty() || (want_clause && !q.any.is_empty()) {
        return Err("the expression ends with and or or".into());
    }
    if !all.is_empty() {
        q.any.push(all);
    }
    Ok(q)
}

/// The values of a field in a row: a dotted path; a list gives its items.
fn values(row: &Value, field: &str) -> Vec<String> {
    let mut v = row;
    let mut parts = field.split('.').peekable();
    while let Some(p) = parts.next() {
        match v.get(p) {
            Some(x) => v = x,
            // a label's name may itself have dots (`app.kubernetes.io/name`)
            None if v.is_object() && parts.peek().is_some() => {
                let rest: Vec<&str> = std::iter::once(p).chain(parts.by_ref()).collect();
                match v.get(rest.join(".")) {
                    Some(x) => {
                        v = x;
                        break;
                    }
                    None => return vec![String::new()],
                }
            }
            None => return vec![String::new()],
        }
    }
    let one = |x: &Value| match x {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        o => o.to_string(),
    };
    match v {
        Value::Array(a) if a.is_empty() => vec![String::new()],
        Value::Array(a) => a.iter().map(one).collect(),
        Value::Object(o) => o.iter().map(|(k, x)| format!("{k}={}", one(x))).collect(),
        x => vec![one(x)],
    }
}

fn holds(c: &Clause, have: &str) -> bool {
    let (h, w) = (have.to_lowercase(), c.value.to_lowercase());
    let num = |s: &str| s.trim().parse::<f64>().ok();
    let cmp = || match (num(&h), num(&w)) {
        (Some(a), Some(b)) => a.partial_cmp(&b),
        _ => Some(h.cmp(&w)),
    };
    match c.op.as_str() {
        "=" => w.split('|').any(|x| x == h),
        "~" => h.contains(&w),
        ">" => cmp() == Some(std::cmp::Ordering::Greater),
        "<" => cmp() == Some(std::cmp::Ordering::Less),
        ">=" => matches!(cmp(), Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)),
        "<=" => matches!(cmp(), Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)),
        _ => false,
    }
}

impl Query {
    pub fn is_empty(&self) -> bool {
        self.any.is_empty()
    }

    /// Does the row hold the query?
    pub fn matches(&self, row: &Value) -> bool {
        self.is_empty()
            || self.any.iter().any(|all| {
                all.iter().all(|c| {
                    let vs = values(row, &c.field);
                    match c.op.as_str() {
                        // a negation holds when no item is the value
                        "!=" => !vs.iter().any(|v| holds(&Clause { op: "=".into(), ..c.clone() }, v)),
                        "!~" => !vs.iter().any(|v| holds(&Clause { op: "~".into(), ..c.clone() }, v)),
                        _ => vs.iter().any(|v| holds(c, v)),
                    }
                })
            })
    }
}

/// One saved query.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Saved {
    #[serde(rename = "where")]
    pub expr: String,
    /// the listing it was saved for (`list vms`); empty = any
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default)]
    pub by: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Saves {
    #[serde(default)]
    pub queries: BTreeMap<String, Saved>,
}

/// A query's name: letters, digits, `-`, `_`; at most 63.
pub fn name_ok(n: &str) -> bool {
    !n.is_empty() && n.len() <= 63 && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
}

impl Store {
    pub fn queries_file(&self) -> PathBuf {
        self.dir.join("queries.yaml")
    }

    pub fn queries(&self) -> Result<Saves, String> {
        let f = self.queries_file();
        match std::fs::read_to_string(&f) {
            Ok(t) => serde_yaml::from_str(&t).map_err(|e| format!("{}: {e}", f.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Saves::default()),
            Err(e) => Err(format!("{}: {e}", f.display())),
        }
    }

    /// Write the saved queries whole (the caller holds the store's lock).
    pub fn save_queries(&self, q: &Saves) -> Result<(), String> {
        let text = serde_yaml::to_string(q).map_err(|e| e.to_string())?;
        crate::store::write_atomic(&self.queries_file(), &text)
    }
}

/// The rows as CSV: the columns are the rows' keys in their first row's
/// order, then any other row's; a list is its items joined by a space,
/// an object its `name=value` pairs; `skip`: keys left out.
pub fn to_csv(rows: &[Value], skip: &[&str]) -> String {
    let mut cols: Vec<String> = Vec::new();
    for r in rows {
        for k in r.as_object().into_iter().flatten().map(|(k, _)| k) {
            if !skip.contains(&k.as_str()) && !cols.contains(k) {
                cols.push(k.clone());
            }
        }
    }
    let quote = |s: &str| {
        if s.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    let mut out = cols.iter().map(|c| quote(c)).collect::<Vec<_>>().join(",");
    out.push('\n');
    for r in rows {
        let line: Vec<String> = cols
            .iter()
            .map(|c| {
                let v = &r[c.as_str()];
                let s = match v {
                    Value::Object(o) if o.contains_key("text") => o["text"].as_str().map(str::to_string).unwrap_or_else(|| o["text"].to_string()),
                    Value::Object(_) => values(r, c).join(" "),
                    Value::Array(a) if a.iter().all(|x| !x.is_object()) => values(r, c).join(" "),
                    Value::Array(_) => v.to_string(),
                    _ => values(r, c).join(" "),
                };
                quote(&s)
            })
            .collect();
        out.push_str(&line.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row() -> Value {
        json!({ "name": "web01", "class": "service", "node": "ao01", "cpus": 4, "ports": ["443/tcp", "80/tcp"], "labels": { "tier": "web", "app.kubernetes.io/name": "shop" }, "backup": { "state": "missing" } })
    }

    // tests: list vms
    #[test]
    fn clauses_hold_by_field_operator_and_value() {
        let r = row();
        for (e, want) in [
            ("class=service and node!=ao02", true),
            ("class=service and node!=ao01", false),
            ("class=lab|service", true),
            ("cpus>=4 and cpus<8", true),
            ("cpus>4", false),
            ("ports~443", true),
            ("ports!~22", true),
            ("labels.tier=web", true),
            ("labels.app.kubernetes.io/name=shop", true),
            ("backup.state=missing", true),
            ("owner=", true),
            ("class = lab or node = ao01", true),
            ("name='web01'", true),
            ("", true),
        ] {
            assert_eq!(parse(e).unwrap().matches(&r), want, "{e}");
        }
        for bad in ["class", "class=service and", "and class=x", "class=x node=y", "'open", "=x"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    // tests: list vms
    #[test]
    fn rows_as_csv_quote_what_needs_it() {
        let rows = vec![json!({ "name": "a,b", "ports": ["1", "2"], "labels": { "k": "v" }, "actions": [{}], "secrets": { "text": "2 not in safe" } }), json!({ "name": "c", "extra": "\"x\"" })];
        let csv = to_csv(&rows, &["actions"]);
        // the columns in the rows' key order (serde_json's maps are sorted)
        assert_eq!(csv, "labels,name,ports,secrets,extra\nk=v,\"a,b\",1 2,2 not in safe,\n,c,,,\"\"\"x\"\"\"\n");
    }

    // tests: set query
    #[test]
    fn saved_queries_are_kept_whole_by_name() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::at(d.path());
        assert!(s.queries().unwrap().queries.is_empty());
        let mut q = Saves::default();
        q.queries.insert("svc".into(), Saved { expr: "class=service".into(), command: "list vms".into(), ..Saved::default() });
        s.save_queries(&q).unwrap();
        assert_eq!(s.queries().unwrap(), q);
        assert!(name_ok("svc-1") && !name_ok("a b") && !name_ok(""));
    }
}
