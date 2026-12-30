//! `aoex estm` — THE ESTATE INVENTORY (family estm): what runs where.
//!
//! - `aoex estm list vms | containers | platforms | security` — the tables,
//!   each row with what the installed families offer on it (`--output json`).
//! - `aoex estm check classes` — the rows held to their classes' rules.
//! - `aoex estm collect node` — this node's collectors into the store.
//! - `aoex estm import findings --file F` — disc findings or a family's
//!   export into the store.
//! - `aoex estm import registry --from vvft|vcft` — a family's old platform
//!   registry into the estate's registry, once.
//! - `aoex estm set owner | label --row R` — what an operator says of a row,
//!   kept in estm's overlay beside the collected rows.
//!
//! Exit: 0 · 1 class findings (check classes) · 2 usage · 3 the store, a
//! file or a value does not hold.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use estm_lib::actions;
use estm_lib::collect::{self, Sys};
use estm_lib::model::{Inventory, Part};
use estm_lib::settings::Settings;
use estm_lib::store::Store;
use estm_lib::{classes, import, security, table, Roots};
use serde_json::{json, Value};

/// The family's message catalog (ESTM<NNNN><severity>).
const MESSAGES: &str = include_str!("../../specs/msgs/messages.yaml");

/// The estate inventory: the one table of what runs where — platforms,
/// nodes, VMs, containers, their classes (lab, test, service, infra),
/// owners and placement — and the security state of each. Read-only
/// collectors on every node (libvirt, Podman, the node's security), imports
/// of disc findings and family exports; every row offers the commands of
/// the installed families (vvft, vcft, prot, cert, safe, idpr, idra) and
/// names the family a missing one needs
#[derive(Parser)]
#[command(
    name = "aoex-estm",
    bin_name = "aoex estm",
    version,
    disable_help_subcommand = true
)]
struct Cli {
    #[command(subcommand)]
    command: Top,
}

#[derive(Subcommand)]
enum Top {
    /// List: vms, containers, platforms — the estate's rows; security — the security state of each node, VM and container.
    List {
        #[command(subcommand)]
        cmd: ListCmd,
    },
    /// Check: classes — every VM and container held to its class's rules.
    Check {
        #[command(subcommand)]
        cmd: CheckCmd,
    },
    /// Collect: node — this node's collectors (libvirt, Podman, security) into the store.
    Collect {
        #[command(subcommand)]
        cmd: CollectCmd,
    },
    /// Import: findings — disc's findings or a family's export into the store; registry — a family's old platform registry into the estate's.
    Import {
        #[command(subcommand)]
        cmd: ImportCmd,
    },
    /// Show: vm, container — one row of the inventory with every field, its class, owner, overlay, coverage and actions.
    Show {
        #[command(subcommand)]
        cmd: ShowCmd,
    },
    /// Set: owner, label — what an operator says of a row, kept in estm's overlay beside the collected rows (the estate untouched).
    Set {
        #[command(subcommand)]
        cmd: SetCmd,
    },
    /// Delete: query — a saved query by name.
    Delete {
        #[command(subcommand)]
        cmd: DeleteCmd,
    },
    /// Send: report — a saved query's rows as CSV into the store, announced through the notifier.
    Send {
        #[command(subcommand)]
        cmd: SendCmd,
    },
    /// Write the man pages (`aoex-estm.1`, `aoex-estm-<verb>.1`).
    #[command(hide = true)]
    GenMan {
        #[arg(long, default_value = "cli/man")]
        out: PathBuf,
    },
    /// Dump the CLI surface spec (`specs/run/cli/cli.yaml`).
    #[command(hide = true, name = "gen-specs-cli")]
    GenSpecsCli {
        #[arg(long, default_value = "specs/run/cli/cli.yaml")]
        out: PathBuf,
    },
}

#[derive(Subcommand)]
enum SendCmd {
    /// A saved query's rows as a CSV report, kept in the store and announced through the notifier.
    ///
    /// Runs the listing the query was saved for (`set query --command`, else
    /// `list workloads`) with the query, as `--output csv` gives it; writes
    /// the CSV whole to the store's `estm/reports/<query>/<time>.csv` (the
    /// newest estm.report.keep kept) and sends the notice estm.report
    /// through ntfr (estm.events.enabled false: none). On a schedule: the card
    /// `report` with the schedule estm-report. `--dry-run true`: the rows
    /// read and counted, nothing written or sent. Exit 0; 3 no such query,
    /// the listing refused or the store does not hold.
    #[command(after_long_help = "Examples:\n  aoex estm send report --query service-off-ao02\n  aoex estm send report --query service-off-ao02 --dry-run true --output json")]
    Report {
        /// The saved query (`aoex estm set query`) whose rows are reported.
        #[arg(long, value_name = "QUERY", required = true)]
        query: String,
        /// true = read and count the rows, write and send nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum PlatformKind {
    All,
    Vm,
    Container,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum RowKind {
    All,
    Node,
    Vm,
    Container,
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum Format {
    Auto,
    Estm,
    Disc,
    Vvft,
    Vcft,
    Csv,
    Netbox,
    Secm,
}

#[derive(Subcommand)]
enum ListCmd {
    /// The estate's VMs: node, platform, state, vCPU, memory, disks, class, lab owner, and the actions of the installed families.
    ///
    /// Every VM the store knows — each node's collection (libvirt), the
    /// imports (disc, family exports), the families' registries — one row
    /// per VM, the best source first. A node not collected yet is read now
    /// (not stored; said on stderr). Each row's `actions`: the commands of
    /// the installed families (vvft, prot) for it; a family not installed
    /// is `{family, needs: true, hint}`. Exit 0; 3 the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list vms\n  aoex estm list vms --class service\n  aoex estm list vms --node ao02 --output json\n  aoex estm list vms --owner anna"
    )]
    Vms {
        /// Only the VMs on this node; empty = every node.
        #[arg(long, value_name = "NODE", default_value = "")]
        node: String,
        /// Only this class: lab, test, service, infra, none (the VMs without one); empty = every class.
        #[arg(long, value_name = "CLASS", default_value = "")]
        class: String,
        /// Only the VMs of this owner (a lab's owner, the label owner); none = without one; empty = every owner.
        #[arg(long, value_name = "OWNER", default_value = "")]
        owner: String,
        /// Only the VMs of this platform (its URI or name); empty = every platform.
        #[arg(long, value_name = "PLATFORM", default_value = "")]
        platform: String,
        /// Only the VMs in this state (running, shut off, …); empty = every state.
        #[arg(long, value_name = "STATE", default_value = "")]
        state: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// The estate's containers: node, engine, image, state, ports, class, owner, and the actions of the installed families.
    ///
    /// Every container the store knows — each node's collection (Podman,
    /// rootless and rootful), the imports, the families' registries. An
    /// infra container is read only: its row offers show and logs only
    /// (estm.class.infra.acts). Exit 0; 3 the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list containers\n  aoex estm list containers --class infra\n  aoex estm list containers --node ao02 --output json"
    )]
    Containers {
        /// Only the containers on this node; empty = every node.
        #[arg(long, value_name = "NODE", default_value = "")]
        node: String,
        /// Only this class: lab, test, service, infra, none; empty = every class.
        #[arg(long, value_name = "CLASS", default_value = "")]
        class: String,
        /// Only the containers of this owner; none = without one; empty = every owner.
        #[arg(long, value_name = "OWNER", default_value = "")]
        owner: String,
        /// Only the containers in this state (running, exited, …); empty = every state.
        #[arg(long, value_name = "STATE", default_value = "")]
        state: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// The estate's VMs and containers in one list, found by a text: name, label, image, port, node, owner, state.
    ///
    /// Every word of the text must be in the row: its name, its labels
    /// (`tier=web`), its image, ports, disks, node, platform, class, owner,
    /// state or a VM's address inside (a running libvirt VM's from its
    /// network's leases or the host's ARP table; a family's row's address).
    /// Empty = every VM and container. Exit 0; 3 the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list workloads --text nginx\n  aoex estm list workloads --text 192.168.122.47\n  aoex estm list workloads --text 'tier=web ao02'\n  aoex estm list workloads --text postgres --output json"
    )]
    Workloads {
        /// The words to find, in any order; empty = every VM and container.
        #[arg(long, value_name = "TEXT", default_value = "")]
        text: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// What each node has and what is free, over its VMs and containers together: CPU, memory, storage.
    ///
    /// Read at each node's collection: the CPUs and their load, the memory
    /// programs can still have, libvirt's pools and the containers' file
    /// systems; beside it what the running VMs are given. Beyond the own
    /// nodes: the hosts of the platforms a family reaches over its API, as an
    /// import of `aoex vvft list hosts --output json` brings them — what they
    /// have, and as free what their running VMs are not given (marked `*`,
    /// `measured: false`). Exit 0; 3 the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list capacity\n  aoex estm list capacity --node ao02 --output json"
    )]
    Capacity {
        /// Only this node; empty = every node.
        #[arg(long, value_name = "NODE", default_value = "")]
        node: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// The estate's platforms: hypervisors and container engines, how each is connected, and what it holds.
    ///
    /// Every platform the store knows: the nodes' own libvirt and Podman,
    /// the families' registries (vvft, vcft), the imports. CONNECTION says
    /// how it is read — a node's collector, a family — or that it is NOT
    /// CONNECTED and what it needs (disc or vvft for VMs, disc or vcft for
    /// containers): a platform is never silently missing. Exit 0; 3 the
    /// store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list platforms\n  aoex estm list platforms --kind vm --output json"
    )]
    Platforms {
        /// The kind: all, vm (hypervisors), container (engines).
        #[arg(long, value_enum, value_name = "KIND", default_value = "all")]
        kind: PlatformKind,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// Is every VM and container backed up (prot), watched (moni), certified (cert) and owned? Each gap with the command that closes it.
    ///
    /// One row per VM and container: backup — a prot policy's entry names
    /// it as its source; monitoring — moni's estate names it; certificate —
    /// cert's inventory has one naming it; owner — the row has one (a
    /// lab's, a label's, estm's overlay's). Each aspect is covered, missing
    /// (with `fix`, the command that closes it) or unknown (the family is
    /// not installed or holds nothing yet: `unknown — needs <family>`).
    /// `--missing ASPECT`: only the rows that miss it. Read only. Exit 0; 3
    /// the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list coverage\n  aoex estm list coverage --missing backup\n  aoex estm list coverage --kind vm --node ao02 --output json"
    )]
    Coverage {
        /// The rows: all, vm, container.
        #[arg(long, value_enum, value_name = "KIND", default_value = "all")]
        kind: PlatformKind,
        /// Only the rows of this node; empty = every node.
        #[arg(long, value_name = "NODE", default_value = "")]
        node: String,
        /// Only the rows that miss this: backup, monitoring, certificate, owner; empty = every row.
        #[arg(long, value_name = "ASPECT", default_value = "")]
        missing: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// What changed in the estate since a time: rows appeared, vanished or changed (state, node, class labels, CPUs, memory, image, ports, the nodes' security), from which source.
    ///
    /// The records every collection and import keeps of its differences
    /// (`estm/history/<source>/`, estm.history.keep). `--since` (default
    /// 24h): a time or a duration back. Read only. Exit 0; 3 the store or
    /// a value does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list changes\n  aoex estm list changes --since 7d --kind vm\n  aoex estm list changes --since 2026-12-23 --node ao02 --output json"
    )]
    Changes {
        /// Since when: a time (2026-12-23T10:00:00Z, 2026-12-23) or a duration back (90m, 2h, 7d).
        #[arg(long, value_name = "SINCE", default_value = "24h")]
        since: String,
        /// Only the rows of this node; empty = every node.
        #[arg(long, value_name = "NODE", default_value = "")]
        node: String,
        /// Only this kind of row: vm, container, platform, node; empty = every kind.
        #[arg(long, value_name = "KIND", default_value = "")]
        kind: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// The rules in force: the five built-in class rules and the declared rules, placements and expected rows (estm.rules.file).
    ///
    /// What `check classes` holds the rows to: rule, built-in or
    /// declared, what it says, its severity. A declared file that does not
    /// hold is refused with every problem in it (ESTM1035E). Read only.
    /// Exit 0; 3 the file or the store does not hold.
    #[command(after_long_help = "Examples:\n  aoex estm list rules\n  aoex estm list rules --output json")]
    Rules {
        /// The form of the answer: text or json (json: jSON instead of the table).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// The saved queries: name, the --where expression, the listing it is for, who saved it and when.
    ///
    /// The store's `estm/queries.yaml`; every listing takes one by its
    /// name (`--query NAME`). Read only. Exit 0; 3 the store does not hold.
    #[command(after_long_help = "Examples:\n  aoex estm list queries\n  aoex estm list queries --output json")]
    Queries {
        /// The form of the answer: text or json (json: jSON instead of the table).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// The cloud accounts' resources: identities, policies, buckets, security groups, trails — per account and region.
    ///
    /// One row per resource a cloud account's reading names (secm's
    /// `collect cloud`, taken in by `aoex estm import findings --format
    /// secm`): its type (identity-user, identity-group, identity-role,
    /// policy, bucket, security-group, trail), name, the provider's id,
    /// the account (a platform of kind cloud in `list platforms`) and the
    /// region (`-` = the account's, in no region). An inventory, not a
    /// judgement: what is wrong with a resource is secm's findings. The
    /// estate's accounts see them under the organisation scope. Read only.
    /// Exit 0; 3 the store does not hold or a type that is none.
    #[command(
        after_long_help = "Examples:\n  aoex estm list resources\n  aoex estm list resources --platform prod --type bucket\n  aoex estm list resources --region eu-central-1 --output json\n  aoex estm list resources --where 'type~identity and account=prod' --output csv"
    )]
    Resources {
        /// Only the resources of this account: its platform URI (aws://prod) or its name; empty = every account.
        #[arg(long, value_name = "PLATFORM", default_value = "")]
        platform: String,
        /// Only this type: identity-user, identity-group, identity-role, policy, bucket, security-group, trail; empty = every type.
        #[arg(long = "type", value_name = "TYPE", default_value = "")]
        rtype: String,
        /// Only the resources of this region; empty = every region and the accounts' own.
        #[arg(long, value_name = "REGION", default_value = "")]
        region: String,
        /// The form of the answer: text, json or csv (csv: the resource rows, one line each).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// The relations between the inventory's objects: what runs on what, who owns it, its service, lab, pod, image and storage.
    ///
    /// One row per relation, read from the fields the rows have (nothing
    /// is stored): on-platform, runs-on, in-cluster, owned-by, in-service,
    /// in-lab, in-pod, uses-image, stores-on. `--row`: only the relations
    /// that reach this object — a VM, a container, a platform by URI,
    /// reference or name, or a node, account, service, lab, pod, image or
    /// storage by name or `<kind>:<name>` (`node:ao01`); `--depth N`
    /// follows the relations N steps from it, in both directions (what
    /// shares a node, a service, an owner with it). `--relation`: only
    /// this relation. `--where` filters the relation rows (from_kind,
    /// from_name, relation, to_kind, to_name, node, hops). Read only. Exit
    /// 0; 3 the store does not hold, the row names nothing or more than
    /// one object, a relation or depth that is none.
    #[command(
        after_long_help = "Examples:\n  aoex estm list relations\n  aoex estm list relations --row web01\n  aoex estm list relations --row node:ao02 --depth 2 --relation runs-on\n  aoex estm list relations --where 'to_kind=service and from_kind=vm' --output csv"
    )]
    Relations {
        /// Only the relations that reach this object: a VM's, container's or platform's URI, reference or name, or a node, account, service, lab, pod, image or storage by name or <kind>:<name>; empty = every relation.
        #[arg(long, value_name = "ROW", default_value = "")]
        row: String,
        /// Only this relation: on-platform, runs-on, in-cluster, owned-by, in-service, in-lab, in-pod, uses-image, stores-on; empty = every relation.
        #[arg(long, value_name = "RELATION", default_value = "")]
        relation: String,
        /// With --row: the steps to follow from it, 1 to 8 (1 = its own relations).
        #[arg(long, value_name = "DEPTH", default_value = "1")]
        depth: String,
        /// The form of the answer: text, json or csv (csv: the relation rows, one line each).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
    /// The security state of every node, VM and container: certificates, secrets not in safe, sudo, ports against the firewall zone, four eyes, break-glass.
    ///
    /// Read only — no fixes; each row offers the commands of the installed
    /// families that act (cert, safe, idpr, usrm). Certificates from the
    /// cert family's inventory (else "unknown — needs cert"); the secrets
    /// of AO's configuration that are values, not references (else
    /// "unknown — needs safe"); the sudoers, the listening ports and the
    /// firewall zone from each node's collection; four eyes and break-glass
    /// from user's requirements and account store. Exit 0; 3 the store does
    /// not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm list security\n  aoex estm list security --kind node\n  aoex estm list security --node ao02 --output json"
    )]
    Security {
        /// The rows: all, node, vm, container.
        #[arg(long, value_enum, value_name = "KIND", default_value = "all")]
        kind: RowKind,
        /// Only the rows of this node; empty = every node.
        #[arg(long, value_name = "NODE", default_value = "")]
        node: String,
        /// The form of the answer: text, json or csv (json: jSON instead of the table; csv: the rows, a header and one row per line).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_rows())]
        json: Out,
        #[command(flatten)]
        filter: Filter,
    },
}

