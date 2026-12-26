---
kind: design
topic: inventory
---

# The estate inventory

*What estm holds, where it keeps it, how it is filled, and how the action families stand on it. The commands: [`commands.md`](commands.md); the security table: [`security.md`](security.md).*

## What it is for

- The VM, container and security tables of an estate are estm's: they are there on every estate, with or without vvft and vcft.
- estm owns the one inventory of the estate; the action families keep no registry of their own beside it: vvft and vcft read and write their platforms through estm's library.
- The action families (vvft, vcft, prot, cert, safe, idpr, idra, usrm) add commands on its rows.
- estm is read only towards the estate: it reads and records, it never changes a platform, a VM or a container.

## The rows

| Row | Identity | What it carries |
|---|---|---|
| platform | its URI (`libvirt+node://ao01/system`, `podman+node://ao02/system`, `proxmox://pve9:8006/pve9`) | name, kind (vm, container), type (libvirt, podman, proxmox, vsphere, kubernetes, …), node, cluster, labels, reach, credentials by reference, added, by, state, reason, source, seen |
| node | its name | when it was last collected, its GUI daemon's address |
| VM | `<platform URI>/<name>` | platform, node, state, uuid, vCPU, memory, disks (target, device, source, format), labels, addresses (inside, a running libvirt VM's from its leases or the host's ARP table; a family's row's), source, seen |
| host beyond the own nodes | its URI (`proxmox://pve9:8006/pve9`) | name, platform, cluster, CPUs, memory, running VMs, maintenance, source, seen — an import of a family's hosts (`aoex vvft list hosts`) |
| container | `<engine URI>/<name>` | platform (its engine), node, id, image, state, published ports, pod, labels, source, seen |

- `source` says where a row comes from: `collect:<node>`, `import:<name>`, `vvft`, `vcft`, `registry`; `overlay` what an operator set on it (estm's overlay).
- A field a source does not say is empty, never made up.
- Two sources naming one row are one row: a node's own collection wins, then the families' registries, then the imports; a later source fills what the first left empty.
- A platform a VM or container names that no source registered is a row of its own, not connected.

## The store

- The store is the `estm/` directory of the estate store: the shared filesystem every node mounts at the same path (on ao01–ao03 CephFS, `$AO_DATA/cephfs/estate`).
- The setting `estm.estate.store` names it; empty = the estate's store (`AO_ESTATE_STORE`, else the store this node was written into — `$AO_DATA/estm/estate-store`, vvft's note `$AO_DATA/vvft/estate-store` beside it —, else `$AO_DATA/cephfs/estate` where it is there), else this node alone (`$AO_DATA/estm`).
- The old names `vvft.estate.store` (`AO_ESTATE_STORE` in `vvft.env`) and `vcft.estate.store` are read as `estm.estate.store` this release only (ESTM1018W); the next release reads only `estm.estate.store`.
- estm never makes the estate store's directory: a node whose shared filesystem is not mounted says so (ESTM1001E) instead of starting an inventory of its own.

