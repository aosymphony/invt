---
kind: reference
topic: commands
---

# INVT commands

*Every command of the inventory family, `aoex invt` (binary `aoex-invt`). Sources: the clap tree in `cli/src/main.rs`, the generated surface spec `specs/run/cli/cli.yaml`, the cards in `specs/run/wf/atomic/` and `specs/run/wf/base/`.*

## How the commands are classified

| Command | Sub-command | Group | Purpose |
|---|---|---|---|
| `list` | `vms` | execute | the estate's VMs with class, owner, placement and actions |
| `list` | `containers` | execute | the estate's containers with class, owner, ports and actions |
| `list` | `platforms` | execute | the hypervisors and engines, how each is connected or what it needs |
| `list` | `security` | execute | the security state of every node, VM and container |
| `check` | `classes` | execute | every VM and container held to its class's rules |
| `collect` | `node` | execute | this node's collectors into the store |
| `import` | `findings` | execute | disc's findings or a family's export into the store |
| `set` | `policy` | govern | a parameter policy of a command |
| `get` | `policy` | govern | the stored policies |

- Every command is **atomic**: one compiled command, one card — the generated cards in `specs/run/wf/atomic/` (8), and `collect` in `specs/run/wf/base/collect.yaml`, hand-written because it carries its own schedule (`SUBCOMMAND` `node`; the verb stays compiled).
- `list` and `check` are reads: they change nothing.
- `collect node` and `import findings` write one file of the store each, `import registry` the estate's platform registry; each has its own dry run (`--dry-run`).
- Every listing takes `--json`.
- Exit: 0; 1 class findings (`check classes`); 2 usage; 3 the store, a file or a value does not hold.

## list vms

```sh
aoex invt list vms [--node N] [--class C] [--owner O] [--platform P] [--state S] [--json]
```

- Every VM the store knows: each node's collection, the imports, the families' registries — one row per VM, the best source first.
- The columns: VM, state, vCPU, memory, node, platform, class, owner, disks, actions.
- A node not collected yet is read now and not stored (INVT1004I); a node a platform names that was never collected is said (INVT1003W).
- `--class` takes lab, test, service, infra or none; another value is refused (INVT1014E).
- `--owner none`: the VMs without an owner; empty filters = every row.
- `--json`: `{vms: [...], unreached: [...], not_collected: [...], collected: [...], interval_s, stale_after_s}`; a row carries `uri`, `name`, `platform`, `platform_name`, `node`, `state`, `uuid`, `cpus`, `memory_mib`, `disks`, `labels`, `class`, `lab`, `lab_owner`, `owner`, `acts`, `source`, `seen`, `stale`, `actions`.
- `collected`: per collected node `{node, collected, age_s, age, stale}` — its collection's age against invt.collect.interval; older than 3 × the interval is stale, said once per node (INVT1015W), and every row of that node carries `stale: true`. Every listing (`list vms`, `containers`, `platforms`, `security`) carries the same three fields.

## list containers

```sh
aoex invt list containers [--node N] [--class C] [--owner O] [--state S] [--json]
```

- Every container the store knows: the nodes' Podman (rootless and rootful), the imports, the families' registries.
- The columns: container, state, image, node, engine, class, owner, ports, actions.
- An infra container is read only: its row offers show and logs only (`read_only: true`; the setting invt.class.infra.acts).
- A user's own rootless Podman is that user's lab.

## list workloads

```sh
aoex invt list workloads [--text 'WORDS'] [--json]
```

- The one search over VMs and containers: every word of the text must be in the row — its name, a label (`tier=web`), image, port, disk, node, platform, class, owner or state. Empty = every VM and container.
- Each row carries its `kind` (vm, container) and the actions of the installed families.
- `aoex vift search` is the same. The address a VM has inside is not collected.

## list capacity

```sh
aoex invt list capacity [--node N] [--json]
```

- One row per node of the estate: CPUs, memory and storage with what is free, over VMs and containers together, and what the running VMs are given. More given than there is: the node is overcommitted.
- Free CPUs: all less the load of the last 15 minutes. Free memory: what programs can still have. Storage: libvirt's active pools and the containers' file systems.
- As old as the node's collection; a node whose collection says none is not listed. Platforms read through an import or a family's registry say no capacity.
- `aoex vift capacity` is the same.

## list platforms

```sh
aoex invt list platforms [--kind all|vm|container] [--json]
```