#[derive(Subcommand)]
enum CheckCmd {
    /// Every VM and container held to its class's rules: owners, the nodes a service may run on, service VMs never on one node alone, infra containers read only.
    ///
    /// The rules: a lab or test row has an owner (lab=<owner>); a service
    /// row runs only where estm.class.service.nodes allows (`!ao02`); the
    /// service VMs spread over the nodes (estm.class.service.spread); each
    /// service has a placement on a second node (single-node — its VMs are
    /// those labelled service=<name>, a VM without it a service of its own:
    /// WARN, FAIL on a node of estm.class.service.single-node-fail, ao02);
    /// an infra container offers no act (estm.class.infra.acts none). Each
    /// finding is said with its severity (WARN, FAIL); exit 0 none, 1
    /// findings, 3 the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm check classes\n  aoex estm check classes --output json"
    )]
    Classes {
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

#[derive(Subcommand)]
enum CollectCmd {
    /// This node's collectors into the store: libvirt, Podman (rootless and rootful), the node's security state — read only on the node.
    ///
    /// Each collector its setting (estm.collect.*, on by default): libvirt
    /// (`virsh` list, dumpxml, domstate), Podman (`podman ps --all --format
    /// json` — the rootful one through the node's read-only sudoers rule
    /// or its socket), security (the sudoers, `ss -Htlnu`, `firewall-cmd`).
    /// A collector that cannot read makes its platform `unreached` with the
    /// reason. The node's file `estm/collected/<node>.yaml` is written
    /// whole. `--dry-run true`: what it read, nothing written. Exit 0; 3 the
    /// store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm collect node\n  aoex estm collect node --dry-run true\n  aoex estm collect node --output json"
    )]
    Node {
        /// true = read, say what would be written, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

#[derive(Clone, Copy, ValueEnum, PartialEq, Eq)]
enum RegistryFamily {
    Vvft,
    Vcft,
}

#[derive(Subcommand)]
enum ImportCmd {
    /// Disc's findings or a family's export into the store: platforms, VMs, containers — an imported platform is not connected.
    ///
    /// The formats: estm (an inventory), disc (asset records and their
    /// relationships), vvft (`aoex vvft list vms|platforms|hosts --json`), vcft
    /// (`aoex vcft list containers|platforms --json`), csv (a header and one
    /// VM or container per line; `--columns field=Header,…` maps estm's
    /// fields to other headers, every other column a label), netbox
    /// (NetBox's virtual machines: its REST answer or its CSV export — read
    /// only, its clusters not connected), secm (secm's kept reading of a
    /// cloud account, `secm/clouds/<account>.yaml`: the account a platform
    /// of kind cloud, its identities, policies, buckets, security groups
    /// and trails cloud resources — names, ids and regions only); auto
    /// names it from the file (a `.csv` file is csv). Written whole to `estm/imports/<name>.yaml` — a second
    /// import of the same name replaces the first. `--dry-run true`: what it
    /// would write. Exit 0; 3 the file or the format does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm import findings --file disc-dc1.json\n  aoex estm import findings --file cmdb.csv --columns 'name=Host Name,platform=Cluster'\n  aoex estm import findings --file netbox-vms.json --format netbox --name netbox-dc1\n  aoex estm import findings --file vms.json --format vvft --name vvft-ao01\n  aoex estm import findings --file disc-dc1.json --dry-run true"
    )]
    Findings {
        /// The file (JSON or YAML).
        #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "FILE", required = true)]
        file: String,
        /// The format: auto, estm, disc, vvft, vcft, csv, netbox, secm.
        #[arg(long, value_enum, value_name = "FORMAT", default_value = "auto")]
        format: Format,
        /// csv: estm's fields read from other headers, field=Header,… (kind, name, uri, platform, node, state, image, uuid, cpus, memory_mib, addresses, owner, class, service, lab); empty = the headers of the fields' own names.
        #[arg(long, value_name = "COLUMNS", default_value = "")]
        columns: String,
        /// The import's name (its file in the store); empty = the file's name without its extension.
        #[arg(long, value_name = "NAME", default_value = "")]
        name: String,
        /// true = read the file, say what would be written, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// A family's old platform registry (vvft, vcft) into the estate's registry `estm/platforms.yaml` — once; a second run adds nothing.
    ///
    /// vvft and vcft keep no registry of their own: their platforms are the
    /// estate's registry's rows (kind vm, kind container). This takes over
    /// the registry a family kept before — the estate store's
    /// `<family>/platforms.yaml`, a single node's under $AO_HOME
    /// (vvft.platforms.file, vcft.engines.file) — every platform not in the
    /// registry yet is added, one there already stays as the registry has
    /// it (said when its values differ); the import is noted in the
    /// registry, the old file is left as it is. Credentials stay where they
    /// are, named by reference. `--dry-run true`: what it would add. Exit 0; 3
    /// the store or the old registry does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm import registry --from vvft --dry-run true\n  aoex estm import registry --from vvft\n  aoex estm import registry --from vcft --file /app/aoadm/config/vcft/engines.yaml"
    )]
    Registry {
        /// The family whose registry is taken over: vvft, vcft.
        #[arg(long, value_enum, value_name = "FROM", required = true)]
        from: RegistryFamily,
        /// The old registry's file; empty = where the family kept it (the estate store's `<family>/platforms.yaml`, else under $AO_HOME).
        #[arg(value_hint = clap::ValueHint::AnyPath, long, value_name = "FILE", default_value = "")]
        file: String,
        /// true = read the old registry, say what would be added, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

#[derive(Subcommand)]
enum ShowCmd {
    /// The history of one row: every change the collections and imports recorded — appeared, vanished, the fields that changed — when, from which source.
    ///
    /// Every collection and import is compared with the one it replaces;
    /// the differences are kept in `estm/history/<source>/` for
    /// estm.history.keep (90d). The row is named by its URI or its name (a
    /// row that has vanished too). `--since`: a time or a duration back
    /// (`7d`). Read only. Exit 0; 3 the store or a value does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm show history --row web01\n  aoex estm show history --row libvirt+node://ao01/system/web01 --since 7d --output json"
    )]
    History {
        /// The row: its URI or its name.
        #[arg(long, value_name = "ROW", required = true)]
        row: String,
        /// Only the changes after this: a time (2026-12-23T10:00:00Z, 2026-12-23) or a duration back (90m, 2h, 7d); empty = all kept.
        #[arg(long, value_name = "SINCE", default_value = "")]
        since: String,
        /// The form of the answer: text or json (json: jSON instead of the table).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// One VM with every field: platform, node, state, CPUs, memory, disks, addresses, labels, class, owner, overlay, coverage, actions.
    ///
    /// The row as `list vms --output json` has it, and its coverage (`list
    /// coverage`): named by its URI, or by its name when that is one VM
    /// only. Read only. Exit 0; 3 the row or the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm show vm --row web01\n  aoex estm show vm --row libvirt+node://ao01/system/web01 --output json"
    )]
    Vm {
        /// The VM: its URI, or its name when that is one VM only.
        #[arg(long, value_name = "ROW", required = true)]
        row: String,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// One container with every field: engine, node, image, state, ports, pod, labels, class, owner, overlay, coverage, actions.
    ///
    /// The row as `list containers --output json` has it, and its coverage
    /// (`list coverage`): named by its URI, or by its name when that is one
    /// container only. Read only. Exit 0; 3 the row or the store does not
    /// hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm show container --row ceph-mon-ao02\n  aoex estm show container --row podman+node://ao02/system/ceph-mon-ao02 --output json"
    )]
    Container {
        /// The container: its URI, or its name when that is one container only.
        #[arg(long, value_name = "ROW", required = true)]
        row: String,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

#[derive(Subcommand)]
enum DeleteCmd {
    /// A saved query, by its name: the listings' --query no longer finds it.
    ///
    /// Taken out of the store's `estm/queries.yaml` under the store's lock.
    /// `--dry-run true`: what would be deleted. Exit 0; 3 no such query or
    /// the store does not hold.
    #[command(after_long_help = "Examples:\n  aoex estm delete query --name service-off-ao02\n  aoex estm delete query --name service-off-ao02 --dry-run true")]
    Query {
        /// The saved query's name.
        #[arg(long, value_name = "NAME", required = true)]
        name: String,
        /// true = say what would be deleted, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

#[derive(Subcommand)]
enum SetCmd {
    /// A query saved by name for every listing's --query: a --where expression, the listing it is for, a description.
    ///
    /// Kept in the store's `estm/queries.yaml` (the estate's, every node
    /// sees it) under the store's lock; the same name again replaces it.
    /// The expression is checked when it is saved: clauses
    /// <field><op><value> joined by and / or (op = != ~ !~ > < >= <=).
    /// `--dry-run true`: what would be saved. Exit 0; 3 the name, the
    /// expression or the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm set query --name service-off-ao02 --where 'class=service and node!=ao02' --command 'list vms'\n  aoex estm list vms --query service-off-ao02\n  aoex estm set query --name big --where 'memory_mib>=16384' --dry-run true"
    )]
    Query {
        /// The query's name: letters, digits, -, _.
        #[arg(long, value_name = "NAME", required = true)]
        name: String,
        /// The expression, as a listing's --where takes it.
        #[arg(long = "where", value_name = "WHERE", required = true)]
        expr: String,
        /// The listing it is for (list vms, list containers, …); empty = any.
        #[arg(long, value_name = "COMMAND", default_value = "")]
        command: String,
        /// What it finds, in words; empty = none.
        #[arg(long, value_name = "DESCRIPTION", default_value = "")]
        description: String,
        /// true = say what would be saved, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// A row's owner, kept in estm's overlay: it wins over a collected owner label; empty takes it away.
    ///
    /// The row is named by its URI, or by its name when that is one row
    /// only (`list workloads` names them). The owner is kept in the store's
    /// `estm/overlay.yaml` — the VM's or container's own metadata is never
    /// changed. Every listing shows it as the row's `owner`, the label
    /// `owner`, and the row's `overlay` says who set it and when. `--owner
    /// ''` takes it away: the collected owner shows again. `--dry-run
    /// true`: what it would set. Exit 0; 3 the row or the store does not
    /// hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm set owner --row web01 --owner anna\n  aoex estm set owner --row libvirt+node://ao01/system/web01 --owner anna --dry-run true\n  aoex estm set owner --row web01 --owner ''"
    )]
    Owner {
        /// The row: its URI, or its name when that is one row only.
        #[arg(long, value_name = "ROW", required = true)]
        row: String,
        /// The owner (an account or a team); none = take the overlay's owner away.
        #[arg(long, value_name = "OWNER", required = true)]
        owner: String,
        /// true = say what would be set, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
    /// A row's labels (custom fields) name=value, kept in estm's overlay: they win over collected labels; name= takes one away.
    ///
    /// Each `--label name=value` is set on the row in the store's
    /// `estm/overlay.yaml`; `name=` (empty value) takes the overlay's label
    /// away and the collected one, if any, shows again. A label `class=`,
    /// `lab=` or `service=` set here counts for the classes and their
    /// checks like a collected one. The estate itself is never changed.
    /// `--dry-run true`: what it would set. Exit 0; 3 the row, a label or
    /// the store does not hold.
    #[command(
        after_long_help = "Examples:\n  aoex estm set label --row web01 --label cost-centre=c42\n  aoex estm set label --row web01 --label class=service --label service=shop\n  aoex estm set label --row web01 --label cost-centre="
    )]
    Label {
        /// The row: its URI, or its name when that is one row only.
        #[arg(long, value_name = "ROW", required = true)]
        row: String,
        /// A label name=value; name= takes it away; one or more.
        #[arg(long = "label", value_name = "LABEL", required = true, num_args = 1, action = clap::ArgAction::Append)]
        label: Vec<String>,
        /// true = say what would be set, write nothing.
        #[arg(long = "dry-run", value_name = "DRY_RUN", num_args = 0..=1, default_missing_value = "true", action = clap::ArgAction::Set, default_value_t = false)]
        dry_run: bool,
        /// The form of the answer: text or json (json: jSON instead of lines).
        #[arg(long = "output", value_name = "OUTPUT", default_value = "text", action = clap::ArgAction::Set, value_parser = crate::output_json())]
        json: bool,
    },
}

