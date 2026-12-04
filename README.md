# ao-invt — the estate inventory

**One answer to "what runs where" — even on an estate without vvft or vcft: the platforms, nodes, VMs and containers of the estate in one inventory, each with its class, owner and placement, its security state, and the commands the installed families offer on it.**

- One inventory for the estate, kept on the estate's shared plane: each node writes its own collection, an import its own file; every node reads the same tables.
- Read-only collectors on every node, each a setting (on by default): libvirt (domains, state, vCPU, memory, disks, vvft's labels), Podman rootless and rootful (the rootful one through the node's read-only sudoers rule), the node's security state (the sudoers through the node's root-owned read helper).
- Every node collects itself every 5 minutes (the card `collect` with its own schedule `invt-collect`, fired by the node's workflow engine); every table says each node's collection age, stale after 3 × invt.collect.interval.
- Outside platforms through imports: disc's findings and the families' exports (vvft, vcft); a platform nothing connects is a row "not connected — needs disc or vvft", never missing.
- The classes lab, test, service, infra, and their checks (WARN or FAIL): a service placed on a second node (alone on ao02 is a FAIL), never where the estate forbids it (`!ao02`); infra containers read only; a lab or test row has an owner.
- The security table: certificate expiry, secrets not in safe, accounts with sudo rights (NOPASSWD ALL flagged), listening ports against the firewall zone, four eyes and break-glass — read only.
- Every row offers the commands of the installed families (vvft, vcft, prot, cert, safe, idnt, iris, user) through their own `aoex <family> …` — rights, four eyes and the dry run unchanged; a family not installed is "needs <family>" with its install command.
- The design, the store and the families' registries on it: [docs/md/inventory.md](docs/md/inventory.md).

## What is here

| Crate | What it holds |
|---|---|
| `invt-lib` | the model (platforms, nodes, VMs, containers), the store, the collectors, the imports, the classes and their checks, the actions of the installed families, the security table, the settings |
| `aoex-invt` | `aoex invt list vms \| containers \| workloads \| capacity \| platforms \| security`, `check classes`, `collect node`, `import findings`, `import registry` |

> **substrate · platform** · kind model · surfaces: CLI (`aoex invt`), GUI (Estate › Inventory)

## Usage

```sh
aoex invt collect node
aoex invt list vms
aoex invt list containers --class infra
aoex invt list workloads --text nginx      # VMs and containers in one search
aoex invt list capacity                    # what is free on each node
aoex invt list platforms
aoex invt list security --kind node
aoex invt check classes
aoex invt import findings --file disc-dc1.json
aoex invt import registry --from vvft --dry-run
```

## Documentation

- [inventory.md](docs/md/inventory.md) — the model, the store, the collectors, the imports, the classes, the actions, the families' registries on the inventory
- [security.md](docs/md/security.md) — the security table: what each column reads and says
- [commands.md](docs/md/commands.md) — every command
- [configs.md](docs/md/configs.md) — the settings
- [schedules.md](docs/md/schedules.md) — the shipped schedule: every node collects itself every 5 minutes
- [scripts.md](docs/md/scripts.md) — the entry point, the shell forms of the cards, the node's read helper
- [tests.md](docs/md/tests.md) — the tests