| File | What | Written by |
|---|---|---|
| `estm/collected/<node>.yaml` | one node's collection: platforms, VMs, containers, capacity, security state | `collect node` on that node — each node its own file |
| `estm/imports/<name>.yaml` | one import | `import findings` |
| `estm/platforms.yaml` | THE ESTATE'S PLATFORM REGISTRY: the VM platforms (kind `vm`) and the container engines (kind `container`), and which families' old registries were imported (`imported`) | vvft and vcft through estm's library (`estm-lib`, module `registry`), `import registry` |
| `estm/history/<source>/<time>.yaml` | THE HISTORY: one record per write of a source (`collect-<node>`, `import-<name>`) that changed something — its changes with their fields before and after | `collect node`, `import findings` |
| `estm/queries.yaml` | the saved queries: name, expression, listing, description, by, at | `set query`, `delete query` (under the store's lock) |
| `estm/overlay.yaml` | THE OVERLAY: the owner and labels operators set on rows, by row URI, each with who and when | `set owner`, `set label` (under the store's lock) |
| `estm/platforms.yaml.lock` | held for one change of the registry (`flock`) — by vvft and vcft alike, on every node | the writer |
| `nodes/<node>.yaml` (in the estate store) | the estate's nodes: name, the address its GUI daemon answers its peers at, its libvirt (`system`: a VM platform by itself) | `aoex vvft add node` through estm's library (module `estate`) |

- Every write is a whole file renamed into place: a reader never sees half a file, two nodes never write the same one.
- Read beside it until imported, never written by estm: the registries the families kept before — vvft's `vvft/platforms.yaml`, vcft's `vcft/platforms.yaml` (a single node's under `$AO_HOME`: `vvft.platforms.file`, `vcft.engines.file`).

## The history

- Every collection and every import is compared with the part it replaces before it is written; its differences are one record in `estm/history/<source>/`.
- A change: a row appeared, vanished or changed; a changed row names its fields with their values before and after.
- The fields compared: a VM's state, node, platform, CPUs, memory, disks, labels, addresses, uuid; a container's state, node, platform, image, ports, pod, labels, id; a platform's state, reason, name, node, cluster, labels, kind, type; a node's security state (sudo, NOPASSWD ALL, listening ports, firewall, what it opens).
- When a row was seen (`seen`) is no change; a write without a change writes no record.
- Records older than `estm.history.keep` (default 90d) are deleted when their source writes its next one.
- A record that cannot be written is said (ESTM1027W); the collection or import itself stands.
- Read by `aoex estm list changes` and `show history`.

## The change events

- Each change a collection or import records is handed to the notifier, family ntfr (`aoex ntfr send`); its routes send it on — a webhook, a chat, a mail, a service desk. Nobody polls a listing.

| Event | Severity | When |
|---|---|---|
| `estm.row.appeared` | info | a VM, container or platform appeared |
| `estm.row.vanished` | warning | a VM, container or platform is no longer in its source |
| `estm.row.changed` | info | its state, node, class, owner or another field changed |
| `estm.security.changed` | warning | a node's sudo, NOPASSWD ALL, listening ports or firewall changed |
| `estm.rows.changed` | info | more changes in one write than estm.events.max (20): one notice that counts them |

- Each notice carries the labels `row` and `source` and the fields `kind`, `node`, `change`, `fields` (before → after), `at`.
- A source's first write raises nothing: every row would be new.
- The routes: `$AO_HOME/config/estm/notify.toml` over the central file; an example in `specs/example/ntfr/notify.toml`.
- Raising never fails the collection or import; what was sent where, or why not, is said (ESTM1030I); ntfr not installed: nothing sent, the history kept.
- `estm.events.enabled false`: none raised.

## The overlay

- An operator's owner and labels (custom fields) on a VM or container row, set by `aoex estm set owner` and `set label`, kept in `estm/overlay.yaml`.
- The overlay wins over a collected label of the same name; where it says nothing the collected label shows.
- Its owner is the row's `owner` and the label `owner`; its labels count for the classes like collected ones.
- Each row says what the overlay set (`overlay`: owner, label names, by, at).
- estm stays read only towards the estate: the overlay is estm's own file, never the VM's metadata or the container's labels.
- A row the overlay names that no source holds any more is not listed; its entry stays until it is taken away.

## The collectors

| Collector | Reads | Setting |
|---|---|---|
| libvirt | `virsh -c <uri> list --all --name`, `domstate`, `dumpxml` | `estm.collect.libvirt`, `estm.collect.libvirt-uri` |
| Podman, rootless | `podman ps --all --format json` as the account | `estm.collect.podman` |
| Podman, rootful | `sudo -n <podman> ps --all --format json` (the node's read-only sudoers rule `/etc/sudoers.d/ao-vcft-podman-ro`) or the rootful socket | `estm.collect.system-podman` |
| capacity | `/proc` (CPUs, load, memory), `virsh pool-list`, `pool-info`, `df` of the containers' storage | with libvirt's and Podman's settings |
| hypervisor managers | the registered VM platforms beyond the own nodes (Proxmox VE, vSphere, Nutanix, a remote libvirt) through vvft's reads `aoex vvft list vms` and `list hosts --platform <uri> --output json`: their VMs rows of this node's collection, their hosts in `list capacity` | `estm.collect.hypervisors` (`off` by default, `reach`, `all`), `estm.collect.vvft-program` |
| Kubernetes | `kubectl --kubeconfig <viewer> get nodes` and `get pods --all-namespaces -o json` per cluster: the cluster a platform `kubernetes://<name>`, its nodes hosts, its pods container rows | `estm.collect.kubernetes` (off: none named), `estm.collect.kubectl` |
| security | the sudoers (the files, else the node's read helper's published answer), `ss -Htlnu`, `firewall-cmd` queries | `estm.collect.security`, `estm.collect.sudoers-helper`, `estm.collect.readings` |

- The node's own collectors (libvirt, Podman, capacity, security) are on by default and can be switched off; the hypervisor managers are off by default (`estm.collect.hypervisors`), the Kubernetes collector reads only the clusters `estm.collect.kubernetes` names.
- A Kubernetes cluster is read only through its API with a viewer account's kubeconfig (get and list on nodes and pods); a pod is a container row `kubernetes://<cluster>/<namespace>/<pod>` with its namespace (`pod`), its labels, the label `kubernetes.node`, its first image (all of them in `images`), its ports and its phase; a pod of kube-system, kube-public or kube-node-lease is class infra unless it says its class; a cluster node is a host beyond the own nodes in `list capacity` (its CPUs, memory, running pods; cordoned or not ready = maintenance).
- A hypervisor manager is read through vvft's providers with the credentials the registry names by reference; estm holds none. A platform read this way is connected by the node's collector; one vvft does not reach is `unreached` with vvft's reason. Before it is read (`off`), its rows come by an import of vvft's export.
- A VM's labels are vvft's labels in the domain's `<metadata>` (namespace `https://aomation.de/ns/vvft/1`): they stay with the VM.
- A collector that cannot read makes its platform `unreached` with the tool's reason.
- A listing on a node not collected yet reads that node now, without storing it.
- Every node collects itself every 5 minutes: the card `collect` carries the schedule `estm-collect`, fired by each node's workflow engine as its service account ([`schedules.md`](schedules.md)).
- Every listing says each node's collection age (`collected`); a collection older than 3 × estm.collect.interval is stale: its node's rows carry `stale: true` and the listing says it (ESTM1015W).

## The imports

| Format | The document | What becomes a row |
|---|---|---|
| `estm` | `platforms`, `vms`, `containers`, `resources` in estm's own shape | each as it is |
| `disc` | disc's asset records (`assets`, `relationships`) or a list of assets | a hypervisor, cluster, engine, or a host something is `hosted_on` → a platform; a virtual machine or cloud instance → a VM; a container or pod → a container |
| `vvft` | `aoex vvft list vms --output json`, `list platforms --output json`, `list hosts --output json` | its VMs (with their address), its platforms, and its platforms' hosts — the hosts beyond the own nodes `list capacity` shows |
| `vcft` | `aoex vcft list containers --output json`, `list platforms --output json` | its containers and engines |
| `csv` | a header and one VM or container per line (`--columns field=Header,…`) | each line a VM (kind `vm`, the default) or a container; its platform a name (`csv://<import>/<name>`) or a URI; every other column a label |
| `netbox` | NetBox's virtual machines: its REST answer or its CSV export | each a VM of its cluster `netbox://<import>/<cluster>`; tenant → owner, role and site → labels, tags `key=value` → labels, custom fields → `cf-<name>` |
| `secm` | secm's kept reading of a cloud account (`secm/clouds/<account>.yaml`) | the account → a platform of kind `cloud` (`<provider>://<account>`); its identities, policies, buckets, security groups and trails → cloud resources (names, ids, regions) |

- `auto` names the format from the document.
- An imported platform is not connected until a node's collector, vvft or vcft reaches it.
- A disc asset's tags `key=value` become labels (`class=service`).

## The classes

| Class | What | Its rules |
|---|---|---|
| `lab` | a user's lab VM or container | an owner (`lab=<owner>`); only on the nodes `estm.class.lab.nodes` allows |
| `test` | a provider test lab | an owner; only on the nodes `estm.class.test.nodes` allows |
| `service` | what AO delivers or runs for the estate | only on the nodes `estm.class.service.nodes` allows (`!ao02`: never on the public front door); the service VMs spread over the nodes (`estm.class.service.spread`); each service placed on a second node (rule `single-node`) |
| `infra` | AO's own infrastructure: Ceph, the login cluster, Pomerium, RustFS | read only: its rows offer no act (`estm.class.infra.acts`) |

- A row's class: its label `class=`, else its platform's, else `lab` for a lab row, else (a container) the class its name or image is recognised as (`estm.class.<class>.match`), else none.
- `class=none` on a row says it has none.
- A lab row: `lab=<owner>` on the row or its platform, `env=lab` with `owner=`, a user's own rootless Podman.
- `check classes` names every row that breaks its class's rules, each finding a WARN or a FAIL.
- THE CLASSES ARE THE ESTATE'S, ONE SET: vvft places and gates VMs by them (`estm.class.<class>.nodes`, `.spread`), vcft gates containers by them (`estm.class.<class>.acts`, `.match`, `.nodes`); vvft's own gates `vvft.class.<class>.caps`, `.protect`, `.reset`, `.move` stay vvft's.

| Rule | Finding | Severity |
|---|---|---|
| `owner` | a lab or test row without an owner | WARN |
| `nodes` | a row on a node its class may not run on (`estm.class.<class>.nodes`) | WARN |
| `spread` | every VM of a class that spreads (`estm.class.<class>.spread nodes`; service by default) on one node | WARN |
| `single-node` | a service with no placement on another node | WARN; FAIL on a node of `estm.class.service.single-node-fail` (`ao02`) |
| `read-only` | an infra container that offers acts | WARN |

- A service's placements are its VMs labelled with the same `service=<name>` (vvft's labels, a disc tag, an import); a VM without the label is a service of its own, so a lone service VM is a `single-node` finding until a second placement on another node carries the same label.
- A VM whose node is not known (an import without it) is no placement finding.
- `estm.class.service.spread any` switches off `spread` and `single-node`.

## The declared rules

- Beside the five built-in class rules, an operator declares rules, placements and expected rows in `$AO_HOME/config/estm/rules.yaml` (estm.rules.file); `check classes` holds the rows to them, `list rules` lists them.

```yaml
rules:
  - name: service-owner
    kind: vm                 # vm | container | any
    when: class=service      # which rows (a --where expression; empty = all)
    require: owner!=         # what each must hold
    severity: fail           # warn | fail
    finding: a service VM without an owner
placements:
  - service: shop            # the rows labelled service=shop
    kind: vm
    min: 2                   # at least 2 running
    nodes: 2                 # on at least 2 nodes
    never: [ao02]            # never on the public front door
    severity: fail
expect:
  - row: mail01              # declared: it must be there
    state: running
    node: ao03
    severity: fail
```

- The intended state against the collected one: a placement that runs less than declared, on fewer nodes or in a place it may not be, an expected row missing, in another state or on another node is a finding (drift).
- Each finding carries its rule `declared:<name>`, `placement:<service>` or `expect:<row>` and its severity, WARN or FAIL, like a built-in one.

## The actions

- Each row lists what the installed families offer for it: `family`, `command` (the family's command and card), `params` (the card's variables the row fills), `ask` (the musts the row cannot fill), `read`, `line`.
- A family not installed is one entry `{family, needs: true, hint: "aoex install --family <family>"}`.
- The installed families are the fleet's one rule: `ao` and every family whose install stamp `$AO_HOME/<family>/.install-stamp` exists (nothing installed: a development estate, every family counts).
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
| security, node | idpr | show assurance |
| security, node | usrm | check break-glass |

- An infra row offers reads only; with `estm.class.infra.acts restart` it offers start and restart too.

## The coverage

- `aoex estm list coverage`: per VM and container whether prot backs it up, moni watches it, cert has a certificate for it and it has an owner.
- A missing aspect is a finding with the command that closes it; a family not installed is `unknown — needs <family>`, never covered and never missing.
- It reads the families' own files on this node (prot's policies, moni's estate, cert's inventory) and changes nothing.

## The cloud resources

- A cloud account's resources are rows of the inventory beside the VMs and containers: `aoex estm list resources`.
- estm reads no cloud itself: secm reads the account, read only, and keeps its reading; `aoex estm import findings --format secm` takes the reading in — the account as a platform of kind `cloud`, its identities, policies, buckets, security groups and trails as resources with their type, id, account and region.
- Only names, ids and regions are taken; the judging of a resource stays secm's.
- The reading's shape is secm's (`secm/clouds/<account>.yaml`); the scenario `cloud-resources` runs on a fixture in that shape, and the row is live after a recorded run with a real account's reading.

## The relations

- `aoex estm list relations`: what runs on what, who owns it, which service, lab and pod it belongs to, which image and storage it uses — one row per relation.
- Every relation is read from a field a row already has (`platform`, `node`, `cluster`, the owner, the label `service`, the lab, `pod`, `image`, the disks' sources); estm stores no relation of its own.
- `--row` asks from one object — everything on a node, every member of a service, everything an account owns — and `--depth` follows the relations further: what shares a node or a service with a VM.
- The relation rows take `--where`, saved queries and CSV like every listing.
- A table to query, not a graph view: the CMDB's typed relationships and their view are icsf's.

## The organisation scope

- With `estm.scope.listings organisation` (default `off`) the listings are a view per organisation: an account sees the rows of its organisation — usrm's organisation of the account, the lab scope per organisation.
- A row belongs to the organisation its label `organisation=` names, else to its owner (a lab's, a label's, the overlay's) and the owner's organisation.
- Infra rows and the node tables (platforms, capacity, security) are the estate's: only its accounts (`estm.scope.estate-accounts`, default `aoadm,root`) see them.
- `list changes` shows the changes of the rows the account sees now; `check classes` and `list coverage` judge the rows it sees.
- `list relations` shows the relations of the rows the account sees; the platforms' own relations are the estate's accounts'.
- What was left out is said once (ESTM1036I).
- A view, not a wall: who reads the store's files reads every row, and the commands on a row stay gated by the families' rights.
- The GUI's tables run the listings as the GUI daemon's account; they are scoped when the daemon names the signed-in account to the command (a guip change, not built here).

## The reports

- A saved query's rows as CSV, kept in the store's `estm/reports/<query>/<time>.csv` and announced through ntfr (`estm.report`): `aoex estm send report --query <name>`, by hand or daily on the schedule `estm-report` ([`commands.md`](commands.md#send-report)).
- The newest `estm.report.keep` reports of each query are kept; the rest are removed when a new one is written.

## In the GUI

- Estate › Inventory opens VMs, Containers and Security; a click on one opens that one (op/guip: the route `GET /api/v1/estm/<table>` runs `aoex estm list <table> --output json`, `GET /api/v1/estm/findings` runs `aoex estm check classes --output json`).
- Each table says every node's collection age: `collected: ao01 2m ago · ao02 20m ago (stale)`; the rows of a stale node are greyed, their title says the age and the schedule to look at.
- The class findings show above the VMs and the containers, the FAILs first: FAIL red, WARN amber; a row with a finding is marked on its left edge by its worst severity.
- Each row's buttons run the installed families' commands as their cards (rights, four eyes and the dry run the family's).

## The families' registries on the inventory

vvft and vcft keep no registry of their own: their platforms are the estate registry's rows, read and written through estm's library (`estm-lib`); the dependency runs vvft → estm and vcft → estm, never back. One estate inventory, no two truths.

| What | Where | Written by |
|---|---|---|
| vvft's VM platforms | `estm/platforms.yaml`, rows of kind `vm`: `uri`, `name`, `cluster`, `labels` (`class`, `lab`), `added`, `by`, `reach`, `credentials` (by reference), `type` from the URI | `aoex vvft add platform`, `update platform`, `remove platform`, `import platforms` |
| vcft's container engines | `estm/platforms.yaml`, rows of kind `container`: `uri`, `name`, `labels`, `added`, `by`, `reach`, `type` from the URI, `engine` (oci · orchestrator · system · hpc · sandboxed · wasm · non-linux) | `aoex vcft add platform`, `add engine`, `remove platform`, `import platforms` |
| the estate's nodes | `nodes/<node>.yaml`: `node`, `api`, `libvirt`, `seen`, `by` | `aoex vvft add node`, `remove node` |
| a node's own libvirt, its own Podman | a platform by itself (`libvirt+node://<node>/system`, `podman+node://<node>/system`), never written | — |
| the platforms' credentials | `vvft/credentials/`, `vcft/credentials/` (0600), or safe; the row names them by reference | vvft, vcft |
| the live state (power, uptime, CPU and memory use, workloads) | not held: vvft and vcft read it from the platforms | — |

- A change is read, changed and written whole while the registry is held (`estm/platforms.yaml.lock`): two changes at once, on two nodes or by vvft and vcft, never lose one another; each family writes only its kind.
- The library's write API: `Store::hold`, `platforms_of(kind)`, `put_platforms(kind, rows, by)`, `add_platform`, `update_platform`, `remove_platform` (`added` and `by` kept when a row is replaced), `estate::write_node`, `estate::remove_node`.

### The families' old registries

- `aoex estm import registry --from vvft|vcft` takes over a registry a family kept before: the estate store's `vvft/platforms.yaml` or `vcft/platforms.yaml`, a single node's `$AO_HOME/config/vvft/platforms.yaml` or `$AO_HOME/config/vcft/engines.yaml` (`--file` names another).
- Every platform not in the registry yet is added; one there already stays as the registry has it (ESTM1021W when its values differ); the import is noted in the registry (`imported.<family>`: when, by whom, from which file, how many).
- A second run adds nothing: the import is idempotent.
- `--dry-run` reads and says what it would add, writes nothing and takes no lock.
- Until the import, the old registry is read as it stands (vvft says VVFT1085W, vcft VCFT1094W); the family's first change carries every row over and notes it (`how: first change`).
- The old file is never written or deleted by estm; remove it once `import registry --dry-run` adds nothing and the family's `list platforms` names what it named before.

### The old setting names

| Old name (read this release only, ESTM1018W / VVFT1084W / VCFT1093W) | estm's setting |
|---|---|
| `vvft.estate.store` (`AO_ESTATE_STORE` in `vvft.env`), `vcft.estate.store` | `estm.estate.store` |
| `vvft.class.<class>.nodes`, `vcft.class.<class>.nodes` | `estm.class.<class>.nodes` |
| `vvft.class.<class>.spread` | `estm.class.<class>.spread` |
| `vcft.class.<class>.acts` | `estm.class.<class>.acts` |
| `vcft.class.<class>.match` | `estm.class.<class>.match` |
| `vcft.estate.system-podman` (socket · sudo) | `estm.collect.system-podman` (sudo · socket · off; default sudo) |

- An old name is read where estm's setting is not set (neither in the environment nor in `estm.env`): from the environment or the family's env file; vvft's before vcft's; a second old name with another value is named, not read.
- The next release reads only the estm names: the old keys leave vvft's and vcft's catalogues then (`vvft.platforms.file`, `vcft.engines.file` with them).
