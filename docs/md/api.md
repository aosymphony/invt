---
kind: reference
topic: api
---

# The estm API

*The estate inventory's read surface for programs: the commands' JSON answers, and the GUI daemon's routes that run them. estm has no server of its own. The commands: [`commands.md`](commands.md); the rows: [`inventory.md`](inventory.md#the-rows).*

## The two ways in

| Way | For | Rights |
|---|---|---|
| `aoex estm <command> --output json` | a script or a card on a node of the estate | the account's rights on the command, as every family's |
| `GET /api/v1/estm/<table>` on the GUI daemon | a program over HTTPS | the daemon's sign-in (a bearer token); the names of the secrets need the `configure` permission |

- Both answer the same JSON: a route runs the command with `--output json` and returns it under `data`.
- Every answer is read only; the commands that change estm's own store (`set owner`, `set label`, `collect node`, `import`) are not routes: a program runs them as commands or as their cards (`POST /api/v1/exec`, rights, four eyes and the dry run of the command).

## The routes

| Route | The command it runs |
|---|---|
| `GET /api/v1/estm/vms` | `aoex estm list vms --output json` |
| `GET /api/v1/estm/containers` | `aoex estm list containers --output json` |
| `GET /api/v1/estm/platforms` | `aoex estm list platforms --output json` |
| `GET /api/v1/estm/capacity` | `aoex estm list capacity --output json` |
| `GET /api/v1/estm/security` | `aoex estm list security --output json` |
| `GET /api/v1/estm/findings` | `aoex estm check classes --output json` (exit 1 = findings, an answer) |

- The answer: `{estm: "answers", table, node, said, data}`; `said` = the command's messages (ESTM<NNNN><severity>), `data` = its JSON.
- estm not answering is an answer too: `{estm: "unreachable", table, node, error, said}`, never a 5xx.
- A table that is not one of these: 400 with the list.
- The security table without the `configure` permission: the secrets' names withheld, their count kept.

## The commands as an API

| Command | JSON answer | Filters |
|---|---|---|
| `list vms` | `{vms, unreached, not_collected, collected, interval_s, stale_after_s}` | `--node`, `--class`, `--owner`, `--platform`, `--state` |
| `list containers` | `{containers, unreached, not_collected, …}` | `--node`, `--class`, `--owner`, `--state` |
| `list workloads` | `{workloads, not_collected, …}` | `--text` (every word in the row) |
| `list platforms` | `{platforms, not_collected, …}` | `--kind` |
| `list capacity` | `{nodes, not_collected, …}` | `--node` |
| `list security` | `{rows, not_collected, …}` | `--kind`, `--node` |
| `list coverage` | `{rows, findings, missing, not_collected, …}` | `--kind`, `--node`, `--missing` |
| `list resources` | `{resources, count, unreached, not_collected, …}` | `--platform`, `--type`, `--region` |
| `list relations` | `{relations, count, not_collected, …}` | `--row`, `--relation`, `--depth` |
| `check classes` | `{findings, warn, fail, checked}` | — |
| `show vm --row R` | the VM's row with `coverage` and the freshness fields | the row by URI or unique name |
| `show container --row R` | the container's row with `coverage` and the freshness fields | the row by URI or unique name |

- Every listing carries `collected` (each node's collection age), `interval_s` and `stale_after_s`; a row of a stale node carries `stale: true`.
- A VM row's fields: `uri`, `name`, `kind`, `platform`, `platform_name`, `node`, `state`, `uuid`, `cpus`, `memory_mib`, `disks`, `addresses`, `labels`, `class`, `lab`, `lab_owner`, `owner`, `overlay`, `acts`, `source`, `seen`, `stale`, `actions`.
- A container row's fields: `uri`, `name`, `kind`, `platform`, `platform_name`, `node`, `id`, `image`, `state`, `ports`, `pod`, `labels`, `class`, `lab`, `lab_owner`, `owner`, `overlay`, `acts`, `read_only`, `source`, `seen`, `stale`, `actions`.
- A row is named by its URI everywhere: `<platform URI>/<name>` (`libvirt+node://ao01/system/web01`, `podman+node://ao02/system/ceph-mon-ao02`).
- Exit: 0 an answer; 1 class findings (`check classes`); 2 usage; 3 the store, a file, a value or a row does not hold.

## The reference of a row

- Every VM and container row carries `ref`: `estm:<row URI>` (`estm:libvirt+node://ao01/system/web01`).
- The families that point at a row keep the reference, never a copy of the row: the asset register asum, icsf's CMDB, asim's register audits.
- `aoex estm show vm --row estm:<URI>` and `show container --row estm:<URI>` resolve it; the library resolves it as `estm_lib::model::resolve_ref`.
- A reference to a row that is no longer in the inventory resolves to nothing (ESTM1023E, exit 3); `show history --row <URI>` says when it vanished.
- asum's side — taking the references in as asset records — is asum's.
