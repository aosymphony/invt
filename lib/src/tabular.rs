//! THE TABULAR IMPORTS — a CSV file of VMs and containers, and NetBox's
//! virtual machines (its REST answer or its CSV export), turned into an
//! inventory document in estm's own shape (`platforms`, `vms`,
//! `containers`) that `import findings` stores like any other import.
//! Read only: estm never writes back to NetBox or the file's origin.
//!
//! A CSV's columns are named by its header; `--columns field=Header,…`
//! maps estm's fields to other headers. The fields:
//!
//! | field | what |
//! |---|---|
//! | `kind` | `vm` or `container` (default `vm`) |
//! | `name` | the row's name (must) |
//! | `uri` | the row's URI; empty = `<platform>/<name>` |
//! | `platform` | its platform's URI or name; a name becomes `csv://<import>/<name>` (not connected) |
//! | `node`, `state`, `image`, `uuid` | as said |
//! | `cpus`, `memory_mib` | numbers |
//! | `addresses` | IP addresses, separated by spaces, commas or semicolons |
//! | `owner`, `class`, `service`, `lab` | labels of those names |
//!
//! Every other column is a label of its header's name (lower case, spaces
//! as `-`); an empty cell is no label.

use std::collections::BTreeMap;

use serde_json::{json, Map, Value};

/// The fields a column may be mapped to.
pub const FIELDS: &[&str] = &[
    "kind", "name", "uri", "platform", "node", "state", "image", "uuid", "cpus", "memory_mib", "addresses", "owner", "class", "service", "lab",
];

/// NetBox's CSV export headers for its virtual machines, as estm's fields.
pub const NETBOX_COLUMNS: &[(&str, &str)] = &[
    ("name", "Name"),
    ("state", "Status"),
    ("platform", "Cluster"),
    ("cpus", "vCPUs"),
    ("memory_mib", "Memory (MB)"),
    ("owner", "Tenant"),
    ("addresses", "Primary IPv4"),
];

/// NetBox's CSV export's column map: those of [`NETBOX_COLUMNS`] its header
/// has (an export carries the columns its table showed).
pub fn netbox_csv_columns(text: &str) -> BTreeMap<String, String> {
    let head = parse_csv(text.lines().next().unwrap_or("")).ok().and_then(|r| r.into_iter().next()).unwrap_or_default();
    NETBOX_COLUMNS
        .iter()
        .filter(|(_, h)| head.iter().any(|x| x.trim().eq_ignore_ascii_case(h)))
        .map(|(f, h)| (f.to_string(), h.to_string()))
        .collect()
}

/// RFC 4180 records: quoted cells (a quote doubled inside), commas, CRLF or LF.
pub fn parse_csv(text: &str) -> Result<Vec<Vec<String>>, String> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    let mut line = 1;
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    cell.push('"');
                }
                '"' => quoted = false,
                '\n' => {
                    line += 1;
                    cell.push(c)
                }
                _ => cell.push(c),
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() => quoted = true,
            ',' => row.push(std::mem::take(&mut cell)),
            '\r' => {}
            '\n' => {
                line += 1;
                row.push(std::mem::take(&mut cell));
                if !(row.len() == 1 && row[0].is_empty()) {
                    rows.push(std::mem::take(&mut row));
                } else {
                    row.clear();
                }
            }
            _ => cell.push(c),
        }
    }
    if quoted {
        return Err(format!("a quoted cell is not closed (line {line})"));
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    Ok(rows)
}

/// `field=Header,field=Header` → field → header.
pub fn parse_columns(spec: &str) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (f, h) = part.split_once('=').ok_or_else(|| format!("{part}: field=Header expected"))?;
        let f = f.trim();
        if !FIELDS.contains(&f) {
            return Err(format!("{f}: not a field — {}", FIELDS.join(", ")));
        }
        out.insert(f.to_string(), h.trim().to_string());
    }
    Ok(out)
}

fn label_name(h: &str) -> String {
    h.trim().to_ascii_lowercase().split_whitespace().collect::<Vec<_>>().join("-")
}

