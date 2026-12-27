---
kind: reference
topic: schedules
---

# ESTM schedules

*When the inventory's commands run. ESTM ships two schedules, `estm-collect` for its collector and `estm-report` (switched off) for its report; every other command runs when you call it or when you schedule it, with the workflow engine's schedules, calendars and triggers ([`wfen/docs/md/schedules.md`](../../../wfen/docs/md/schedules.md)).*

## The shipped schedules

| Schedule | Calendar | What it fires | File |
|---|---|---|---|
| `estm-collect` | `every 5m` | `aoex estm collect node` — this node's libvirt, Podman and security state into the inventory's store | `specs/run/schedules/estm-collect.yaml` |
| `estm-report` | `daily 07:00` | `aoex estm send report --query <QUERY>` — a saved query's rows as a CSV report in the store, announced through ntfr; shipped switched off | `specs/run/schedules/estm-report.yaml` |

- The schedule says only *when*; the card `collect` (`specs/run/wf/base/collect.yaml`) carries it as its own schedule (`scheduled: {schedule: estm-collect, parameters: {subcommand: node}, enabled: true, activate: true}`).
- Every node's workflow engine (`ao-wfen`) fires it on that node, as the engine's service account (`aoadm` on the nodes): every node collects itself and writes its own file `estm/collected/<node>.yaml`.
- `activate: true`: the engine switches it on in the live schedule map once after the install.
- The engine never stacks a run of `collect` on one still queued or running.
- `aoex wfen schedule map disable estm.collect@estm-collect --space live` switches it off on that node; `enabled: false` in the card's block switches it off everywhere.
- The shipped file is read-only; a schedule of the same name defined with `aoex wfen define schedule` (stored under `$AO_DATA/wfen/schedules`) takes its place.

- The card `report` (`specs/run/wf/base/report.yaml`) carries `estm-report` with `enabled: false, activate: false`: a report needs a saved query; name it in the card's parameter `query` and switch it on with `aoex wfen schedule map enable estm.report@estm-report --space live`.

```sh
aoex wfen list schedules                           # estm-collect  every 5m  … estm collect @ estm-collect
aoex wfen run schedule --schedule estm-collect    # fire it now
```

## The interval and the age

- `estm.collect.interval` (default `5m`) is the interval the tables judge a collection by: older than 3 × it (15 minutes) is stale — the node's rows are marked, the listing says it (ESTM1015W), the GUI's Inventory window shows each node's age.
- A different cadence is both: the schedule (`aoex wfen define schedule --schedule estm-collect --calendar 'every 10m'`) and the setting (`aoex cfgs set key --key estm.collect.interval --value 10m`).

## Why the workflow engine and not a systemd timer

- A periodic collector of the fleet is a card with its own schedule (obsv's `collect` every 5 minutes, icsm's `measures` every 15): each fire is a run with its record, its messages and the workload engine's limits, visible under Runs and Schedules in the GUI, switched off in the schedule map.
- A timer would run outside the engine: no run record, no overrun handling, not in the schedule map.

## Scheduling another command

```sh
aoex wfen schedule map assign --family estm --command check.classes --schedule daily-0700
```

- The schedule map binds a card to a schedule object without storing a call ([the schedule map](../../../wfen/docs/md/schedules.md#the-schedule-map)).