/// The form of a listing's answer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Out {
    Text,
    Json,
    Csv,
}

/// `--output text|json|csv` of a listing.
pub(crate) fn output_rows() -> impl clap::builder::TypedValueParser<Value = Out> {
    clap::builder::TypedValueParser::map(clap::builder::PossibleValuesParser::new(["text", "json", "csv"]), |s: String| match s.as_str() {
        "json" => Out::Json,
        "csv" => Out::Csv,
        _ => Out::Text,
    })
}

/// THE FILTER of every listing: `--where` and a saved `--query`.
#[derive(clap::Args, Clone, Default, Debug)]
struct Filter {
    /// Only the rows that hold this: clauses <field><op><value> joined by and / or (op = != ~ !~ > < >= <=; a=x|y one of); a field is a key of the row's JSON, labels.<name> a label; empty = every row.
    #[arg(long = "where", value_name = "WHERE", default_value = "")]
    expr: String,
    /// Only the rows that hold this saved query (`aoex estm set query`); with --where both must hold; empty = none.
    #[arg(long = "query", value_name = "QUERY", default_value = "")]
    query: String,
}

impl Filter {
    /// Keep the rows that hold the filter.
    fn apply(&self, rows: &mut Vec<Value>) -> Result<(), Fail> {
        let mut qs = Vec::new();
        if !self.expr.trim().is_empty() {
            qs.push(estm_lib::query::parse(&self.expr).map_err(|e| Fail(3, msg(1031, &[("value", &self.expr), ("reason", &e)])))?);
        }
        if !self.query.trim().is_empty() {
            let roots = roots();
            let settings = load_settings(&roots.home);
            let store = Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let saved = store.queries().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let q = saved.queries.get(self.query.trim()).ok_or_else(|| {
                Fail(3, msg(1032, &[("name", self.query.trim()), ("names", &saved.queries.keys().cloned().collect::<Vec<_>>().join(", "))]))
            })?;
            qs.push(estm_lib::query::parse(&q.expr).map_err(|e| Fail(3, msg(1031, &[("value", &q.expr), ("reason", &e)])))?);
        }
        rows.retain(|r| qs.iter().all(|q| q.matches(r)));
        Ok(())
    }
}

/// A listing's answer: the table, the JSON, or its rows as CSV.
fn put(out: Out, v: &Value, text: &str) {
    match out {
        Out::Csv => {
            let rows = ["vms", "containers", "workloads", "nodes", "platforms", "changes", "relations", "resources", "rows"]
                .iter()
                .find_map(|k| v[*k].as_array())
                .cloned()
                .unwrap_or_default();
            print!("{}", estm_lib::query::to_csv(&rows, &["actions"]));
        }
        o => print(o == Out::Json, v, text),
    }
}

/// A failure: its exit code and its catalog message.
struct Fail(u8, String);

/// The catalog's text of message `n`, `{name}` filled from `args`.
fn msg(n: u32, args: &[(&str, &str)]) -> String {
    // the catalogue's one parse and render: msgh_lib::Catalog
    match u16::try_from(n).ok().and_then(|n| msgh_lib::Catalog::from_yaml(MESSAGES).ok()?.render(n, args).ok()) {
        Some((id, text)) => format!("{id} {text}"),
        None => format!("ESTM{n:04}E (no text)"),
    }
}

fn say(n: u32, args: &[(&str, &str)]) {
    eprintln!("{}", msg(n, args));
}

/// `--output text|json` read as "json wanted" (the former `--json` is its alias, specs/run/cli/former.yaml).
pub(crate) fn output_json() -> impl clap::builder::TypedValueParser<Value = bool> {
    clap::builder::TypedValueParser::map(clap::builder::PossibleValuesParser::new(["text", "json"]), |s: String| s == "json")
}

fn main() -> ExitCode {
    command_spec::release_main!();
    let cli = command_spec::clap_bridge::parse_with_policy::<Cli>();
    match run(cli) {
        Ok(code) => code,
        Err(Fail(code, m)) => {
            eprintln!("{m}");
            ExitCode::from(code)
        }
    }
}

/// The settings in force; an old name of a setting still read is said
/// (ESTM1018W, one release).
fn load_settings(home: &Path) -> Settings {
    let s = Settings::load(home);
    for l in s.deprecation_lines() {
        say(1018, &[("line", &l)]);
    }
    s
}

/// Where the estate is, the fleet's way.
fn roots() -> Roots {
    let home = command_spec::access_token::ao_home(&|k| std::env::var(k).ok());
    Roots::new(
        home,
        command_spec::access_token::ao_data_here(),
        &estm_lib::this_node(),
    )
}

/// The context of a listing: the roots, the settings, the store, the
/// families installed, the inventory (this node read now when it is not
/// collected yet).
struct Ctx {
    roots: Roots,
    settings: Settings,
    installed: Option<Vec<String>>,
    inv: Inventory,
    not_collected: Vec<String>,
    /// each collected node's age against the interval (`collected_ages`)
    ages: Vec<Value>,
    interval_s: u64,
    /// what operators said of the rows (`set owner`, `set label`)
    overlay: estm_lib::overlay::Overlay,
    /// the organisation scope: on, an estate account, the account, its organisation
    scope: (bool, bool, String, String),
}

impl Ctx {
    /// Is this node's collection stale?
    fn stale(&self, node: &str) -> bool {
        self.ages
            .iter()
            .any(|a| a["node"] == node && a["stale"] == true)
    }
    /// What every list answer carries about the collections' ages.
    fn freshness(&self) -> Value {
        json!({ "collected": self.ages, "interval_s": self.interval_s, "stale_after_s": self.interval_s * estm_lib::model::STALE_FACTOR })
    }
}

fn ctx(read_here: bool) -> Result<Ctx, Fail> {
    let roots = roots();
    let settings = load_settings(&roots.home);
    let store =
        Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let (mut parts, unread) = store.parts();
    if !unread.is_empty() {
        say(
            1002,
            &[
                ("count", &unread.len().to_string()),
                ("files", &unread.join("; ")),
            ],
        );
    }
    let here = roots.node.clone();
    let collected_here = parts.iter().any(|p| p.source == format!("collect:{here}"));
    let any_on = [
        "estm.collect.libvirt",
        "estm.collect.podman",
        "estm.collect.security",
    ]
    .iter()
    .any(|k| settings.on(k));
    if read_here && !collected_here && any_on {
        say(1004, &[("node", &here)]);
        parts.push(collect::collect(&Sys::default(), &roots, &settings));
    }
    let mut inv = Inventory::merge(parts);
    // THE OVERLAY: what operators said of the rows wins over the collected labels
    let overlay = store.overlay().unwrap_or_else(|e| {
        say(1002, &[("count", "1"), ("files", &e)]);
        estm_lib::overlay::Overlay::default()
    });
    estm_lib::overlay::apply(&mut inv, &overlay);
    // THE ESTATE'S NODES: those collected and those a platform names; a node never collected is said
    let mut nodes: std::collections::BTreeSet<String> = inv
        .platforms
        .iter()
        .filter(|p| p.uri.contains("+node://"))
        .map(|p| p.node.clone())
        .filter(|n| !n.is_empty())
        .collect();
    nodes.extend(inv.nodes.iter().map(|n| n.node.clone()));
    let not_collected: Vec<String> = nodes
        .into_iter()
        .filter(|n| !inv.nodes.iter().any(|x| &x.node == n))
        .collect();
    // the fleet's one installed rule (command-spec over fndn_prim::place)
    let installed = command_spec::rights::installed_families(&roots.home);
    let interval_s = settings.duration_secs("estm.collect.interval", 300);
    let scope = scope_of(&settings);
    let ages = estm_lib::model::collected_ages_now(&inv.nodes, interval_s);
    for a in ages.iter().filter(|a| a["stale"] == true) {
        say(
            1015,
            &[
                ("node", &cell(a, "node")),
                ("age", &cell(a, "age")),
                (
                    "stale",
                    &estm_lib::settings::say_secs(interval_s * estm_lib::model::STALE_FACTOR),
                ),
            ],
        );
    }
    Ok(Ctx {
        roots,
        settings,
        installed,
        inv,
        not_collected,
        ages,
        interval_s,
        overlay,
        scope,
    })
}

/// Who looks and whether the listings are scoped (estm.scope.listings).
fn scope_of(settings: &Settings) -> (bool, bool, String, String) {
    let on = settings.get("estm.scope.listings").trim() == "organisation";
    let me = estm_lib::account();
    let estate = settings.list("estm.scope.estate-accounts").iter().any(|a| a == &me);
    let org = if on && !estate { estm_lib::scope::usrm_org(&me) } else { String::new() };
    (on, estate, me, org)
}

/// THE SCOPE: keep the rows the account may see (`estate_only`: a node
/// table — none unless every row shows); said once (ESTM1036I).
fn scoped(c: &Ctx, rows: &mut Vec<Value>, estate_only: bool) {
    let f = |u: &str| estm_lib::scope::usrm_org(u);
    let sc = estm_lib::scope::Scope { on: c.scope.0, estate: c.scope.1, account: c.scope.2.clone(), organisation: c.scope.3.clone(), org_of: &f };
    if sc.all() {
        return;
    }
    let left = if estate_only {
        let n = rows.len();
        rows.clear();
        n
    } else {
        sc.keep(rows)
    };
    let org = if sc.organisation.is_empty() { "no organisation".to_string() } else { format!("organisation {}", sc.organisation) };
    say(1036, &[("account", &sc.account), ("organisation", &org), ("left", &left.to_string())]);
}

