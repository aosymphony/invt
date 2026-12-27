---
kind: reference
topic: scripts
---

# ESTM scripts

*The shell entry point of the inventory family and the shell forms of its cards. The commands themselves are in [`commands.md`](commands.md).*

## The entry point

- `scripts/aoex.sh` delegates every command to the fleet driver: [the entry point](../../../ao/docs/md/scripts.md#the-entry-point).

```sh
aoex sdlc run test --family estm          # the shell scenario suite
aoex sdlc run example --family estm --name estate-tables
```

## The shell forms of the cards

- `scripts/wf/atomic/<command>.sh` — one standalone shell form per card of `specs/run/wf/atomic/` (26 of them), and `scripts/wf/base/collect.sh` for the card `specs/run/wf/base/collect.yaml`, `scripts/wf/base/report.sh` for the card `specs/run/wf/base/report.yaml`: the compiled command as plain shell, for a host without the workflow engine.
- How the shell forms are made and run: [the shell forms of the cards](../../../ao/docs/md/scripts.md#the-shell-forms-of-the-cards-in-every-family).

| Script | Card |
|---|---|
| `check.classes.sh` | `check classes` |
| `base/collect.sh` | `collect` (`SUBCOMMAND` `node`: `collect node`) |
| `delete.policy.sh` | `delete policy` |
| `delete.query.sh` | `delete query` |
| `get.policy.sh` | `get policy` |
| `import.findings.sh` | `import findings` |
| `import.registry.sh` | `import registry` |
| `list.capacity.sh` | `list capacity` |
| `list.changes.sh` | `list changes` |
| `list.containers.sh` | `list containers` |
| `list.coverage.sh` | `list coverage` |
| `list.platforms.sh` | `list platforms` |
| `list.queries.sh` | `list queries` |
| `list.relations.sh` | `list relations` |
| `list.resources.sh` | `list resources` |
| `list.rules.sh` | `list rules` |
| `list.security.sh` | `list security` |
| `list.vms.sh` | `list vms` |
| `list.workloads.sh` | `list workloads` |
| `base/report.sh` | `report` (`aoex estm send report`) |
| `send.report.sh` | `send report` |
| `set.label.sh` | `set label` |
| `set.owner.sh` | `set owner` |
| `set.policy.sh` | `set policy` |
| `set.query.sh` | `set query` |
| `show.container.sh` | `show container` |
| `show.history.sh` | `show history` |
| `show.vm.sh` | `show vm` |

## The node's read helper

- `specs/deploy/host/ao-invt-sudoers-read` — the root-owned read-only sudoers helper the node kit installs as `/usr/local/libexec/ao-invt-sudoers-read` (op/ao `fleet/nodes/install/invt-sudoers-ro.sh`); what it prints: [`security.md`](security.md#sudo-through-the-read-helper).
- Run by an account other than root it reads `AO_ESTM_SUDOERS_READ_MAIN` instead of `/etc/sudoers` (the scenario `sudoers-helper`); root ignores the variable.

## The stand-ins of the scenarios

- `specs/test/cli/fixtures/standins/` — `virsh`, `podman`, `sudo`, `ss`, `firewall-cmd` answering the collectors' read-only calls from `fixtures/estate/` and logging every call; a call that is not a read is refused.
- `standins/ntfr-standin` — the notifier (named by `AO_NOTIFY_BIN`): every notice one line in `$ESTM_NOTIFY_LOG`, answered as delivered to `log`.
- `standins/kubectl` — the Kubernetes API reads (`get nodes|pods -o json`) answered from `fixtures/estate/kubernetes/`; a kubeconfig named `*down*` does not connect; anything but `get` is refused.
- `standins/vvft-standin` — vvft's reads (`list vms|hosts --platform <uri> --output json`) answered from `fixtures/estate/vvft/`; a platform whose host is `down` is not reached; anything but `list` is refused.

## The recorded runs

- A collector is live only after a recorded run against the real product; each script below makes that run read only and keeps what it read, the collection, the listings and a summary (PASS or FAIL) in a directory of its own, with a scratch store — the estate's store is never written.

| Script | What it records |
|---|---|
| `scripts/node-recorded-run.sh [<out dir>]` | the node collector against the real libvirt and Podman of the node it runs on: `virsh list --all --name`, `podman ps --all` as the account and through the read-only sudo rule, `collect node` into a scratch store, the platforms, VMs, containers, capacity and security it lists; PASS when the rows equal what the tools listed, every collected platform is connected, the capacity is measured and the node has a security row; proven on the stand-ins by the scenario `node-recorded-run` |
| `scripts/kubernetes-recorded-run.sh <name> <viewer-kubeconfig> [<out dir>]` | the Kubernetes collector against a real cluster: `kubectl get nodes`, `get pods`, `collect node`, the platforms, containers and capacity it lists |
| `scripts/hypervisor-recorded-run.sh <platform uri> [<out dir>]` | the hypervisor collector against a real Proxmox VE, vSphere or Nutanix registered in the estate: vvft's `list vms` and `list hosts`, `collect node` with a copy of the registry row, the platforms, VMs and capacity it lists |