fn split_addresses(v: &str) -> Vec<String> {
    v.split([' ', ',', ';'])
        .map(|a| a.trim().split('/').next().unwrap_or("").to_string())
        .filter(|a| a.parse::<std::net::IpAddr>().is_ok())
        .collect()
}

/// A CSV as an inventory document. `columns`: field → header (a field not
/// named is read from the header of its own name, case and spaces aside).
pub fn csv_doc(text: &str, columns: &BTreeMap<String, String>, import: &str) -> Result<Value, String> {
    let rows = parse_csv(text)?;
    let Some((head, body)) = rows.split_first() else {
        return Err("the file has no header".into());
    };
    let norm = |h: &str| h.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    let mut at: BTreeMap<String, usize> = BTreeMap::new();
    for f in FIELDS {
        let want = columns.get(*f).map(|h| norm(h)).unwrap_or_else(|| f.to_string());
        if let Some(i) = head.iter().position(|h| norm(h) == want) {
            at.insert(f.to_string(), i);
        }
    }
    for (f, h) in columns {
        if !at.contains_key(f) {
            return Err(format!("--columns {f}={h}: the header has no column {h:?} (it has {})", head.join(", ")));
        }
    }
    if !at.contains_key("name") {
        return Err(format!("no name column (the header has {}; --columns name=<Header> names it)", head.join(", ")));
    }
    let used: Vec<usize> = at.values().copied().collect();
    let mut platforms: BTreeMap<String, Value> = BTreeMap::new();
    let (mut vms, mut cts) = (Vec::new(), Vec::new());
    for (n, r) in body.iter().enumerate() {
        let get = |f: &str| at.get(f).and_then(|i| r.get(*i)).map(|c| c.trim().to_string()).unwrap_or_default();
        let name = get("name");
        if name.is_empty() {
            return Err(format!("line {}: no name", n + 2));
        }
        let kind = match get("kind").to_ascii_lowercase().as_str() {
            "" | "vm" | "virtual machine" | "virtual_machine" => "vm",
            "container" | "pod" => "container",
            k => return Err(format!("line {}: kind {k:?} — vm or container", n + 2)),
        };
        let p = get("platform");
        let platform = if p.contains("://") {
            p.clone()
        } else if p.is_empty() {
            format!("csv://{import}")
        } else {
            format!("csv://{import}/{p}")
        };
        platforms.entry(platform.clone()).or_insert_with(|| {
            json!({ "uri": platform, "name": if p.is_empty() { import.to_string() } else { p.clone() }, "kind": kind, "type": crate::model::type_of(&platform) })
        });
        let mut labels = Map::new();
        for f in ["owner", "class", "service", "lab"] {
            let v = get(f);
            if !v.is_empty() {
                labels.insert(f.into(), json!(v));
            }
        }
        for (i, h) in head.iter().enumerate() {
            let v = r.get(i).map(|c| c.trim()).unwrap_or("");
            if !used.contains(&i) && !v.is_empty() && !h.trim().is_empty() {
                labels.insert(label_name(h), json!(v));
            }
        }
        let uri = Some(get("uri")).filter(|u| !u.is_empty()).unwrap_or_else(|| format!("{platform}/{name}"));
        let num = |f: &str| -> Result<Option<u64>, String> {
            let v = get(f);
            if v.is_empty() {
                return Ok(None);
            }
            v.replace([' ', '_'], "").parse::<f64>().map(|x| Some(x.round() as u64)).map_err(|_| format!("line {}: {f} {v:?} is not a number", n + 2))
        };
        let mut row = json!({ "uri": uri, "name": name, "platform": platform, "node": get("node"), "state": get("state"), "labels": labels });
        if kind == "vm" {
            row["uuid"] = json!(get("uuid"));
            if let Some(c) = num("cpus")? {
                row["cpus"] = json!(c);
            }
            if let Some(m) = num("memory_mib")? {
                row["memory_mib"] = json!(m);
            }
            row["addresses"] = json!(split_addresses(&get("addresses")));
            vms.push(row);
        } else {
            row["image"] = json!(get("image"));
            cts.push(row);
        }
    }
    Ok(json!({ "platforms": platforms.into_values().collect::<Vec<_>>(), "vms": vms, "containers": cts }))
}