fn cell(v: &Value, k: &str) -> String {
    match &v[k] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        o => o.to_string(),
    }
}

/// An owner filter: empty = every row, `none` = rows without one.
fn owner_hit(want: &str, have: &str) -> bool {
    want.is_empty() || (want == "none" && have.is_empty()) || want == have
}

fn class_hit(want: &str, have: Option<&str>) -> bool {
    want.is_empty() || (want == "none" && have.is_none()) || Some(want) == have
}

fn check_class(c: &str) -> Result<(), Fail> {
    if c.is_empty() || c == "none" || estm_lib::model::CLASSES.contains(&c) {
        Ok(())
    } else {
        Err(Fail(3, msg(1014, &[("value", c)])))
    }
}

/// Is every word of the text in the row (its labels as `name=value`)?
fn found(row: &Value, text: &str) -> bool {
    fn add(v: &Value, to: &mut String) {
        match v {
            Value::String(s) => *to += &format!("{s}\n"),
            Value::Array(a) => a.iter().for_each(|x| add(x, to)),
            _ => {}
        }
    }
    let mut t = String::new();
    for k in ["name", "node", "state", "image", "ports", "pod", "platform", "platform_name", "class", "owner", "uuid", "id", "uri", "addresses"] {
        add(&row[k], &mut t);
    }
    for (k, v) in row["labels"].as_object().into_iter().flatten() {
        t += &format!("{k}={}\n", v.as_str().unwrap_or(""));
    }
    for d in row["disks"].as_array().into_iter().flatten() {
        add(&d["source"], &mut t);
    }
    let t = t.to_lowercase();
    text.to_lowercase().split_whitespace().all(|w| t.contains(w))
}

/// The actions' cell: the commands offered, the families needed.
fn actions_text(a: &[Value]) -> String {
    let mut have: Vec<String> = a
        .iter()
        .filter(|x| x["needs"] != true)
        .map(|x| format!("{} {}", cell(x, "family"), cell(x, "command")))
        .collect();
    have.extend(
        a.iter()
            .filter(|x| x["needs"] == true)
            .map(|x| format!("needs {}", cell(x, "family"))),
    );
    have.join(", ")
}

/// `a` with the fields of `b` added.
fn with(mut a: Value, b: Value) -> Value {
    if let (Some(m), Value::Object(add)) = (a.as_object_mut(), b) {
        m.extend(add);
    }
    a
}

fn print(json_out: bool, v: &Value, text: &str) {
    if json_out {
        println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
    } else if !text.is_empty() {
        println!("{text}");
    }
}

/// The owner the overlay names for a row (it wins over a collected one).
fn overlay_owner(c: &Ctx, uri: &str) -> Option<String> {
    c.overlay.rows.get(uri).map(|m| m.owner.clone()).filter(|o| !o.is_empty())
}

/// THE VM ROWS: the stored VM with its class, lab, owner, platform name, actions.
fn vm_rows(c: &Ctx) -> Vec<Value> {
    let (cls, _) = classes::enrich(&c.inv, &c.settings);
    c.inv
        .vms
        .iter()
        .map(|v| {
            let mut r = serde_json::to_value(v).unwrap_or(Value::Null);
            let k = cls.get(&v.uri).cloned().unwrap_or(json!({}));
            for f in ["class", "lab", "lab_owner", "acts"] {
                r[f] = k[f].clone();
            }
            r["kind"] = json!("vm");
            r["ref"] = json!(estm_lib::model::row_ref(&v.uri));
            r["stale"] = json!(c.stale(&v.node));
            r["overlay"] = estm_lib::overlay::row_note(&c.overlay, &v.uri);
            r["owner"] = json!(overlay_owner(c, &v.uri)
                .or_else(|| k["lab_owner"].as_str().map(str::to_string))
                .or_else(|| v.labels.get("owner").cloned())
                .unwrap_or_default());
            r["platform_name"] = json!(c
                .inv
                .platform(&v.platform)
                .map(|p| p.name.clone())
                .unwrap_or_default());
            r["actions"] = json!(actions::for_vm(
                &c.installed,
                &v.uri,
                &v.state,
                k["acts"].as_str().unwrap_or("all")
            ));
            r
        })
        .collect()
}

/// THE CONTAINER ROWS.
fn container_rows(c: &Ctx) -> Vec<Value> {
    let (_, cls) = classes::enrich(&c.inv, &c.settings);
    c.inv
        .containers
        .iter()
        .map(|x| {
            let mut r = serde_json::to_value(x).unwrap_or(Value::Null);
            let k = cls.get(&x.uri).cloned().unwrap_or(json!({}));
            for f in ["class", "lab", "lab_owner", "acts"] {
                r[f] = k[f].clone();
            }
            r["kind"] = json!("container");
            r["ref"] = json!(estm_lib::model::row_ref(&x.uri));
            r["stale"] = json!(c.stale(&x.node));
            r["read_only"] = json!(k["acts"] == "none");
            r["overlay"] = estm_lib::overlay::row_note(&c.overlay, &x.uri);
            r["owner"] = json!(overlay_owner(c, &x.uri)
                .or_else(|| k["lab_owner"].as_str().map(str::to_string))
                .or_else(|| x.labels.get("owner").cloned())
                .or_else(|| x.labels.get("ao.owner").cloned())
                .unwrap_or_default());
            r["platform_name"] = json!(c
                .inv
                .platform(&x.platform)
                .map(|p| p.name.clone())
                .unwrap_or_default());
            r["actions"] = json!(actions::for_container(
                &c.installed,
                &x.uri,
                &x.state,
                k["acts"].as_str().unwrap_or("all")
            ));
            r
        })
        .collect()
}

/// THE CLOUD RESOURCE ROWS: the stored resource with its kind and its account's name.
fn resource_rows(c: &Ctx) -> Vec<Value> {
    c.inv
        .resources
        .iter()
        .map(|x| {
            let mut r = serde_json::to_value(x).unwrap_or(Value::Null);
            r["kind"] = json!("resource");
            r["platform_name"] = json!(c.inv.platform(&x.platform).map(|p| p.name.clone()).unwrap_or_default());
            r
        })
        .collect()
}

/// How a platform is connected, in words — or what it needs.
fn connection(p: &estm_lib::model::Platform, installed: &Option<Vec<String>>) -> (bool, String) {
    let fam = if p.kind == "container" {
        "vcft"
    } else {
        "vvft"
    };
    if p.state == "unreached" {
        return (false, format!("unreached — {}", p.reason));
    }
    if p.kind == "cloud" {
        return (false, format!("read by secm at {} — aoex secm collect cloud", p.seen));
    }
    if let Some(n) = p.source.strip_prefix("collect:") {
        return (true, format!("connected — the collector of {n}"));
    }
    if matches!(p.source.as_str(), "vvft" | "vcft") && actions::is_installed(installed, &p.source) {
        return (true, format!("connected — through {}", p.source));
    }
    (false, format!("not connected — needs disc or {fam}"))
}

