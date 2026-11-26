---
kind: design
topic: inventory
---

# The estate inventory

*What invt holds, where it keeps it, how it is filled, and how the action families stand on it. The commands: [`commands.md`](commands.md); the security table: [`security.md`](security.md).*

## What it is for

- The VM, container and security tables of an estate are invt's: they are there on every estate, with or without vvft and vcft.
- invt owns the one inventory of the estate; the action families keep no registry of their own beside it.
- The action families (vvft, vcft, prot, cert, safe, idnt, iris, user) add commands on its rows.
- invt is read only towards the estate: it reads and records, it never changes a platform, a VM or a container.

## The rows

| Row | Identity | What it carries |
|---|---|---|
| platform | its URI (`libvirt+node://ao01/system`, `podman+node://ao02/system`, `proxmox://pve9:8006/pve9`) | name, kind (vm, container), type (libvirt, podman, proxmox, vsphere, kubernetes, …), node, cluster, labels, reach, credentials by reference, added, by, state, reason, source, seen |
| node | its name | when it was last collected, its GUI daemon's address |
| VM | `<platform URI>/<name>` | platform, node, state, uuid, vCPU, memory, disks (target, device, source, format), labels, source, seen |
| container | `<engine URI>/<name>` | platform (its engine), node, id, image, state, published ports, pod, labels, source, seen |

- `source` says where a row comes from: `collect:<node>`, `import:<name>`, `vvft`, `vcft`, `registry`.
- A field a source does not say is empty, never made up.
- Two sources naming one row are one row: a node's own collection wins, then the families' registries, then the imports; a later source fills what the first left empty.
- A platform a VM or container names that no source registered is a row of its own, not connected.

## The store

- The store is the `invt/` directory of the estate store: the shared filesystem every node mounts at the same path (on ao01–ao03 CephFS, `$AO_DATA/cephfs/estate`).
- The setting `invt.estate.store` names it; empty = the estate's store (`AO_ESTATE_STORE`, else `$AO_DATA/cephfs/estate` where it is there), else this node alone (`$AO_DATA/invt`).
- invt never makes the estate store's directory: a node whose shared filesystem is not mounted says so (INVT1001E) instead of starting an inventory of its own.

| File | What | Written by |
|---|---|---|
| `invt/collected/<node>.yaml` | one node's collection: platforms, VMs, containers, security state | `collect node` on that node — each node its own file |
| `invt/imports/<name>.yaml` | one import | `import findings` |
| `invt/platforms.yaml` | the registered platforms | the families (vvft, vcft) |

- Every write is a whole file renamed into place: a reader never sees half a file, two nodes never write the same one.
- Read beside it, never written by invt: vvft's `vvft/platforms.yaml` and the node records `nodes/<node>.yaml`, vcft's `vcft/platforms.yaml`.

## The collectors