/// NetBox's virtual machines as an inventory document: its REST answer
/// (`/api/virtualization/virtual-machines/`: `results`, or the list alone).
pub fn netbox_doc(v: &Value, import: &str) -> Result<Value, String> {
    let list = v.get("results").and_then(Value::as_array).or_else(|| v.as_array()).ok_or("not NetBox's virtual machines (no `results`)")?;
    let name_of = |x: &Value| -> String {
        match x {
            Value::String(s) => s.clone(),
            Value::Object(o) => o.get("name").or_else(|| o.get("value")).or_else(|| o.get("display")).and_then(Value::as_str).unwrap_or("").to_string(),
            _ => String::new(),
        }
    };
    let mut platforms: BTreeMap<String, Value> = BTreeMap::new();
    let mut vms = Vec::new();
    for x in list {
        let name = x["name"].as_str().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let cluster = name_of(&x["cluster"]);
        let platform = if cluster.is_empty() { format!("netbox://{import}") } else { format!("netbox://{import}/{cluster}") };
        platforms.entry(platform.clone()).or_insert_with(|| {
            json!({ "uri": platform, "name": if cluster.is_empty() { import.to_string() } else { cluster.clone() }, "kind": "vm", "type": "netbox", "cluster": cluster, "labels": { "site": name_of(&x["site"]) } })
        });
        let mut labels = Map::new();
        for (k, f) in [("owner", "tenant"), ("role", "role"), ("site", "site"), ("netbox-id", "id")] {
            let v = match &x[f] {
                Value::Number(n) => n.to_string(),
                o => name_of(o),
            };
            if !v.is_empty() {
                labels.insert(k.into(), json!(v));
            }
        }
        for t in x["tags"].as_array().into_iter().flatten() {
            let t = t.get("slug").or_else(|| t.get("name")).and_then(Value::as_str).unwrap_or("");
            match t.split_once('=') {
                Some((k, v)) => labels.insert(k.to_string(), json!(v)),
                None if !t.is_empty() => labels.insert(format!("tag-{t}"), json!("true")),
                None => None,
            };
        }
        for (k, v) in x["custom_fields"].as_object().into_iter().flatten() {
            if let Some(v) = v.as_str().map(str::to_string).or_else(|| v.is_number().then(|| v.to_string())) {
                labels.insert(format!("cf-{k}"), json!(v));
            }
        }
        let mut addrs = Vec::new();
        for f in ["primary_ip4", "primary_ip6"] {
            addrs.extend(split_addresses(x[f]["address"].as_str().unwrap_or("")));
        }
        let mut row = json!({ "uri": format!("{platform}/{name}"), "name": name, "platform": platform, "state": name_of(&x["status"]), "labels": labels, "addresses": addrs });
        if let Some(c) = x["vcpus"].as_f64() {
            row["cpus"] = json!(c.round() as u64);
        }
        if let Some(m) = x["memory"].as_u64() {
            row["memory_mib"] = json!(m);
        }
        vms.push(row);
    }
    Ok(json!({ "platforms": platforms.into_values().collect::<Vec<_>>(), "vms": vms, "containers": [] }))
}

