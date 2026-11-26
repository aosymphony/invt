---
kind: reference
topic: commands
---

# INVT commands

*Every command of the inventory family, `aoex invt` (binary `aoex-invt`). Sources: the clap tree in `cli/src/main.rs`, the generated surface spec `specs/run/cli/cli.yaml`, the cards in `specs/run/wf/atomic/`.*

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

- Every command is **atomic**: one compiled command, one generated card in `specs/run/wf/atomic/` (9 cards).
- `list` and `check` are reads: they change nothing.
- `collect node` and `import findings` write one file of the store each and have their own dry run (`--dry-run`).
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
- `--json`: `{vms: [...], unreached: [...], not_collected: [...]}`; a row carries `uri`, `name`, `platform`, `platform_name`, `node`, `state`, `uuid`, `cpus`, `memory_mib`, `disks`, `labels`, `class`, `lab`, `lab_owner`, `owner`, `acts`, `source`, `seen`, `actions`.

## list containers

```sh
aoex invt list containers [--node N] [--class C] [--owner O] [--state S] [--json]
```

- Every container the store knows: the nodes' Podman (rootless and rootful), the imports, the families' registries.
- The columns: container, state, image, node, engine, class, owner, ports, actions.
- An infra container is read only: its row offers show and logs only (`read_only: true`; the setting invt.class.infra.acts).
- A user's own rootless Podman is that user's lab.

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
- Read only: no fixes; the rows offer the commands of cert, safe, idnt and user.

## check classes

```sh
aoex invt check classes [--json]
```

- The rules: [`inventory.md`](inventory.md#the-classes).
- Each finding is said (INVT1011W) and is a row of the table: target, class, node, rule (`owner`, `nodes`, `spread`, `read-only`), finding.
- Exit 0 without a finding (INVT1012I), 1 with findings (INVT1010W).

## collect node

```sh
aoex invt collect node [--dry-run] [--json]
```

- Runs this node's collectors (each a setting, on by default) and writes `invt/collected/<node>.yaml` whole.
- A collector that cannot read makes its platform `unreached` with the tool's reason (INVT1006W).
- `--dry-run`: what the collectors read and the file that would be written; nothing written (INVT8120I).
- `--json`: `{node, file, dry_run, platforms, vms, containers, security, unreached}`.

## import findings

```sh
aoex invt import findings --file FILE [--format auto|invt|disc|vvft|vcft] [--name NAME] [--dry-run] [--json]
```

- `--file` (must): a JSON or YAML document; the formats: [`inventory.md`](inventory.md#the-imports).
- Written whole to `invt/imports/<name>.yaml`; a second import of the same name replaces the first.
- `--name`: letters, digits, `-`, `_`; empty = the file's name without its extension; another name is refused (INVT1013E).
- A file that does not read (INVT1007E) or is not the format (INVT1008E): exit 3.
- `--dry-run`: what would be written; nothing written.

## set policy · get policy

- The fleet's parameter policies, the same in every family: [policies](../../../ao/docs/md/policies.md#parameter-policies-in-every-family).

```sh
aoex invt set policy --command "list vms" --name service-vms-json --class service --json true
aoex invt get policy --command "list vms"
aoex invt list vms --policy service-vms-json
```
