//! THE ESTATE INVENTORY (family estm): the one table of what runs where.
//!
//! - [`model`]: the rows — platforms, nodes, VMs, containers — and the
//!   inventory they make together.
//! - [`store`]: the estate store's `estm/` directory: one file per node's
//!   collection, one per import, the registered platforms; read merged.
//! - [`registry`]: THE ESTATE'S PLATFORM REGISTRY — vvft and vcft add,
//!   change and remove their platforms here; their old registries imported.
//! - [`estate`]: the estate's nodes (`nodes/<node>.yaml`).
//! - [`collect`]: the read-only collectors of a node — libvirt (virsh),
//!   Podman (rootless and rootful), the node's security state.
//! - [`coverage`]: is every row backed up (prot), watched (moni),
//!   certified (cert) and owned — each gap with the command that closes it.
//! - [`events`]: the changes handed to the notifier (ntfr): a row
//!   appeared, vanished, changed; a node's security state changed.
//! - [`history`]: each collection's and import's differences against the
//!   one it replaces (`estm/history/<source>/`), kept `estm.history.keep`.
//! - [`kube`]: the Kubernetes collector — clusters, nodes, pods read only
//!   through the API with a viewer's kubeconfig.
//! - [`hv`]: the hypervisor managers beyond the own nodes read directly
//!   through vvft's providers, read only.
//! - [`import`]: disc findings and the families' exports into the store.
//! - [`tabular`]: a CSV of VMs and containers, NetBox's virtual machines
//!   (its REST answer or CSV export) as an inventory document.
//! - [`classes`]: a row's class (lab, test, service, infra) and the checks.
//! - [`rules`]: the declared rules, placements and expected rows beside the
//!   built-in class rules (`config/estm/rules.yaml`).
//! - [`actions`]: what the installed families offer on a row.
//! - [`scope`]: the organisation scope of the listings (estm.scope.listings).
//! - [`security`]: the security table — certificates, secrets, sudo,
//!   ports against the firewall zone, four eyes and break-glass.
//! - [`overlay`]: the owner and labels an operator sets on a row, kept
//!   beside the collected rows (`estm/overlay.yaml`).
//! - [`query`]: the listings' `--where` filter, saved queries, rows as CSV.
//! - [`relations`]: the relations between the objects, read from the rows' fields.
//! - [`report`]: a saved query's rows as a CSV report in the store, announced.
//! - [`settings`]: the family's settings (catalogue defaults, estm.env,
//!   the environment).

pub mod actions;
pub mod capacity;
pub mod classes;
pub mod collect;
pub mod coverage;
pub mod estate;
pub mod events;
pub mod history;
pub mod hv;
pub mod import;
pub mod kube;
pub mod model;
pub mod overlay;
pub mod query;
pub mod registry;
pub mod relations;
pub mod report;
pub mod rules;
pub mod scope;
pub mod security;
pub mod settings;
pub mod store;

#[cfg(test)]
mod prim_values_diff;
pub mod table;
pub mod tabular;
pub mod xml;

use std::path::PathBuf;

/// The family's name.
pub const FAMILY: &str = "estm";

/// This node's name in the estate: AO_NODE, else the short host name.
pub fn this_node() -> String {
    if let Some(n) = std::env::var("AO_NODE")
        .ok()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
    {
        return n;
    }
    let h = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    let h = h.trim().split('.').next().unwrap_or("").to_string();
    if h.is_empty() {
        "localhost".into()
    } else {
        h
    }
}

/// Where the estate is: AO_HOME (the installation, its configuration),
/// AO_DATA (the data) and this node's name. The CLI resolves them the
/// fleet's way (command-spec); a test names its own.
#[derive(Debug, Clone, Default)]
pub struct Roots {
    pub home: PathBuf,
    pub data: PathBuf,
    pub node: String,
}

impl Roots {
    pub fn new(home: impl Into<PathBuf>, data: impl Into<PathBuf>, node: &str) -> Self {
        Roots {
            home: home.into(),
            data: data.into(),
            node: node.to_string(),
        }
    }
    /// `$AO_HOME/config/<rest>`.
    pub fn config(&self, rest: &str) -> PathBuf {
        self.home.join("config").join(rest)
    }
}

/// Now, RFC 3339 in UTC to the second.
pub fn now() -> String {
    chrono::Utc::now().format("%Y-%m-%dT%H:%M:%SZ").to_string()
}

/// The account this process runs as.
pub fn account() -> String {
    std::env::var("USER")
        .ok()
        .filter(|u| !u.is_empty())
        .or_else(|| std::env::var("LOGNAME").ok())
        .unwrap_or_else(|| "unknown".into())
}