| Collector | Reads | Setting |
|---|---|---|
| libvirt | `virsh -c <uri> list --all --name`, `domstate`, `dumpxml` | `invt.collect.libvirt`, `invt.collect.libvirt-uri` |
| Podman, rootless | `podman ps --all --format json` as the account | `invt.collect.podman` |
| Podman, rootful | `sudo -n <podman> ps --all --format json` (the node's read-only sudoers rule `/etc/sudoers.d/ao-vcft-podman-ro`) or the rootful socket | `invt.collect.system-podman` |
| security | the sudoers (the files, else `sudo -n` the node's read helper), `ss -Htlnu`, `firewall-cmd` queries | `invt.collect.security`, `invt.collect.sudoers-helper` |

- Every collector is on by default and can be switched off.
- A VM's labels are vvft's labels in the domain's `<metadata>` (namespace `https://aomation.de/ns/vvft/1`): they stay with the VM.
- A collector that cannot read makes its platform `unreached` with the tool's reason.
- A listing on a node not collected yet reads that node now, without storing it.
- Every node collects itself every 5 minutes: the card `collect` carries the schedule `invt-collect`, fired by each node's workflow engine as its service account ([`schedules.md`](schedules.md)).
- Every listing says each node's collection age (`collected`); a collection older than 3 × invt.collect.interval is stale: its node's rows carry `stale: true` and the listing says it (INVT1015W).

## The imports

| Format | The document | What becomes a row |
|---|---|---|
| `invt` | `platforms`, `vms`, `containers` in invt's own shape | each as it is |
| `disc` | disc's asset records (`assets`, `relationships`) or a list of assets | a hypervisor, cluster, engine, or a host something is `hosted_on` → a platform; a virtual machine or cloud instance → a VM; a container or pod → a container |
| `vvft` | `aoex vvft list vms --json`, `list platforms --json` | its VMs and platforms |
| `vcft` | `aoex vcft list containers --json`, `list platforms --json` | its containers and engines |

- `auto` names the format from the document.
- An imported platform is not connected until a node's collector, vvft or vcft reaches it.
- A disc asset's tags `key=value` become labels (`class=service`).

## The classes

| Class | What | Its rules |
|---|---|---|
| `lab` | a user's lab VM or container | an owner (`lab=<owner>`) |
| `test` | a provider test lab | an owner |
| `service` | what AO delivers or runs for the estate | only on the nodes `invt.class.service.nodes` allows (`!ao02`: never on the public front door); the service VMs spread over the nodes (`invt.class.service.spread`); each service placed on a second node (rule `single-node`) |
| `infra` | AO's own infrastructure: Ceph, the login cluster, Pomerium, RustFS | read only: its rows offer no act (`invt.class.infra.acts`) |

- A row's class: its label `class=`, else its platform's, else `lab` for a lab row, else (a container) the class its name or image is recognised as (`invt.class.<class>.match`), else none.
- `class=none` on a row says it has none.
- A lab row: `lab=<owner>` on the row or its platform, `env=lab` with `owner=`, a user's own rootless Podman.
- `check classes` names every row that breaks its class's rules, each finding a WARN or a FAIL.

| Rule | Finding | Severity |
|---|---|---|
| `owner` | a lab or test row without an owner | WARN |
| `nodes` | a service row on a node `invt.class.service.nodes` does not allow | WARN |
| `spread` | every service VM of the estate on one node | WARN |
| `single-node` | a service with no placement on another node | WARN; FAIL on a node of `invt.class.service.single-node-fail` (`ao02`) |
| `read-only` | an infra container that offers acts | WARN |

- A service's placements are its VMs labelled with the same `service=<name>` (vvft's labels, a disc tag, an import); a VM without the label is a service of its own, so a lone service VM is a `single-node` finding until a second placement on another node carries the same label.
- A VM whose node is not known (an import without it) is no placement finding.
- `invt.class.service.spread any` switches off `spread` and `single-node`.

## The actions

- Each row lists what the installed families offer for it: `family`, `command` (the family's command and card), `params` (the card's variables the row fills), `ask` (the musts the row cannot fill), `read`, `line`.
- A family not installed is one entry `{family, needs: true, hint: "aoex install <family>"}`.
- The installed families are the fleet's: `ao` and every family subtree under `$AO_HOME`.
- The commands run as the family's own (`aoex <family> …`, the GUI's run of the family's card): rights, four eyes and the dry run are the family's.

| Row | Family | Commands |
|---|---|---|
| VM | vvft | show vm; start vm or restart, stop vm, open console; create snapshot |
| VM | vvft with prot | backup vm |
| container | vcft | show container, logs container; start container or restart, stop container |
| platform | vvft or vcft | show platform (vcft: show engine), verify platform; not connected: add platform |
| platform, not connected | disc | discover (kind virt or ctr) |
| security | cert | show expiry; renew certificate when one expires |
| security, node | safe | list secrets; move secrets (dry run) when a secret is a value |
| security, node | idnt | show assurance |
| security, node | user | check break-glass |

- An infra row offers reads only; with `invt.class.infra.acts restart` it offers start and restart too.

## In the GUI

- Estate › Inventory opens VMs, Containers and Security; a click on one opens that one (op/fgui: the route `GET /api/v1/invt/<table>` runs `aoex invt list <table> --json`, `GET /api/v1/invt/findings` runs `aoex invt check classes --json`).
- Each table says every node's collection age: `collected: ao01 2m ago · ao02 20m ago (stale)`; the rows of a stale node are greyed, their title says the age and the schedule to look at.
- The class findings show above the VMs and the containers, the FAILs first: FAIL red, WARN amber; a row with a finding is marked on its left edge by its worst severity.
- Each row's buttons run the installed families' commands as their cards (rights, four eyes and the dry run the family's).

## The families' registries on the inventory

invt reads vvft's and vcft's registries as they stand; the families move onto the inventory field by field.

### vvft

| vvft today | invt |
|---|---|
| `vvft/platforms.yaml` `platforms[]`: `uri`, `name`, `cluster`, `labels`, `added`, `by`, `reach`, `credentials` | `invt/platforms.yaml` `platforms[]`: the same fields, `kind: vm`, `type` from the URI |
| a node's own libvirt (`auto`, never written) | the node's collection: `libvirt+node://<node>/system` |
| `nodes/<node>.yaml`: `node`, `api`, `libvirt`, `seen`, `by` | the estate's node records, read as they are; invt's node row: `node`, `api`, `collected` |
| `list vms` rows: `uri`, `name`, `platform`, `state`, `uuid`, `cpus`, `memory_mib`, `labels` | VM rows: the same fields |
| `list vms` rows: `host`, `cluster`, `id`, `title`, `owner` (`ao.owner`) | not held: read from the platform row (`cluster`) and the labels (`ao.owner`) |
| `node`, `platform_name`, `class`, `lab`, `lab_owner` | derived the same way by invt |
| the VM's labels in the domain's metadata | read by the libvirt collector; they stay in the domain |
| `vvft.estate.store`, `AO_ESTATE_STORE` | `invt.estate.store`, the same resolution |
| `vvft.class.<class>.nodes`, `.spread` | `invt.class.service.nodes`, `invt.class.service.spread` |
| `vvft.class.<class>.caps`, `.protect`, `.reset`, `.move` | stay vvft's: the gates of its own acts |
| `check`'s class findings | `invt check classes` |
| `import platforms` | `invt import findings --format vvft` |
| `vvft/credentials/<host>_<port>.env` | stays vvft's (or safe's); the platform row names it by reference |

### vcft

| vcft today | invt |
|---|---|
| `vcft/platforms.yaml` `engines[]`: `uri`, `name`, `labels`, `added`, `by`, `reach` | `invt/platforms.yaml` `platforms[]`: the same fields, `kind: container`, `type` from the URI |
| the engine's type (oci, orchestrator, system, hpc, sandboxed, wasm, non-linux) | not held yet: a field of the platform row |
| a node's own Podman (`podman+node://<node>/system`, `/user?account=<a>`) | the node's collection, the same URIs |
| `list containers` rows: `engine`, `name`, `image`, `state`, `ports`, `labels`, `node`, `pod`, `id` | container rows: `platform`, `name`, `image`, `state`, `ports`, `labels`, `node`, `pod`, `id` |
| `list containers` rows: `container`, `workload`, `digest`, `uptime_s`, `cpus`, `memory_bytes`, `cpu_percent`, `mem_bytes`, `restart_count`, `reached_by` | not held: the live state of a container stays vcft's |
| `class`, `lab`, `lab_owner`, `acts` | derived the same way by invt |
| `vcft.class.<class>.match` | `invt.class.<class>.match` |
| `vcft.class.<class>.acts` | `invt.class.infra.acts` |
| `vcft.estate.system-podman` (socket, sudo) | `invt.collect.system-podman` (sudo, socket, off) |
| `import platforms` | `invt import findings --format vcft` |
