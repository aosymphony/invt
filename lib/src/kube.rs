//! THE KUBERNETES COLLECTOR — read only through the cluster's API with a
//! viewer account's kubeconfig (`kubectl get … -o json`; the account needs
//! `get`/`list` on nodes and pods, nothing else): each cluster a platform,
//! its nodes hosts beyond the own nodes (what they have, the pods they
//! run), its pods container rows with their namespace, labels, images,
//! ports and phase.
//!
//! | setting | what |
//! |---|---|
//! | estm.collect.kubernetes | the clusters this node reads: `name=<kubeconfig>`, comma separated (a kubeconfig alone is named by its file); empty = none |
//! | estm.collect.kubectl | the kubectl program (default `kubectl` on PATH) |
//!
//! A cluster that does not answer is an `unreached` platform with the
//! reason — never silently missing. A pod's class: its label `class`, else
//! `infra` in the namespaces kube-system, kube-public, kube-node-lease.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::capacity::HostCapacity;
use crate::collect::Runner;
use crate::model::{Container, Platform};
use crate::settings::Settings;

/// The namespaces whose pods are the cluster's own (class infra).
pub const SYSTEM_NAMESPACES: &[&str] = &["kube-system", "kube-public", "kube-node-lease"];

/// The clusters a node reads: (name, kubeconfig).
pub fn clusters(s: &Settings) -> Vec<(String, String)> {
    s.list("estm.collect.kubernetes")
        .into_iter()
        .map(|w| match w.split_once('=') {
            Some((n, k)) => (n.trim().to_string(), k.trim().to_string()),
            None => {
                let n = std::path::Path::new(&w).file_stem().and_then(|x| x.to_str()).unwrap_or("kubernetes").to_string();
                (n, w)
            }
        })
        .filter(|(n, k)| !n.is_empty() && !k.is_empty())
        .collect()
}

/// A cluster's platform URI.
pub fn cluster_uri(name: &str) -> String {
    format!("kubernetes://{name}")
}

/// A Kubernetes quantity of CPUs (`4`, `3500m`) in whole CPUs.
fn cpus(q: &str) -> u64 {
    match q.strip_suffix('m') {
        Some(m) => m.parse::<u64>().map(|x| x / 1000).unwrap_or(0),
        None => q.parse::<f64>().map(|x| x as u64).unwrap_or(0),
    }
}

/// A Kubernetes quantity of memory (`16303612Ki`, `16Gi`, `1G`, bytes) in bytes.
pub fn bytes(q: &str) -> u64 {
    let units: &[(&str, u64)] = &[("Ki", 1 << 10), ("Mi", 1 << 20), ("Gi", 1 << 30), ("Ti", 1 << 40), ("Pi", 1 << 50), ("k", 1000), ("M", 1_000_000), ("G", 1_000_000_000), ("T", 1_000_000_000_000), ("P", 1_000_000_000_000_000)];
    for (u, f) in units {
        if let Some(n) = q.strip_suffix(u) {
            return n.parse::<f64>().map(|x| (x * *f as f64) as u64).unwrap_or(0);
        }
    }
    // thousandths, as the cluster writes a sum that is no whole number
    if let Some(n) = q.strip_suffix('m') {
        return n.parse::<u64>().map(|x| x / 1000).unwrap_or(0);
    }
    q.parse().unwrap_or(0)
}

fn s(v: &Value, path: &[&str]) -> String {
    let mut x = v;
    for p in path {
        x = &x[*p];
    }
    x.as_str().unwrap_or("").to_string()
}