/// Is a document NetBox's virtual machines?
pub fn is_netbox(v: &Value) -> bool {
    v.get("results")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
        .is_some_and(|x| x.get("vcpus").is_some() || x.get("cluster").is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: import findings
    #[test]
    fn a_csv_reads_quotes_commas_and_crlf() {
        let r = parse_csv("a,b\r\n\"x, y\",\"say \"\"hi\"\"\"\r\n\r\nlast,\n").unwrap();
        assert_eq!(r, vec![vec!["a", "b"], vec!["x, y", "say \"hi\""], vec!["last", ""]]);
        assert!(parse_csv("a\n\"open").is_err());
    }

    // tests: import findings
    #[test]
    fn a_csv_becomes_vms_and_containers_with_labels_and_a_column_map() {
        let text = "Host Name,Type,Cluster,CPU,RAM,Owner,Cost Centre,IP\nweb01,vm,prod,4,8192,anna,c42,10.0.0.5\nnginx,container,,,,,,\n";
        let cols = parse_columns("name=Host Name, kind=Type, platform=Cluster, cpus=CPU, memory_mib=RAM, addresses=IP").unwrap();
        let d = csv_doc(text, &cols, "cmdb").unwrap();
        let vm = &d["vms"][0];
        assert_eq!(vm["uri"], "csv://cmdb/prod/web01");
        assert_eq!((vm["cpus"].as_u64(), vm["memory_mib"].as_u64()), (Some(4), Some(8192)));
        assert_eq!(vm["labels"]["owner"], "anna");
        assert_eq!(vm["labels"]["cost-centre"], "c42");
        assert_eq!(vm["addresses"], json!(["10.0.0.5"]));
        assert_eq!(d["containers"][0]["uri"], "csv://cmdb/nginx");
        assert_eq!(d["platforms"].as_array().unwrap().len(), 2);
        // the document is estm's own shape: the estm format reads it
        let part = crate::import::to_part(&d, "estm", "cmdb", "t").unwrap();
        assert_eq!((part.vms.len(), part.containers.len()), (1, 1));
        assert!(part.platforms.iter().all(|p| p.state == "not-connected"));
    }

    // tests: import findings
    #[test]
    fn a_csv_without_names_or_with_a_bad_number_or_map_is_refused() {
        assert!(csv_doc("a,b\n1,2\n", &BTreeMap::new(), "x").unwrap_err().contains("no name column"));
        assert!(csv_doc("name,cpus\nw,four\n", &BTreeMap::new(), "x").unwrap_err().contains("not a number"));
        assert!(csv_doc("name,kind\nw,lamp\n", &BTreeMap::new(), "x").unwrap_err().contains("vm or container"));
        assert!(parse_columns("colour=Red").is_err());
        let cols = parse_columns("name=Nom").unwrap();
        assert!(csv_doc("name\nw\n", &cols, "x").unwrap_err().contains("no column \"Nom\""));
    }

    // tests: import findings
    #[test]
    fn netbox_virtual_machines_become_vms_of_a_not_connected_cluster() {
        let v = json!({ "count": 1, "results": [{ "id": 7, "name": "db01", "status": { "value": "active", "label": "Active" }, "cluster": { "name": "pve-a" }, "site": { "name": "dc1" }, "tenant": { "name": "shop" }, "vcpus": 2.0, "memory": 4096, "primary_ip4": { "address": "10.1.0.9/24" }, "tags": [{ "slug": "class=service" }], "custom_fields": { "cost": "c7" } }] });
        assert!(is_netbox(&v));
        let d = netbox_doc(&v, "nb").unwrap();
        let vm = &d["vms"][0];
        assert_eq!(vm["uri"], "netbox://nb/pve-a/db01");
        assert_eq!((vm["state"].as_str(), vm["cpus"].as_u64(), vm["memory_mib"].as_u64()), (Some("active"), Some(2), Some(4096)));
        assert_eq!(vm["labels"]["owner"], "shop");
        assert_eq!(vm["labels"]["class"], "service");
        assert_eq!(vm["labels"]["cf-cost"], "c7");
        assert_eq!(vm["addresses"], json!(["10.1.0.9"]));
        assert_eq!(d["platforms"][0]["type"], "netbox");
        assert!(netbox_doc(&json!({"x": 1}), "nb").is_err());
        let cols = netbox_csv_columns("Name,Status,Cluster,vCPUs,Memory (MB)\ndb02,Active,pve-a,2,2048\n");
        assert_eq!(cols.len(), 5, "the columns the export has, Tenant and Primary IPv4 not: {cols:?}");
    }
}