- Every platform the store knows: the nodes' own libvirt and Podman, vvft's and vcft's registries, the imports, and every platform a row names.
- CONNECTION: `connected — the collector of <node>`, `connected — through vvft|vcft`, `unreached — <the tool's reason>`, or `not connected — needs disc or vvft|vcft`.
- A platform not connected offers its registration (`vvft add platform`, `vcft add platform`) and its discovery (`disc discover`).

## list security

```sh
aoex invt list security [--kind all|node|vm|container] [--node N] [--json]
```

- One row per node, VM and container: certificates, secrets not in safe, sudo, ports, four eyes, break-glass.
- What each column reads and says: [`security.md`](security.md).
- Read only: no fixes; the rows offer the commands of cert, safe, idpr and user.

## check classes

```sh
aoex invt check classes [--json]
```

- The rules: [`inventory.md`](inventory.md#the-classes).
- Each finding has a severity, WARN or FAIL, is said (a WARN INVT1011W, a FAIL INVT1016E) and is a row of the table: severity, target, class, node, rule (`owner`, `nodes`, `spread`, `single-node`, `read-only`), finding.
- `single-node`: a service with no placement on another node — its VMs (the same label `service=<name>`; a VM without one is a service of its own) all on one node; a WARN, a FAIL on a node of invt.class.service.single-node-fail (default `ao02`).
- Every other rule is a WARN.
- Exit 0 without a finding (INVT1012I), 1 with findings (INVT1010W; with a FAIL among them also INVT1017E).
- `--json`: `{findings: [{kind, target, class, node, rule, severity, finding}], warn, fail, checked: {vms, containers}}`.

## collect node

```sh
aoex invt collect node [--dry-run] [--json]
```

- Runs this node's collectors (each a setting, on by default) and writes `invt/collected/<node>.yaml` whole.
- A collector that cannot read makes its platform `unreached` with the tool's reason (INVT1006W).
- `--dry-run`: what the collectors read and the file that would be written; nothing written (INVT8120I).
- `--json`: `{node, file, dry_run, platforms, vms, containers, security, unreached}`.
- The sudoers: the files when the account may read them, else the answer of the node's read helper as the node publishes it (`/run/ao-read/ao-invt-sudoers-read.out`, written by a root timer; the collector gets no privilege; [`security.md`](security.md#sudo-through-the-read-helper)).
- **Every 5 minutes on every node:** the card `collect` carries its own schedule `invt-collect` (`every 5m`); each node's workflow engine fires it as its service account ([`schedules.md`](schedules.md)).

## import findings

```sh
aoex invt import findings --file FILE [--format auto|invt|disc|vvft|vcft] [--name NAME] [--dry-run] [--json]
```

- `--file` (must): a JSON or YAML document; the formats: [`inventory.md`](inventory.md#the-imports).
- Written whole to `invt/imports/<name>.yaml`; a second import of the same name replaces the first.
- `--name`: letters, digits, `-`, `_`; empty = the file's name without its extension; another name is refused (INVT1013E).
- A file that does not read (INVT1007E) or is not the format (INVT1008E): exit 3.
- `--dry-run`: what would be written; nothing written.

## import registry

```sh
aoex invt import registry --from vvft|vcft [--file FILE] [--dry-run] [--json]
```

- `--from` (must): the family whose old platform registry is taken over into the estate's registry (`invt/platforms.yaml`).
- `--file`: the old registry; empty = where the family kept it — the estate store's `vvft/platforms.yaml` or `vcft/platforms.yaml`, a single node's `$AO_HOME/config/vvft/platforms.yaml` (`vvft.platforms.file`) or `$AO_HOME/config/vcft/engines.yaml` (`vcft.engines.file`).
- Every platform not in the registry yet is added (kind `vm` from vvft, `container` from vcft, credentials by reference); one there already stays as the registry has it, INVT1021W when its values differ; INVT1019I says how many were added, kept and different.
- The import is noted in the registry (`imported.<family>`); a second run adds nothing.
- The old file is left as it is.
- A file that is not there or does not read: INVT1020E, exit 3.
- `--dry-run`: what would be added; nothing written, no lock taken (INVT8120I).
- `--json`: `{family, file, registry, dry_run, found, added, kept, differ, imported_before}`.
- The node migration: [`inventory.md`](inventory.md#the-families-old-registries).

## set policy · get policy

- The fleet's parameter policies, the same in every family: [policies](../../../ao/docs/md/policies.md#parameter-policies-in-every-family).

```sh
aoex invt set policy --command "list vms" --name service-vms-json --class service --json true
aoex invt get policy --command "list vms"
aoex invt list vms --policy service-vms-json
```