/// What one cluster's answers make: its platform, its pods as containers,
/// its nodes as hosts. `node`: the AO node that read it.
pub fn rows(name: &str, nodes_json: &str, pods_json: &str, node: &str, at: &str) -> Result<(Platform, Vec<Container>, Vec<HostCapacity>), String> {
    let uri = cluster_uri(name);
    let source = format!("collect:{node}");
    let nodes: Value = serde_json::from_str(nodes_json).map_err(|e| format!("kubectl get nodes: not JSON: {e}"))?;
    let pods: Value = serde_json::from_str(pods_json).map_err(|e| format!("kubectl get pods: not JSON: {e}"))?;
    let mut per_node: BTreeMap<String, u64> = BTreeMap::new();
    let mut cts = Vec::new();
    for p in pods["items"].as_array().into_iter().flatten() {
        let ns = s(p, &["metadata", "namespace"]);
        let pod = s(p, &["metadata", "name"]);
        if pod.is_empty() {
            continue;
        }
        let on = s(p, &["spec", "nodeName"]);
        let phase = s(p, &["status", "phase"]);
        if phase == "Running" && !on.is_empty() {
            *per_node.entry(on.clone()).or_default() += 1;
        }
        let mut labels: BTreeMap<String, String> = p["metadata"]["labels"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect();
        labels.insert("namespace".into(), ns.clone());
        if !on.is_empty() {
            labels.insert("kubernetes.node".into(), on.clone());
        }
        if !labels.contains_key("class") && SYSTEM_NAMESPACES.contains(&ns.as_str()) {
            labels.insert("class".into(), "infra".into());
        }
        let specs: Vec<&Value> = p["spec"]["containers"].as_array().into_iter().flatten().collect();
        let images: Vec<String> = specs.iter().map(|c| s(c, &["image"])).filter(|i| !i.is_empty()).collect();
        let ports: Vec<String> = specs
            .iter()
            .flat_map(|c| c["ports"].as_array().into_iter().flatten())
            .map(|x| format!("{}/{}", x["containerPort"].as_u64().unwrap_or(0), s(x, &["protocol"]).to_ascii_lowercase()))
            .collect();
        if images.len() > 1 {
            labels.insert("images".into(), images.join(" "));
        }
        cts.push(Container {
            uri: format!("{uri}/{ns}/{pod}"),
            name: pod,
            platform: uri.clone(),
            node: String::new(),
            id: s(p, &["metadata", "uid"]),
            image: images.first().cloned().unwrap_or_default(),
            state: phase,
            ports,
            pod: ns,
            labels,
            source: source.clone(),
            seen: at.into(),
        });
    }
    let mut hosts = Vec::new();
    for n in nodes["items"].as_array().into_iter().flatten() {
        let nn = s(n, &["metadata", "name"]);
        if nn.is_empty() {
            continue;
        }
        let ready = n["status"]["conditions"].as_array().into_iter().flatten().any(|c| c["type"] == "Ready" && c["status"] == "True");
        hosts.push(HostCapacity {
            host: format!("{uri}/node/{nn}"),
            cpus: cpus(&s(n, &["status", "capacity", "cpu"])),
            memory: bytes(&s(n, &["status", "capacity", "memory"])),
            vms_running: per_node.get(&nn).copied().unwrap_or(0),
            maintenance: n["spec"]["unschedulable"] == true || !ready,
            platform: uri.clone(),
            cluster: name.into(),
            source: source.clone(),
            seen: at.into(),
            name: nn,
        });
    }
    let platform = Platform {
        uri,
        name: name.into(),
        kind: "container".into(),
        ptype: "kubernetes".into(),
        engine: "orchestrator".into(),
        node: String::new(),
        cluster: name.into(),
        reach: node.into(),
        state: "connected".into(),
        source,
        ..Platform::default()
    };
    Ok((platform, cts, hosts))
}

/// THE CLUSTERS this node reads, each through kubectl: their platforms,
/// pods and nodes; one that does not answer an `unreached` platform.
pub fn collect(r: &dyn Runner, s: &Settings, node: &str, at: &str) -> (Vec<Platform>, Vec<Container>, Vec<HostCapacity>) {
    let kubectl = Some(s.get("estm.collect.kubectl")).filter(|k| !k.trim().is_empty()).unwrap_or_else(|| "kubectl".into());
    let (mut ps, mut cs, mut hs) = (Vec::new(), Vec::new(), Vec::new());
    for (name, cfg) in clusters(s) {
        let get = |what: &str| r.run(&kubectl, &["--kubeconfig", &cfg, "get", what, "--all-namespaces", "-o", "json"]);
        let got = get("nodes").and_then(|n| get("pods").map(|p| (n, p))).and_then(|(n, p)| rows(&name, &n, &p, node, at));
        match got {
            Ok((p, c, h)) => {
                ps.push(p);
                cs.extend(c);
                hs.extend(h);
            }
            Err(why) => ps.push(Platform {
                uri: cluster_uri(&name),
                name: name.clone(),
                kind: "container".into(),
                ptype: "kubernetes".into(),
                engine: "orchestrator".into(),
                cluster: name.clone(),
                reach: node.into(),
                state: "unreached".into(),
                reason: why,
                source: format!("collect:{node}"),
                ..Platform::default()
            }),
        }
    }
    (ps, cs, hs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collect::fake::Fake;

    const NODES: &str = r#"{"items":[{"metadata":{"name":"k1"},"spec":{},"status":{"capacity":{"cpu":"4","memory":"8Gi"},"conditions":[{"type":"Ready","status":"True"}]}},{"metadata":{"name":"k2"},"spec":{"unschedulable":true},"status":{"capacity":{"cpu":"3500m","memory":"16303612Ki"},"conditions":[{"type":"Ready","status":"True"}]}}]}"#;
    const PODS: &str = r#"{"items":[{"metadata":{"name":"web-7d4","namespace":"shop","uid":"u1","labels":{"app":"web","class":"service"}},"spec":{"nodeName":"k1","containers":[{"image":"nginx:1.27","ports":[{"containerPort":80,"protocol":"TCP"}]},{"image":"envoy:1"}]},"status":{"phase":"Running"}},{"metadata":{"name":"coredns-1","namespace":"kube-system","uid":"u2"},"spec":{"nodeName":"k1","containers":[{"image":"coredns:1.11"}]},"status":{"phase":"Running"}}]}"#;

    // tests: collect node
    #[test]
    fn a_cluster_is_a_platform_its_pods_containers_and_its_nodes_hosts() {
        let (p, c, h) = rows("lab", NODES, PODS, "ao01", "t").unwrap();
        assert_eq!((p.uri.as_str(), p.ptype.as_str(), p.kind.as_str(), p.reach.as_str()), ("kubernetes://lab", "kubernetes", "container", "ao01"));
        let web = &c[0];
        assert_eq!(web.uri, "kubernetes://lab/shop/web-7d4");
        assert_eq!((web.image.as_str(), web.state.as_str(), web.pod.as_str()), ("nginx:1.27", "Running", "shop"));
        assert_eq!(web.ports, ["80/tcp"]);
        assert_eq!(web.labels["class"], "service");
        assert_eq!(web.labels["images"], "nginx:1.27 envoy:1");
        assert_eq!(c[1].labels["class"], "infra", "kube-system is the cluster's own");
        assert_eq!((h[0].cpus, h[0].memory, h[0].vms_running, h[0].maintenance), (4, 8 << 30, 2, false));
        assert_eq!((h[1].cpus, h[1].memory, h[1].maintenance), (3, 16303612 << 10, true), "cordoned");
    }

    // tests: collect node
    #[test]
    fn the_clusters_are_read_only_and_one_not_answering_is_unreached() {
        let mut s = Settings::default();
        s.set("estm.collect.kubernetes", "lab=/k/lab.yaml, /k/prod.yaml");
        assert_eq!(clusters(&s), vec![("lab".to_string(), "/k/lab.yaml".to_string()), ("prod".to_string(), "/k/prod.yaml".to_string())]);
        let r = Fake::default()
            .on("kubectl --kubeconfig /k/lab.yaml get nodes --all-namespaces -o json", NODES)
            .on("kubectl --kubeconfig /k/lab.yaml get pods --all-namespaces -o json", PODS)
            .fails("kubectl --kubeconfig /k/prod.yaml get nodes --all-namespaces -o json", "Unable to connect to the server");
        let (p, c, h) = collect(&r, &s, "ao01", "t");
        assert_eq!(p.len(), 2);
        assert_eq!(p[1].state, "unreached");
        assert!(p[1].reason.contains("Unable to connect"));
        assert_eq!((c.len(), h.len()), (2, 2));
        assert_eq!(bytes("1G"), 1_000_000_000);
        assert_eq!((bytes("1.5Gi"), bytes("2Pi"), bytes("128974848000m")), (3 << 29, 2 << 50, 128_974_848));
        assert!(clusters(&Settings::default()).is_empty(), "none by default");
    }
}