fn run(cli: Cli) -> Result<ExitCode, Fail> {
    match cli.command {
        Top::List { cmd } => list(cmd),
        Top::Set { cmd: SetCmd::Query { name, expr, command, description, dry_run, json } } => queries(Some((name, expr, command, description)), None, dry_run, json),
        Top::Delete { cmd: DeleteCmd::Query { name, dry_run, json } } => queries(None, Some(name), dry_run, json),
        Top::Send { cmd: SendCmd::Report { query, dry_run, json } } => send_report(&query, dry_run, json),
        Top::Set { cmd } => set(cmd),
        Top::Show { cmd } => show(cmd),
        Top::Check {
            cmd: CheckCmd::Classes { json: j },
        } => {
            let c = ctx(true)?;
            let mut rows = vm_rows(&c);
            rows.extend(container_rows(&c));
            scoped(&c, &mut rows, false);
            let mut f = classes::findings(&rows, &c.settings);
            // THE DECLARED RULES beside the built-in ones
            let declared = declared_rules(&c)?;
            f.extend(estm_lib::rules::findings(&declared, &rows));
            for x in &f {
                say(
                    if x["severity"] == "fail" { 1016 } else { 1011 },
                    &[
                        (
                            "target",
                            x["target"]
                                .as_str()
                                .filter(|t| !t.is_empty())
                                .unwrap_or("(the class)"),
                        ),
                        ("class", &cell(x, "class")),
                        ("finding", &cell(x, "finding")),
                    ],
                );
            }
            let (nv, nc) = (
                c.inv.vms.len().to_string(),
                c.inv.containers.len().to_string(),
            );
            let (warn, fail) = classes::counts(&f);
            if f.is_empty() {
                say(1012, &[("vms", &nv), ("containers", &nc)]);
            } else {
                say(1010, &[("count", &f.len().to_string())]);
            }
            if fail > 0 {
                say(
                    1017,
                    &[("fail", &fail.to_string()), ("warn", &warn.to_string())],
                );
            }
            let text = table::table(
                &["SEVERITY", "TARGET", "CLASS", "NODE", "RULE", "FINDING"],
                &f.iter()
                    .map(|x| {
                        vec![
                            cell(x, "severity").to_uppercase(),
                            cell(x, "target"),
                            cell(x, "class"),
                            cell(x, "node"),
                            cell(x, "rule"),
                            cell(x, "finding"),
                        ]
                    })
                    .collect::<Vec<_>>(),
            );
            print(
                j,
                &json!({ "findings": f, "warn": warn, "fail": fail, "checked": { "vms": c.inv.vms.len(), "containers": c.inv.containers.len() } }),
                if f.is_empty() { "" } else { &text },
            );
            Ok(ExitCode::from(if f.is_empty() { 0 } else { 1 }))
        }
        Top::Collect {
            cmd: CollectCmd::Node { dry_run, json: j },
        } => {
            let roots = roots();
            let settings = load_settings(&roots.home);
            let store = Store::resolve(&roots, &settings)
                .map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let mut part = collect::collect(&Sys::default(), &roots, &settings);
            // THE HYPERVISOR MANAGERS this node reads through vvft (estm.collect.hypervisors)
            {
                // a registry that cannot be read is said, not taken for an empty one
                let reg = store.registry().map_err(|e| Fail(3, msg(1001, &[("reason", &e.to_string())])))?;
                let at = part.at.clone();
                let (ps, vs, hs) = estm_lib::hv::collect(&Sys { limit: std::time::Duration::from_secs(120) }, &reg.platforms, &settings, &roots.node, &at);
                part.platforms.extend(ps);
                part.vms.extend(vs);
                part.hosts.extend(hs);
            }
            let file = store.collected_file(&roots.node);
            let before = store.read_part(&file);
            if let Some(b) = &before {
                part.keep_unreached(b);
            }
            let unreached: Vec<Value> = part
                .platforms
                .iter()
                .filter(|p| p.state == "unreached")
                .map(|p| json!({ "platform": p.uri, "reason": p.reason }))
                .collect();
            for u in &unreached {
                say(
                    1006,
                    &[
                        ("platform", &cell(u, "platform")),
                        ("reason", &cell(u, "reason")),
                    ],
                );
            }
            let summary = format!(
                "{} VM(s), {} container(s), {} platform(s){}",
                part.vms.len(),
                part.containers.len(),
                part.platforms.len(),
                if unreached.is_empty() {
                    String::new()
                } else {
                    format!(", {} not reached", unreached.len())
                }
            );
            if dry_run {
                say(
                    8120,
                    &[
                        ("command", "aoex estm collect node"),
                        (
                            "summary",
                            &format!(
                                "{summary} read on {} — {} would be written",
                                roots.node,
                                file.display()
                            ),
                        ),
                    ],
                );
            } else {
                store
                    .write(&file, &part)
                    .map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
                keep_history(&store, &settings, before.as_ref(), &part);
                say(
                    1005,
                    &[
                        ("node", &roots.node),
                        ("summary", &summary),
                        ("file", &file.display().to_string()),
                    ],
                );
            }
            print(
                j,
                &json!({ "node": roots.node, "file": file, "dry_run": dry_run, "platforms": part.platforms.len(), "vms": part.vms.len(), "containers": part.containers.len(), "security": part.security.is_some(), "unreached": unreached }),
                "",
            );
            Ok(ExitCode::SUCCESS)
        }
        Top::Import {
            cmd:
                ImportCmd::Findings {
                    file,
                    format,
                    columns,
                    name,
                    dry_run,
                    json: j,
                },
        } => {
            let roots = roots();
            let settings = load_settings(&roots.home);
            let store = Store::resolve(&roots, &settings)
                .map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let text = std::fs::read_to_string(&file)
                .map_err(|e| Fail(3, msg(1007, &[("file", &file), ("reason", &e.to_string())])))?;
            let name = if name.trim().is_empty() {
                Path::new(&file)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("import")
                    .to_string()
            } else {
                name.trim().to_string()
            };
            if name.is_empty()
                || name.len() > 63
                || !name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            {
                return Err(Fail(3, msg(1013, &[("name", &name)])));
            }
            let fmt = format
                .to_possible_value()
                .map(|v| v.get_name().to_string())
                .unwrap_or_default();
            let cols = estm_lib::tabular::parse_columns(&columns)
                .map_err(|e| Fail(3, msg(1008, &[("format", "csv"), ("reason", &format!("--columns: {e}"))])))?;
            let is_csv_file = file.to_ascii_lowercase().ends_with(".csv");
            let bad = |f: &str, e: String| Fail(3, msg(1008, &[("format", f), ("reason", &e)]));
            // THE TABULAR FORMATS become an inventory document in estm's own shape
            let (doc, detected) = if fmt == "csv" || (fmt == "auto" && is_csv_file) {
                (estm_lib::tabular::csv_doc(&text, &cols, &name).map_err(|e| bad("csv", e))?, "csv".to_string())
            } else if fmt == "netbox" && (is_csv_file || import::read(&text).is_err()) {
                let map = estm_lib::tabular::netbox_csv_columns(&text).into_iter().chain(cols.clone()).collect();
                let mut d = estm_lib::tabular::csv_doc(&text, &map, &name).map_err(|e| bad("netbox", e))?;
                // NetBox's CSV export: its clusters are NetBox's (netbox://), as its REST answer's
                let fix = |u: &str| u.replacen("csv://", "netbox://", 1);
                for p in d["platforms"].as_array_mut().into_iter().flatten() {
                    p["uri"] = json!(fix(p["uri"].as_str().unwrap_or("")));
                    p["type"] = json!("netbox");
                }
                for v in d["vms"].as_array_mut().into_iter().flatten() {
                    for k in ["uri", "platform"] {
                        v[k] = json!(fix(v[k].as_str().unwrap_or("")));
                    }
                }
                (d, "netbox".to_string())
            } else {
                let doc = import::read(&text)
                    .map_err(|e| Fail(3, msg(1007, &[("file", &file), ("reason", &e)])))?;
                if fmt == "netbox" || (fmt == "auto" && estm_lib::tabular::is_netbox(&doc)) {
                    (estm_lib::tabular::netbox_doc(&doc, &name).map_err(|e| bad("netbox", e))?, "netbox".to_string())
                } else if fmt == "auto" {
                    let d = import::detect(&doc).to_string();
                    (doc, d)
                } else {
                    (doc, fmt.clone())
                }
            };
            let as_format = if matches!(detected.as_str(), "csv" | "netbox") { "estm" } else { detected.as_str() };
            let part: Part = import::to_part(&doc, as_format, &name, &estm_lib::now())
                .map_err(|e| Fail(3, msg(1008, &[("format", &detected), ("reason", &e)])))?;
            let out = store.import_file(&name);
            let summary = format!(
                "{} platform(s), {} VM(s), {} container(s){} ({detected})",
                part.platforms.len(),
                part.vms.len(),
                part.containers.len(),
                if part.hosts.is_empty() { String::new() } else { format!(", {} host(s) beyond the own nodes", part.hosts.len()) }
            );
            let summary = if part.resources.is_empty() { summary } else { summary.replacen(" (", &format!(", {} cloud resource(s) (", part.resources.len()), 1) };
            if dry_run {
                say(
                    8120,
                    &[
                        ("command", "aoex estm import findings"),
                        (
                            "summary",
                            &format!("{summary} from {file} — {} would be written", out.display()),
                        ),
                    ],
                );
            } else {
                let before = store.read_part(&out);
                store
                    .write(&out, &part)
                    .map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
                keep_history(&store, &settings, before.as_ref(), &part);
                say(
                    1009,
                    &[
                        ("name", &name),
                        ("summary", &summary),
                        ("file", &out.display().to_string()),
                    ],
                );
            }
            print(
                j,
                &json!({ "name": name, "format": detected, "file": out, "dry_run": dry_run, "platforms": part.platforms.len(), "vms": part.vms.len(), "containers": part.containers.len(), "hosts": part.hosts.len(), "resources": part.resources.len() }),
                "",
            );
            Ok(ExitCode::SUCCESS)
        }
        Top::Import {
            cmd:
                ImportCmd::Registry {
                    from,
                    file,
                    dry_run,
                    json: j,
                },
        } => {
            let family = match from {
                RegistryFamily::Vvft => "vvft",
                RegistryFamily::Vcft => "vcft",
            };
            let roots = roots();
            let settings = load_settings(&roots.home);
            let store = Store::resolve(&roots, &settings)
                .map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let fail = |e: String| Fail(3, msg(1020, &[("family", family), ("reason", &e)]));
            let file = file.trim().to_string();
            let given = (!file.is_empty()).then(|| PathBuf::from(&file));
            let _held = if dry_run {
                None
            } else {
                Some(store.hold().map_err(fail)?)
            };
            let o = store
                .import_registry(family, given.as_deref(), &estm_lib::account(), dry_run)
                .map_err(fail)?;
            for u in &o.differ {
                say(1021, &[("uri", u), ("family", family)]);
            }
            let reg = store.platforms_file().display().to_string();
            let counts = [
                ("added", o.added.len().to_string()),
                ("kept", o.kept.len().to_string()),
                ("differ", o.differ.len().to_string()),
            ];
            if dry_run {
                say(
                    8120,
                    &[
                        ("command", "aoex estm import registry"),
                        (
                            "summary",
                            &format!(
                                "{} of {} platform(s) of {family}'s registry {} would be added to {reg} ({} there already, {} with other values)",
                                counts[0].1, o.found, o.file, counts[1].1, counts[2].1
                            ),
                        ),
                    ],
                );
            } else {
                say(
                    1019,
                    &[
                        ("family", family),
                        ("file", &o.file),
                        ("added", &counts[0].1),
                        ("kept", &counts[1].1),
                        ("differ", &counts[2].1),
                        ("registry", &reg),
                    ],
                );
            }
            print(
                j,
                &json!({ "family": family, "file": o.file, "registry": reg, "dry_run": dry_run, "found": o.found, "added": o.added, "kept": o.kept, "differ": o.differ, "imported_before": o.before }),
                "",
            );
            Ok(ExitCode::SUCCESS)
        }
        Top::GenMan { out } => gen_man(&out)
            .map(|_| ExitCode::SUCCESS)
            .map_err(|e| Fail(2, e)),
        Top::GenSpecsCli { out } => gen_specs_cli(&out)
            .map(|_| ExitCode::SUCCESS)
            .map_err(|e| Fail(2, e)),
    }
}

/// THE HISTORY of a write: its differences against the part it replaced,
/// kept as one record (none without changes); old records pruned. A record
/// that cannot be written is said, never a failure of the write itself.
fn keep_history(store: &Store, settings: &Settings, before: Option<&Part>, part: &Part) -> Vec<estm_lib::history::Change> {
    let changes = estm_lib::history::diff(before, part);
    let rec = estm_lib::history::Record {
        source: part.source.clone(),
        at: part.at.clone(),
        by: part.by.clone(),
        before: before.map(|b| b.at.clone()).unwrap_or_default(),
        changes: changes.clone(),
    };
    let keep = settings.duration_secs("estm.history.keep", 90 * 86_400);
    match store.record_history(&rec, keep) {
        Ok((Some(f), _)) => say(1026, &[("count", &changes.len().to_string()), ("source", &part.source), ("file", &f.display().to_string())]),
        Ok((None, _)) => {}
        Err(e) => say(1027, &[("source", &part.source), ("reason", &e)]),
    }
    // THE CHANGE EVENTS: handed to the notifier; raising never fails the write
    if settings.on("estm.events.enabled") {
        let max = settings.int("estm.events.max", 20).max(1) as usize;
        let list = estm_lib::events::notices(&rec, max);
        for l in estm_lib::events::raise(&list, std::time::Duration::from_secs(10)) {
            say(1030, &[("line", &l)]);
        }
    }
    changes
}

/// The declared rules in force (estm.rules.file); a file that does not hold is refused.
fn declared_rules(c: &Ctx) -> Result<estm_lib::rules::Rules, Fail> {
    let f = estm_lib::rules::file(&c.roots.home, &c.settings.get("estm.rules.file"));
    estm_lib::rules::load(&f).map_err(|e| Fail(3, msg(1035, &[("reason", &e)])))
}

/// One row of a kind by its URI or its unique name.
fn one_row(rows: Vec<Value>, row: &str, kind: &str) -> Result<Value, Fail> {
    // a reference (`estm:<URI>`) names the row by its URI
    let row = row.trim();
    let row = row.strip_prefix(estm_lib::model::REF_SCHEME).unwrap_or(row);
    if let Some(r) = rows.iter().find(|r| r["uri"] == row) {
        return Ok(r.clone());
    }
    let hits: Vec<&Value> = rows.iter().filter(|r| r["name"] == row).collect();
    match hits.len() {
        1 => Ok(hits[0].clone()),
        0 => Err(Fail(3, msg(1023, &[("row", row), ("reason", &format!("no {kind} of that URI or name in the inventory"))]))),
        n => Err(Fail(3, msg(1023, &[("row", row), ("reason", &format!("{row:?} names {n} rows — give one by its URI: {}", hits.iter().map(|r| cell(r, "uri")).collect::<Vec<_>>().join(", ")))]))),
    }
}

