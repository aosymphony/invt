---
kind: reference
topic: schedules
---

# INVT schedules

*When the inventory's commands run. INVT ships one schedule, `invt-collect`, for its collector; every other command runs when you call it or when you schedule it, with the workflow engine's schedules, calendars and triggers ([`wfen/docs/md/schedules.md`](../../../wfen/docs/md/schedules.md)).*

## The shipped schedule

| Schedule | Calendar | What it fires | File |
|---|---|---|---|
| `invt-collect` | `every 5m` | `aoex invt collect node` — this node's libvirt, Podman and security state into the inventory's store | `specs/run/schedules/invt-collect.yaml` |

- The schedule says only *when*; the card `collect` (`specs/run/wf/base/collect.yaml`) carries it as its own schedule (`scheduled: {schedule: invt-collect, parameters: {subcommand: node}, enabled: true, activate: true}`).
- Every node's workflow engine (`ao-wfen`) fires it on that node, as the engine's service account (`aoadm` on the nodes): every node collects itself and writes its own file `invt/collected/<node>.yaml`.
- `activate: true`: the engine switches it on in the live schedule map once after the install.
- The engine never stacks a run of `collect` on one still queued or running.
- `aoex wfen schedule map disable invt.collect@invt-collect --space live` switches it off on that node; `enabled: false` in the card's block switches it off everywhere.
- The shipped file is read-only; a schedule of the same name defined with `aoex wfen schedule define` (stored under `$AO_DATA/wfen/schedules`) takes its place.

```sh
aoex wfen schedule list                           # invt-collect  every 5m  … invt collect @ invt-collect
aoex wfen schedule run --schedule invt-collect    # fire it now
```

## The interval and the age

- `invt.collect.interval` (default `5m`) is the interval the tables judge a collection by: older than 3 × it (15 minutes) is stale — the node's rows are marked, the listing says it (INVT1015W), the GUI's Inventory window shows each node's age.
- A different cadence is both: the schedule (`aoex wfen schedule define invt-collect --calendar 'every 10m'`) and the setting (`aoex cfgs set key --key invt.collect.interval --value 10m`).

## Why the workflow engine and not a systemd timer

- A periodic collector of the fleet is a card with its own schedule (obsv's `collect` every 5 minutes, icsm's `measures` every 15): each fire is a run with its record, its messages and the workload engine's limits, visible under Runs and Schedules in the GUI, switched off in the schedule map.
- A timer would run outside the engine: no run record, no overrun handling, not in the schedule map.

## Scheduling another command

```sh
aoex wfen schedule map assign --family invt --command check.classes --schedule daily-0700
```

- The schedule map binds a card to a schedule object without storing a call ([the schedule map](../../../wfen/docs/md/schedules.md#the-schedule-map)).