/// `show vm`, `show container`: one row with every field and its coverage.
fn show(cmd: ShowCmd) -> Result<ExitCode, Fail> {
    if let ShowCmd::History { row, since, json: j } = cmd {
        return show_history(&row, &since, j);
    }
    let c = ctx(true)?;
    let (mut r, j) = match cmd {
        ShowCmd::Vm { row, json } => (one_row({ let mut r = vm_rows(&c); scoped(&c, &mut r, false); r }, &row, "VM")?, json),
        ShowCmd::Container { row, json } => (one_row({ let mut r = container_rows(&c); scoped(&c, &mut r, false); r }, &row, "container")?, json),
        ShowCmd::History { .. } => unreachable!("answered above"),
    };
    let src = estm_lib::coverage::Sources::read(&c.roots, &c.installed);
    r["coverage"] = estm_lib::coverage::row(&r, &src);
    let mut lines = Vec::new();
    for k in ["kind", "name", "uri", "state", "node", "platform", "platform_name", "class", "owner", "image", "cpus", "memory_mib", "uuid", "id", "pod", "source", "seen"] {
        let v = cell(&r, k);
        if !v.is_empty() {
            lines.push(vec![k.to_uppercase(), v]);
        }
    }
    for (k, v) in r["labels"].as_object().into_iter().flatten() {
        lines.push(vec![format!("LABEL {k}"), v.as_str().unwrap_or("").to_string()]);
    }
    for k in ["addresses", "ports"] {
        let v: Vec<String> = r[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        if !v.is_empty() {
            lines.push(vec![k.to_uppercase(), v.join(" ")]);
        }
    }
    for d in r["disks"].as_array().into_iter().flatten() {
        lines.push(vec!["DISK".into(), format!("{} {} {}", cell(d, "target"), cell(d, "source"), cell(d, "format")).trim().to_string()]);
    }
    if !r["overlay"].is_null() {
        lines.push(vec!["OVERLAY".into(), format!("set by {} at {}", cell(&r["overlay"], "by"), cell(&r["overlay"], "at"))]);
    }
    for a in estm_lib::coverage::ASPECTS {
        lines.push(vec![format!("COVERAGE {a}"), cell(&r["coverage"][*a], "text")]);
    }
    lines.push(vec!["ACTIONS".into(), actions_text(r["actions"].as_array().map(Vec::as_slice).unwrap_or(&[]))]);
    let text = table::table(&["FIELD", "VALUE"], &lines);
    print(j, &with(r, c.freshness()), &text);
    Ok(ExitCode::SUCCESS)
}

/// The history's records since a time (`--since` empty: all kept).
fn history_since(since: &str) -> Result<(Vec<estm_lib::history::Record>, String), Fail> {
    let roots = roots();
    let settings = load_settings(&roots.home);
    let store = Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let t = if since.trim().is_empty() {
        None
    } else {
        Some(estm_lib::history::parse_since_now(since).map_err(|e| Fail(3, msg(1028, &[("value", since), ("reason", &e)])))?)
    };
    let (recs, unread) = store.history(t);
    if !unread.is_empty() {
        say(1002, &[("count", &unread.len().to_string()), ("files", &unread.join("; "))]);
    }
    Ok((recs, t.map(|t| t.format("%Y-%m-%dT%H:%M:%SZ").to_string()).unwrap_or_default()))
}

fn changes_table(rows: &[Value], with_row: bool) -> String {
    let mut head = vec!["AT", "SOURCE", "CHANGE", "KIND"];
    if with_row {
        head.extend(["NAME", "NODE"]);
    }
    head.push("FIELDS");
    table::table(
        &head,
        &rows
            .iter()
            .map(|r| {
                let mut v = vec![cell(r, "at"), cell(r, "source"), cell(r, "change"), cell(r, "kind")];
                if with_row {
                    v.extend([cell(r, "name"), cell(r, "node")]);
                }
                v.push(estm_lib::history::fields_text(r));
                v
            })
            .collect::<Vec<_>>(),
    )
}

/// `show history --row R`: the row's changes, oldest first.
fn show_history(row: &str, since: &str, j: bool) -> Result<ExitCode, Fail> {
    let (recs, from) = history_since(since)?;
    let row = row.trim();
    let mut rows = estm_lib::history::change_rows(&recs);
    rows.retain(|r| r["row"] == row || r["name"] == row);
    let uris: std::collections::BTreeSet<String> = rows.iter().map(|r| cell(r, "row")).collect();
    if uris.len() > 1 {
        say(1029, &[("row", row), ("uris", &uris.into_iter().collect::<Vec<_>>().join(", "))]);
    }
    print(j, &json!({ "row": row, "since": from, "changes": rows }), &changes_table(&rows, false));
    Ok(ExitCode::SUCCESS)
}

/// `set query` (Some(name, where, command, description)), `delete query` (Some(name)).
fn queries(set: Option<(String, String, String, String)>, delete: Option<String>, dry_run: bool, j: bool) -> Result<ExitCode, Fail> {
    let roots = roots();
    let settings = load_settings(&roots.home);
    let store = Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let name = set.as_ref().map(|s| s.0.clone()).or(delete.clone()).unwrap_or_default();
    let name = name.trim().to_string();
    if !estm_lib::query::name_ok(&name) {
        return Err(Fail(3, msg(1034, &[("name", &name)])));
    }
    let _held = if dry_run { None } else { Some(store.hold().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?) };
    let mut all = store.queries().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let file = store.queries_file().display().to_string();
    let (command, what) = match set {
        Some((_, expr, command, description)) => {
            estm_lib::query::parse(&expr).map_err(|e| Fail(3, msg(1031, &[("value", &expr), ("reason", &e)])))?;
            let had = all.queries.contains_key(&name);
            all.queries.insert(
                name.clone(),
                estm_lib::query::Saved { expr, command: command.trim().to_string(), description: description.trim().to_string(), by: estm_lib::account(), at: estm_lib::now() },
            );
            ("aoex estm set query", if had { "replaced" } else { "saved" })
        }
        None => {
            if all.queries.remove(&name).is_none() {
                return Err(Fail(3, msg(1032, &[("name", &name), ("names", &all.queries.keys().cloned().collect::<Vec<_>>().join(", "))])));
            }
            ("aoex estm delete query", "deleted")
        }
    };
    if dry_run {
        say(8120, &[("command", command), ("summary", &format!("query {name} would be {what} in {file}"))]);
    } else {
        store.save_queries(&all).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
        say(1033, &[("name", &name), ("what", what), ("file", &file)]);
    }
    print(j, &json!({ "name": name, "done": what, "dry_run": dry_run, "file": file, "query": all.queries.get(&name) }), "");
    Ok(ExitCode::SUCCESS)
}

/// `send report`: the saved query's listing as CSV, into the store, announced.
fn send_report(query: &str, dry_run: bool, j: bool) -> Result<ExitCode, Fail> {
    let roots = roots();
    let settings = load_settings(&roots.home);
    let store = Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let query = query.trim();
    let saved = store.queries().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let q = saved
        .queries
        .get(query)
        .ok_or_else(|| Fail(3, msg(1032, &[("name", query), ("names", &saved.queries.keys().cloned().collect::<Vec<_>>().join(", "))])))?;
    let listing = estm_lib::report::listing(&q.command).map_err(|e| Fail(3, msg(1038, &[("query", query), ("reason", &e)])))?;
    // the listing itself, as this program answers it: the same rows and columns
    let exe = std::env::current_exe().map_err(|e| Fail(3, msg(1038, &[("query", query), ("reason", &e.to_string())])))?;
    let mut args: Vec<&str> = listing.split(' ').collect();
    args.extend(["--query", query, "--output", "csv"]);
    let out = std::process::Command::new(&exe)
        .args(&args)
        .stderr(std::process::Stdio::inherit())
        .output()
        .map_err(|e| Fail(3, msg(1038, &[("query", query), ("reason", &e.to_string())])))?;
    if !out.status.success() {
        let why = format!("aoex estm {} exited {}", args.join(" "), out.status.code().unwrap_or(-1));
        return Err(Fail(3, msg(1038, &[("query", query), ("reason", &why)])));
    }
    let csv = String::from_utf8_lossy(&out.stdout).into_owned();
    let rows = estm_lib::report::csv_rows(&csv);
    let at = estm_lib::now();
    let keep = settings.int("estm.report.keep", 30).max(0) as usize;
    let (file, sent) = if dry_run {
        say(8120, &[("command", "aoex estm send report"), ("summary", &format!("{rows} row(s) of aoex estm {listing} --query {query} would be written to {} and announced", store.reports_dir(query).display()))]);
        (String::new(), Vec::new())
    } else {
        let file = store.write_report(query, &at, &csv, keep).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?.display().to_string();
        say(1037, &[("query", query), ("rows", &rows.to_string()), ("listing", listing), ("file", &file)]);
        let sent = if settings.on("estm.events.enabled") {
            estm_lib::events::raise(&[estm_lib::report::notice(query, listing, rows, &file, &at)], std::time::Duration::from_secs(30))
        } else {
            Vec::new()
        };
        for l in &sent {
            say(1030, &[("line", l)]);
        }
        (file, sent)
    };
    print(j, &json!({ "query": query, "listing": format!("aoex estm {listing}"), "rows": rows, "file": file, "at": at, "dry_run": dry_run, "notified": sent }), "");
    Ok(ExitCode::SUCCESS)
}

/// `set owner`, `set label`: one change of a row's overlay, under the store's lock.
fn set(cmd: SetCmd) -> Result<ExitCode, Fail> {
    let (row, owner, labels, dry_run, j, command) = match cmd {
        SetCmd::Query { .. } => unreachable!("answered by queries"),
        SetCmd::Owner { row, owner, dry_run, json } => (row, Some(if owner.trim() == "none" { String::new() } else { owner }), Vec::new(), dry_run, json, "aoex estm set owner"),
        SetCmd::Label { row, label, dry_run, json } => {
            let mut l = Vec::new();
            for x in &label {
                l.push(estm_lib::overlay::parse_label(x).map_err(|e| Fail(3, msg(1024, &[("value", x), ("reason", &e)])))?);
            }
            (row, None, l, dry_run, json, "aoex estm set label")
        }
    };
    let roots = roots();
    let settings = load_settings(&roots.home);
    let store = Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let (inv, _) = store.inventory();
    let (uri, kind) = estm_lib::overlay::find_row(&inv, &row).map_err(|e| Fail(3, msg(1023, &[("row", &row), ("reason", &e)])))?;
    let _held = if dry_run { None } else { Some(store.hold().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?) };
    let mut o = store.overlay().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
    let said = estm_lib::overlay::change(&mut o, &uri, owner.as_deref(), &labels, &estm_lib::account(), &estm_lib::now());
    let file = store.overlay_file().display().to_string();
    let what = if said.is_empty() { "nothing changed".to_string() } else { said.join(", ") };
    if dry_run {
        say(8120, &[("command", command), ("summary", &format!("{uri}: {what} — {file} would be written"))]);
    } else {
        if !said.is_empty() {
            store.save_overlay(&o).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
        }
        say(1022, &[("row", &uri), ("what", &what), ("file", &file)]);
    }
    print(
        j,
        &json!({ "row": uri, "kind": kind, "changed": said, "dry_run": dry_run, "file": file, "overlay": estm_lib::overlay::row_note(&o, &uri) }),
        "",
    );
    Ok(ExitCode::SUCCESS)
}

/// iclm's compliance report of every host with an inventory, or why there is
/// none. Its exit code is not asked: the report itself says what is missing.
fn patches(installed: &dyn Fn(&str) -> bool) -> Result<Value, String> {
    use fndn_prim::call::{program_of, Call, Outcome};
    if !installed("iclm") {
        return Err("needs iclm".into());
    }
    let limit = std::time::Duration::from_secs(120);
    match Call::program(program_of("iclm")).args(["host", "compliance", "--output", "json"]).timeout(limit).capture(256 << 20).run() {
        Outcome::Exited(e) => serde_json::from_str(&e.stdout_text()).map_err(|_| {
            let said = e.stderr_text();
            format!("iclm gave no report: {}", said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("no reason said").trim())
        }),
        Outcome::Absent(why) | Outcome::Failed(why) => Err(why),
        Outcome::TimedOut { .. } => Err("iclm did not answer".into()),
    }
}

fn list(cmd: ListCmd) -> Result<ExitCode, Fail> {
    match cmd {
        ListCmd::Vms {
            node,
            class,
            owner,
            platform,
            state,
            json: j,
            filter,
        } => {
            check_class(&class)?;
            let c = ctx(true)?;
            let mut rows = vm_rows(&c);
            rows.retain(|r| {
                (node.is_empty() || cell(r, "node") == node)
                    && class_hit(&class, r["class"].as_str())
                    && owner_hit(&owner, &cell(r, "owner"))
                    && (platform.is_empty()
                        || cell(r, "platform") == platform
                        || cell(r, "platform_name") == platform)
                    && (state.is_empty() || cell(r, "state") == state)
            });
            scoped(&c, &mut rows, false);
            filter.apply(&mut rows)?;
            let unreached: Vec<Value> = c
                .inv
                .platforms
                .iter()
                .filter(|p| p.kind == "vm" && p.state == "unreached")
                .map(|p| json!({ "platform": p.uri, "reason": p.reason }))
                .collect();
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let text = table::table(
                &[
                    "VM", "STATE", "CPUS", "MEMORY", "NODE", "PLATFORM", "CLASS", "OWNER", "DISKS",
                    "ACTIONS",
                ],
                &rows
                    .iter()
                    .map(|r| {
                        vec![
                            cell(r, "name"),
                            cell(r, "state"),
                            r["cpus"]
                                .as_u64()
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| "-".into()),
                            r["memory_mib"]
                                .as_u64()
                                .map(|n| format!("{n} MiB"))
                                .unwrap_or_else(|| "-".into()),
                            cell(r, "node"),
                            cell(r, "platform_name"),
                            r["class"].as_str().unwrap_or("-").into(),
                            r["owner"]
                                .as_str()
                                .filter(|o| !o.is_empty())
                                .unwrap_or("-")
                                .into(),
                            r["disks"]
                                .as_array()
                                .map(|d| d.len().to_string())
                                .unwrap_or_default(),
                            actions_text(r["actions"].as_array().map(Vec::as_slice).unwrap_or(&[])),
                        ]
                    })
                    .collect::<Vec<_>>(),
            );
            put(
                j,
                &with(
                    json!({ "vms": rows, "unreached": unreached, "not_collected": c.not_collected }),
                    c.freshness(),
                ),
                &text,
            );
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Containers {
            node,
            class,
            owner,
            state,
            json: j,
            filter,
        } => {
            check_class(&class)?;
            let c = ctx(true)?;
            let mut rows = container_rows(&c);
            rows.retain(|r| {
                (node.is_empty() || cell(r, "node") == node)
                    && class_hit(&class, r["class"].as_str())
                    && owner_hit(&owner, &cell(r, "owner"))
                    && (state.is_empty() || cell(r, "state").eq_ignore_ascii_case(&state))
            });
            scoped(&c, &mut rows, false);
            filter.apply(&mut rows)?;
            let unreached: Vec<Value> = c
                .inv
                .platforms
                .iter()
                .filter(|p| p.kind == "container" && p.state == "unreached")
                .map(|p| json!({ "platform": p.uri, "reason": p.reason }))
                .collect();
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let text = table::table(
                &[
                    "CONTAINER",
                    "STATE",
                    "IMAGE",
                    "NODE",
                    "ENGINE",
                    "CLASS",
                    "OWNER",
                    "PORTS",
                    "ACTIONS",
                ],
                &rows
                    .iter()
                    .map(|r| {
                        vec![
                            cell(r, "name"),
                            cell(r, "state"),
                            cell(r, "image"),
                            cell(r, "node"),
                            cell(r, "platform_name"),
                            r["class"].as_str().unwrap_or("-").into(),
                            r["owner"]
                                .as_str()
                                .filter(|o| !o.is_empty())
                                .unwrap_or("-")
                                .into(),
                            r["ports"]
                                .as_array()
                                .map(|p| {
                                    p.iter()
                                        .filter_map(Value::as_str)
                                        .collect::<Vec<_>>()
                                        .join(" ")
                                })
                                .unwrap_or_default(),
                            actions_text(r["actions"].as_array().map(Vec::as_slice).unwrap_or(&[])),
                        ]
                    })
                    .collect::<Vec<_>>(),
            );
            put(
                j,
                &with(
                    json!({ "containers": rows, "unreached": unreached, "not_collected": c.not_collected }),
                    c.freshness(),
                ),
                &text,
            );
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Workloads { text: words, json: j, filter } => {
            let c = ctx(true)?;
            let mut rows = vm_rows(&c);
            rows.extend(container_rows(&c));
            rows.retain(|r| found(r, &words));
            scoped(&c, &mut rows, false);
            filter.apply(&mut rows)?;
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let text = table::table(
                &["KIND", "NAME", "STATE", "NODE", "PLATFORM", "IMAGE", "CLASS", "OWNER", "ACTIONS"],
                &rows
                    .iter()
                    .map(|r| {
                        let mut v: Vec<String> = ["kind", "name", "state", "node", "platform_name", "image", "class", "owner"].iter().map(|k| cell(r, k)).collect();
                        v.push(actions_text(r["actions"].as_array().map(Vec::as_slice).unwrap_or(&[])));
                        v
                    })
                    .collect::<Vec<_>>(),
            );
            put(j, &with(json!({ "workloads": rows, "not_collected": c.not_collected }), c.freshness()), &text);
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Capacity { node, json: j, filter } => {
            let c = ctx(true)?;
            let mut rows = estm_lib::capacity::rows(&c.inv);
            rows.retain(|r| node.is_empty() || r["node"] == node.as_str());
            scoped(&c, &mut rows, true);
            filter.apply(&mut rows)?;
            for r in rows.iter_mut() {
                r["stale"] = json!(c.stale(&cell(r, "node")));
            }
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let size = |v: &Value| fndn_prim::value::Bytes(v.as_u64().unwrap_or(0)).human();
            let text = table::table(
                &["NODE", "CPUS", "FREE", "GIVEN TO VMS", "MEMORY", "FREE", "GIVEN TO VMS", "VMS", "CONTAINERS", "STORAGE FREE"],
                &rows
                    .iter()
                    .map(|r| {
                        let disks = r["storage"].as_array().into_iter().flatten().map(|d| format!("{} {} of {}", cell(d, "name"), size(&d["free"]), size(&d["size"])));
                        let node = if r["measured"] == false { format!("{} *", cell(r, "node")) } else { cell(r, "node") };
                        vec![node, cell(r, "cpus"), cell(r, "cpus_free"), cell(r, "cpus_vms"), size(&r["memory"]), size(&r["memory_free"]), size(&r["memory_vms"]), cell(r, "vms"), cell(r, "containers"), disks.collect::<Vec<_>>().join(", ")]
                    })
                    .collect::<Vec<_>>(),
            );
            let text = if rows.iter().any(|r| r["measured"] == false) { format!("{text}\n* a host of a platform a family reaches over its API (beyond the own nodes): free = what its running VMs are not given; nothing measured") } else { text };
            put(j, &with(json!({ "nodes": rows, "not_collected": c.not_collected }), c.freshness()), &text);
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Platforms { kind, json: j, filter } => {
            let c = ctx(true)?;
            let mut rows: Vec<Value> = c
                .inv
                .platforms
                .iter()
                .filter(|p| match kind {
                    PlatformKind::All => true,
                    PlatformKind::Vm => p.kind == "vm",
                    PlatformKind::Container => p.kind == "container",
                })
                .map(|p| {
                    let (connected, how) = connection(p, &c.installed);
                    let mut r = serde_json::to_value(p).unwrap_or(Value::Null);
                    r["connected"] = json!(connected);
                    r["connection"] = json!(how);
                    r["vms"] = json!(c.inv.vms.iter().filter(|v| v.platform == p.uri).count());
                    r["containers"] = json!(c
                        .inv
                        .containers
                        .iter()
                        .filter(|x| x.platform == p.uri)
                        .count());
                    r["resources"] = json!(c.inv.resources.iter().filter(|x| x.platform == p.uri).count());
                    // a cloud account is read by secm: no family's command is offered on it here
                    r["actions"] = if p.kind == "cloud" { json!([]) } else { json!(actions::for_platform(
                        &c.installed,
                        &p.uri,
                        &p.kind,
                        &p.ptype,
                        connected
                    )) };
                    r
                })
                .collect();
            scoped(&c, &mut rows, true);
            filter.apply(&mut rows)?;
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let text = table::table(
                &[
                    "PLATFORM",
                    "KIND",
                    "TYPE",
                    "NODE",
                    "VMS",
                    "CONTAINERS",
                    "CONNECTION",
                    "ACTIONS",
                ],
                &rows
                    .iter()
                    .map(|r| {
                        vec![
                            if cell(r, "name").is_empty() {
                                cell(r, "uri")
                            } else {
                                format!("{} ({})", cell(r, "name"), cell(r, "uri"))
                            },
                            cell(r, "kind"),
                            cell(r, "type"),
                            cell(r, "node"),
                            cell(r, "vms"),
                            cell(r, "containers"),
                            cell(r, "connection"),
                            actions_text(r["actions"].as_array().map(Vec::as_slice).unwrap_or(&[])),
                        ]
                    })
                    .collect::<Vec<_>>(),
            );
            put(
                j,
                &with(
                    json!({ "platforms": rows, "not_collected": c.not_collected }),
                    c.freshness(),
                ),
                &text,
            );
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Rules { json: j } => {
            let roots = roots();
            let settings = load_settings(&roots.home);
            let f = estm_lib::rules::file(&roots.home, &settings.get("estm.rules.file"));
            let r = estm_lib::rules::load(&f).map_err(|e| Fail(3, msg(1035, &[("reason", &e)])))?;
            let rows = estm_lib::rules::listed(&r);
            let text = table::table(&["RULE", "SOURCE", "SEVERITY", "WHAT"], &rows.iter().map(|r| ["rule", "source", "severity", "what"].iter().map(|k| cell(r, k)).collect()).collect::<Vec<_>>());
            print(j, &json!({ "file": f, "rules": rows }), &text);
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Queries { json: j } => {
            let roots = roots();
            let settings = load_settings(&roots.home);
            let store = Store::resolve(&roots, &settings).map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let all = store.queries().map_err(|e| Fail(3, msg(1001, &[("reason", &e)])))?;
            let rows: Vec<Value> = all.queries.iter().map(|(n, q)| json!({ "name": n, "where": q.expr, "command": q.command, "description": q.description, "by": q.by, "at": q.at })).collect();
            let text = table::table(&["NAME", "WHERE", "COMMAND", "DESCRIPTION", "BY", "AT"], &rows.iter().map(|r| ["name", "where", "command", "description", "by", "at"].iter().map(|k| cell(r, k)).collect()).collect::<Vec<_>>());
            print(j, &json!({ "queries": rows }), &text);
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Changes { since, node, kind, json: j, filter } => {
            if !kind.is_empty() && !["vm", "container", "platform", "node"].contains(&kind.as_str()) {
                return Err(Fail(3, msg(1028, &[("value", &kind), ("reason", "--kind is vm, container, platform or node")])));
            }
            let (recs, from) = history_since(&since)?;
            let mut rows = estm_lib::history::change_rows(&recs);
            rows.retain(|r| (node.is_empty() || cell(r, "node") == node) && (kind.is_empty() || cell(r, "kind") == kind));
            // scoped: only the changes of the rows the account sees now
            let roots_ = roots();
            let sc = scope_of(&load_settings(&roots_.home));
            if sc.0 && !sc.1 {
                let c = ctx(false)?;
                let mut seen = vm_rows(&c);
                seen.extend(container_rows(&c));
                scoped(&c, &mut seen, false);
                let uris: std::collections::BTreeSet<String> = seen.iter().map(|r| cell(r, "uri")).collect();
                rows.retain(|r| uris.contains(&cell(r, "row")));
            }
            filter.apply(&mut rows)?;
            let count = |c: &str| rows.iter().filter(|r| r["change"] == c).count();
            put(
                j,
                &json!({ "since": from, "changes": rows, "appeared": count("appeared"), "vanished": count("vanished"), "changed": count("changed") }),
                &changes_table(&rows, true),
            );
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Coverage { kind, node, missing, json: j, filter } => {
            if !missing.is_empty() && !estm_lib::coverage::ASPECTS.contains(&missing.as_str()) {
                return Err(Fail(3, msg(1025, &[("value", &missing)])));
            }
            let c = ctx(true)?;
            let mut rows = Vec::new();
            if kind != PlatformKind::Container {
                rows.extend(vm_rows(&c));
            }
            if kind != PlatformKind::Vm {
                rows.extend(container_rows(&c));
            }
            rows.retain(|r| node.is_empty() || cell(r, "node") == node);
            scoped(&c, &mut rows, false);
            let src = estm_lib::coverage::Sources::read(&c.roots, &c.installed);
            let mut cov: Vec<Value> = rows.iter().map(|r| estm_lib::coverage::row(r, &src)).collect();
            if !missing.is_empty() {
                cov.retain(|r| r["missing"].as_array().is_some_and(|m| m.iter().any(|a| a == missing.as_str())));
            }
            filter.apply(&mut cov)?;
            for r in cov.iter_mut() {
                r["stale"] = json!(c.stale(&cell(r, "node")));
            }
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let findings = estm_lib::coverage::findings(&cov);
            let st = |r: &Value, a: &str| match r[a]["state"].as_str().unwrap_or("") {
                "covered" => "yes".to_string(),
                "missing" => "MISSING".to_string(),
                _ => r[a]["text"].as_str().unwrap_or("unknown").to_string(),
            };
            let text = table::table(
                &["KIND", "NAME", "NODE", "CLASS", "BACKUP", "MONITORING", "CERTIFICATE", "OWNER"],
                &cov.iter()
                    .map(|r| {
                        vec![cell(r, "kind"), cell(r, "name"), cell(r, "node"), r["class"].as_str().unwrap_or("-").into(), st(r, "backup"), st(r, "monitoring"), st(r, "certificate"), st(r, "owner")]
                    })
                    .collect::<Vec<_>>(),
            );
            let count = |a: &str| cov.iter().filter(|r| r[a]["state"] == "missing").count();
            put(
                j,
                &with(
                    json!({ "rows": cov, "findings": findings, "missing": { "backup": count("backup"), "monitoring": count("monitoring"), "certificate": count("certificate"), "owner": count("owner") }, "not_collected": c.not_collected }),
                    c.freshness(),
                ),
                &text,
            );
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Resources { platform, rtype, region, json: out, filter } => {
            if !rtype.is_empty() && !estm_lib::model::RESOURCE_TYPES.contains(&rtype.as_str()) {
                return Err(Fail(3, msg(1041, &[("value", &rtype), ("types", &estm_lib::model::RESOURCE_TYPES.join(", "))])));
            }
            let c = ctx(true)?;
            let mut rows = resource_rows(&c);
            rows.retain(|r| {
                (platform.is_empty() || cell(r, "platform") == platform || cell(r, "account") == platform)
                    && (rtype.is_empty() || cell(r, "type") == rtype)
                    && (region.is_empty() || cell(r, "region") == region)
            });
            scoped(&c, &mut rows, true);
            filter.apply(&mut rows)?;
            let mut by: std::collections::BTreeMap<String, usize> = Default::default();
            for r in &rows {
                *by.entry(cell(r, "type")).or_default() += 1;
            }
            let unreached: Vec<Value> = c.inv.platforms.iter().filter(|p| p.kind == "cloud" && p.state == "unreached").map(|p| json!({ "platform": p.uri, "reason": p.reason })).collect();
            let dash = |s: String| if s.is_empty() { "-".to_string() } else { s };
            let text = table::table(
                &["RESOURCE", "TYPE", "ACCOUNT", "REGION", "ID", "SEEN"],
                &rows.iter().map(|r| vec![cell(r, "name"), cell(r, "type"), cell(r, "account"), dash(cell(r, "region")), dash(cell(r, "id")), cell(r, "seen")]).collect::<Vec<_>>(),
            );
            put(out, &with(json!({ "resources": rows, "count": by, "unreached": unreached, "not_collected": c.not_collected }), c.freshness()), &text);
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Relations { row, relation, depth, json: out, filter } => {
            if !relation.is_empty() && !estm_lib::relations::RELATIONS.contains(&relation.as_str()) {
                return Err(Fail(3, msg(1039, &[("value", &relation), ("relations", &estm_lib::relations::RELATIONS.join(", "))])));
            }
            let steps = depth.trim().parse::<usize>().ok().filter(|d| (1..=8).contains(d)).ok_or_else(|| Fail(3, msg(1040, &[("value", &depth)])))?;
            let c = ctx(true)?;
            let mut rows = vm_rows(&c);
            rows.extend(container_rows(&c));
            // the scope: the rows the account may see; the platforms' own relations for the estate's accounts only
            let every_row = !c.scope.0 || c.scope.1;
            scoped(&c, &mut rows, false);
            let platforms: Vec<Value> = if every_row { c.inv.platforms.iter().map(|p| serde_json::to_value(p).unwrap_or(Value::Null)).collect() } else { Vec::new() };
            if every_row {
                rows.extend(resource_rows(&c));
            }
            let mut rel = estm_lib::relations::derive(&rows, &platforms);
            if !row.trim().is_empty() {
                let ends = estm_lib::relations::ends(&rel, &row);
                match ends.len() {
                    1 => rel = estm_lib::relations::reach(&rel, &ends, steps),
                    0 => return Err(Fail(3, msg(1023, &[("row", row.trim()), ("reason", "no object of that URI, reference or name has a relation in the inventory")]))),
                    n => return Err(Fail(3, msg(1023, &[("row", row.trim()), ("reason", &format!("{:?} names {n} objects — give one by its id: {}", row.trim(), ends.join(", ")))]))),
                }
            }
            rel.retain(|r| relation.is_empty() || r["relation"] == relation.as_str());
            for r in rel.iter_mut() {
                r["stale"] = json!(c.stale(&cell(r, "node")));
            }
            filter.apply(&mut rel)?;
            for n in &c.not_collected {
                say(1003, &[("node", n)]);
            }
            let mut by: std::collections::BTreeMap<String, usize> = Default::default();
            for r in &rel {
                *by.entry(cell(r, "relation")).or_default() += 1;
            }
            let text = table::table(
                &["FROM", "KIND", "RELATION", "TO", "KIND", "NODE"],
                &rel.iter()
                    .map(|r| vec![cell(r, "from_name"), cell(r, "from_kind"), cell(r, "relation"), cell(r, "to_name"), cell(r, "to_kind"), Some(cell(r, "node")).filter(|n| !n.is_empty()).unwrap_or_else(|| "-".into())])
                    .collect::<Vec<_>>(),
            );
            put(out, &with(json!({ "relations": rel, "count": by, "not_collected": c.not_collected }), c.freshness()), &text);
            Ok(ExitCode::SUCCESS)
        }
        ListCmd::Security {
            kind,
            node,
            json: j,
            filter,
        } => {
            let c = ctx(true)?;
            let inst = |f: &str| actions::is_installed(&c.installed, f);
            let warn = c.settings.int("estm.security.cert-warn-days", 30);
            let mut rows = security::rows(&c.inv, &c.roots, warn, &inst);
            rows.retain(|r| {
                let k = cell(r, "kind");
                (match kind {
                    RowKind::All => true,
                    RowKind::Node => k == "node",
                    RowKind::Vm => k == "vm",
                    RowKind::Container => k == "container",
                }) && (node.is_empty() || cell(r, "node") == node)
            });
            scoped(&c, &mut rows, true);
            let lacks = if rows.iter().any(|r| cell(r, "kind") != "container") { patches(&inst) } else { Err(String::new()) };
            for r in rows.iter_mut() {
                // an image is patched by its next build, not in place
                r["patches"] = if cell(r, "kind") == "container" { json!({ "state": "n/a", "text": "-" }) } else { security::patches_cell(&lacks, &cell(r, "name")) };
            }
            filter.apply(&mut rows)?;
            for r in rows.iter_mut() {
                let k = cell(r, "kind");
                r["actions"] = json!(actions::for_security(&c.installed, &k, r));
                r["stale"] = json!(c.stale(&cell(r, "node")));
            }
            let t = |r: &Value, k: &str| r[k]["text"].as_str().unwrap_or("").to_string();
            let text = table::table(
                &[
                    "KIND",
                    "NAME",
                    "NODE",
                    "CERTIFICATES",
                    "SECRETS",
                    "SUDO",
                    "PORTS",
                    "FOUR EYES",
                    "BREAK-GLASS",
                    "PATCHES",
                ],
                &rows
                    .iter()
                    .map(|r| {
                        vec![
                            cell(r, "kind"),
                            cell(r, "name"),
                            cell(r, "node"),
                            t(r, "certificates"),
                            t(r, "secrets"),
                            t(r, "sudo"),
                            t(r, "ports"),
                            t(r, "four_eyes"),
                            t(r, "break_glass"),
                            t(r, "patches"),
                        ]
                    })
                    .collect::<Vec<_>>(),
            );
            put(
                j,
                &with(
                    json!({ "rows": rows, "not_collected": c.not_collected }),
                    c.freshness(),
                ),
                &text,
            );
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn gen_specs_cli(out: &Path) -> Result<(), String> {
    use clap::CommandFactory;
    let cmd = command_spec::clap_bridge::with_policy(Cli::command(), "estm");
    let spec = command_spec::clap_bridge::dump(&cmd, "estm", "aoex-estm", false);
    let head = "\
# `estm` — CLI surface spec: the valid commands at every level (a
# level's children live under its `commands:` wrapper) and every
# parameter (help/type/default/env/possible values).
# Generated by the binary's gen-specs-cli verb from the live clap tree —
# the Rust source stays the single definition. Regenerate after any CLI
# surface change (like gen-man).
";
    let yaml = spec.to_spec_yaml().map_err(|e| e.to_string())?;
    let yaml = command_spec::stamp_kind_markers(&yaml, &[], &[]);
    if let Some(parent) = out.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(out, format!("{head}{yaml}")).map_err(|e| e.to_string())?;
    println!("wrote {}", out.display());
    Ok(())
}

fn gen_man(out: &Path) -> Result<(), String> {
    use clap::CommandFactory;
    std::fs::create_dir_all(out).map_err(|e| e.to_string())?;
    fn write(cmd: &clap::Command, name: &str, out: &Path) -> Result<(), String> {
        let mut buf = Vec::new();
        clap_mangen::Man::new(cmd.clone().name(name.to_string()))
            .render(&mut buf)
            .map_err(|e| e.to_string())?;
        std::fs::write(out.join(format!("{name}.1")), buf).map_err(|e| e.to_string())?;
        for sub in cmd.get_subcommands().filter(|s| !s.is_hide_set()) {
            write(sub, &format!("{name}-{}", sub.get_name()), out)?;
        }
        Ok(())
    }
    write(
        &command_spec::clap_bridge::with_policy(Cli::command(), "estm"),
        "aoex-estm",
        out,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests: list workloads
    #[test]
    fn a_row_is_found_by_every_word_of_the_text() {
        let r = json!({ "name": "Web-1", "node": "ao02", "labels": { "tier": "front" }, "ports": ["443"], "disks": [{ "source": "/i/w.qcow2" }], "addresses": ["192.168.122.47", "fd00::47"], "actions": [{ "command": "delete vm" }] });
        for t in ["", "web", "AO02 tier=front", "443", "qcow2", "192.168.122.47", "fd00::47"] {
            assert!(found(&r, t), "{t}");
        }
        assert!(!found(&r, "web ao01") && !found(&r, "delete"));
    }
    use estm_lib::model::Platform;

    /// THE INSTALLED FAMILIES are the fleet's one rule (command-spec over
    /// fndn_prim::place): an install stamp, not a family-shaped directory
    /// (the copy this crate had counted `home`, `work` or a subtree an
    /// uninstall left); nothing installed is a development estate.
    // tests: list vms
    #[test]
    fn installed_is_the_install_stamp_rule() {
        let d = std::env::temp_dir().join(format!("estm-installed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::create_dir_all(d.join("config")).unwrap();
        std::fs::create_dir_all(d.join("vcft")).unwrap();
        assert_eq!(command_spec::rights::installed_families(&d), None, "nothing installed: a development estate");
        for f in ["estm", "vvft"] {
            std::fs::create_dir_all(d.join(f)).unwrap();
            std::fs::write(d.join(f).join(".install-stamp"), "commit=test\n").unwrap();
        }
        let installed = command_spec::rights::installed_families(&d);
        assert_eq!(installed.clone().unwrap(), ["ao", "estm", "vvft"], "vcft has a subtree, no stamp");
        assert!(actions::is_installed(&installed, "vvft") && !actions::is_installed(&installed, "vcft"));
        let _ = std::fs::remove_dir_all(&d);
    }

    // tests: check classes
    #[test]
    fn the_catalog_has_every_message_the_command_emits() {
        for n in [
            1001, 1002, 1003, 1004, 1005, 1006, 1007, 1008, 1009, 1010, 1011, 1012, 1013, 1014,
            1015, 1016, 1017, 1018, 1019, 1020, 1021, 1022, 1023, 1024, 1025, 1026, 1027, 1028, 1029, 1030, 1031, 1032, 1033, 1034, 1035, 1036, 1037, 1038, 1039, 1040, 1041, 8120, 8121, 8122,
        ] {
            assert!(!msg(n, &[]).contains("(no text)"), "ESTM{n}");
        }
        assert!(msg(1014, &[("value", "prod")]).starts_with("ESTM1014E --class prod"));
    }

    // tests: list platforms
    #[test]
    fn a_platform_says_how_it_is_connected_or_what_it_needs() {
        let p = |source: &str, kind: &str, state: &str| Platform {
            uri: "x://h".into(),
            kind: kind.into(),
            source: source.into(),
            state: state.into(),
            reason: "why".into(),
            ..Platform::default()
        };
        let only = Some(vec!["ao".to_string(), "estm".to_string()]);
        assert_eq!(
            connection(&p("collect:ao01", "vm", "connected"), &only),
            (true, "connected — the collector of ao01".to_string())
        );
        assert_eq!(
            connection(&p("vvft", "vm", ""), &only),
            (false, "not connected — needs disc or vvft".to_string())
        );
        assert_eq!(
            connection(&p("vvft", "vm", ""), &None),
            (true, "connected — through vvft".to_string())
        );
        assert_eq!(
            connection(&p("import:d", "container", "not-connected"), &only),
            (false, "not connected — needs disc or vcft".to_string())
        );
        assert_eq!(
            connection(&p("collect:ao01", "vm", "unreached"), &only).1,
            "unreached — why"
        );
    }

    // tests: list vms
    #[test]
    fn filters_take_empty_for_every_row_and_none_for_the_rows_without() {
        assert!(
            owner_hit("", "anna")
                && owner_hit("none", "")
                && !owner_hit("none", "anna")
                && owner_hit("anna", "anna")
        );
        assert!(
            class_hit("", Some("lab"))
                && class_hit("none", None)
                && !class_hit("service", Some("lab"))
        );
        assert!(
            check_class("prod").is_err() && check_class("infra").is_ok() && check_class("").is_ok()
        );
    }

    // tests: list vms
    #[test]
    fn the_actions_cell_lists_the_offers_then_the_needs() {
        let a = vec![
            json!({"family": "vvft", "command": "show vm"}),
            json!({"family": "prot", "needs": true, "hint": "aoex install --family prot"}),
        ];
        assert_eq!(actions_text(&a), "vvft show vm, needs prot");
    }
}

#[cfg(test)]
mod prim_msg_diff;

/// THE FORMER FORMS (specs/run/cli/former.yaml, the shared layer ao-clap
/// `command_spec::former`): each old call is rewritten to the new form the
/// parser takes, named in a warning (`--json` stays, silent); from the
/// table's release on it is refused.
#[cfg(test)]
mod former_forms {
    use clap::{CommandFactory, Parser};
    use command_spec::former::{rewrite, Table};

    fn table() -> Table {
        Table::from_yaml(include_str!("../../specs/run/cli/former.yaml")).expect("former.yaml")
    }

    fn judge(call: &[&str], release: &str) -> Result<(Vec<String>, Vec<String>), String> {
        let argv: Vec<String> = std::iter::once("aoex-estm").chain(call.iter().copied()).map(String::from).collect();
        let cmd = crate::Cli::command();
        let r = rewrite(&argv, "estm", Some(&table()), &command_spec::command_path::ClapShape(&cmd), Some(release))?;
        Ok((r.argv, r.warnings))
    }

    #[test]
    fn the_former_forms_run_with_a_warning_until_their_release() {
        let cases: &[(&[&str], &[&str], bool)] = &[
        (&["list", "vms", "--json"][..], &["list", "vms", "--output", "json"][..], true),
        (&["collect", "node", "--dry-run", "--json"][..], &["collect", "node", "--dry-run", "true", "--output", "json"][..], true),
        ];
        for (old, new, warned) in cases {
            let (argv, warnings) = judge(old, "1.1.68").unwrap();
            assert_eq!(&argv[1..], *new, "{old:?}");
            assert_eq!(!warnings.is_empty(), *warned, "{old:?}: {warnings:?}");
            assert!(warnings.iter().all(|w| w.contains("is an old form")), "{warnings:?}");
            crate::Cli::try_parse_from(&argv).unwrap_or_else(|e| panic!("{old:?} -> {argv:?}: {e}"));
            if *warned {
                let refused = judge(old, "1.1.71").unwrap_err();
                assert!(refused.contains("refused since v1.1.71"), "{old:?}: {refused}");
            }
        }
    }
}
