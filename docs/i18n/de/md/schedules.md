---
kind: reference
topic: schedules
translated_from: {source: md/schedules.md, sha256: 35b27b563969e0a0f7231b9e6ea4ce29e0166db800e04588a25763d40512c933, lang: de}
---

# ESTM-Zeitpläne

*Wann die Kommandos des Inventars laufen. ESTM liefert zwei Zeitpläne aus, `estm-collect` für seinen Kollektor und `estm-report` (ausgeschaltet) für seinen Bericht; jedes andere Kommando läuft, wenn Sie es aufrufen oder einplanen, mit den Zeitplänen, Kalendern und Triggern der Workflow-Engine ([`wfen/docs/md/schedules.md`](../../../wfen/docs/md/schedules.md)).*

## Die mitgelieferten Zeitpläne

| Zeitplan | Kalender | Was er auslöst | Datei |
|---|---|---|---|
| `estm-collect` | `every 5m` | `aoex estm collect node` — den Zustand von libvirt, Podman und Sicherheit dieses Knotens in den Speicher des Inventars | `specs/run/schedules/estm-collect.yaml` |
| `estm-report` | `daily 07:00` | `aoex estm send report --query <QUERY>` — die Zeilen einer gespeicherten Abfrage als CSV-Bericht im Speicher, über ntfr angekündigt; ausgeschaltet ausgeliefert | `specs/run/schedules/estm-report.yaml` |

- Der Zeitplan sagt nur, *wann*; die Karte `collect` (`specs/run/wf/base/collect.yaml`) trägt ihn als ihren eigenen Zeitplan (`scheduled: {schedule: estm-collect, parameters: {subcommand: node}, enabled: true, activate: true}`).
- Die Workflow-Engine jedes Knotens (`ao-wfen`) löst ihn auf diesem Knoten aus, als Dienstkonto der Engine (`aoadm` auf den Knoten): Jeder Knoten erfasst sich selbst und schreibt seine eigene Datei `estm/collected/<node>.yaml`.
- `activate: true`: Die Engine schaltet ihn nach der Installation einmal in der Live-Zeitplantabelle ein.
- Die Engine stapelt nie einen Lauf von `collect` auf einen, der noch wartet oder läuft.
- `aoex wfen schedule map disable estm.collect@estm-collect --space live` schaltet ihn auf diesem Knoten aus; `enabled: false` im Block der Karte schaltet ihn überall aus.
- Die mitgelieferte Datei ist nur lesbar; ein mit `aoex wfen define schedule` definierter Zeitplan desselben Namens (gespeichert unter `$AO_DATA/wfen/schedules`) tritt an ihre Stelle.

- Die Karte `report` (`specs/run/wf/base/report.yaml`) trägt `estm-report` mit `enabled: false, activate: false`: Ein Bericht braucht eine gespeicherte Abfrage; nennen Sie sie im Parameter `query` der Karte und schalten Sie ihn mit `aoex wfen schedule map enable estm.report@estm-report --space live` ein.

```sh
aoex wfen list schedules                           # estm-collect  every 5m  … estm collect @ estm-collect
aoex wfen run schedule --schedule estm-collect    # fire it now
```

## Das Intervall und das Alter

- `estm.collect.interval` (Standard `5m`) ist das Intervall, an dem die Tabellen eine Erfassung messen: Älter als 3 × das Intervall (15 Minuten) ist veraltet — die Zeilen des Knotens werden markiert, die Auflistung sagt es (ESTM1015W), das Inventarfenster der GUI zeigt das Alter jedes Knotens.
- Ein anderer Takt ist beides: der Zeitplan (`aoex wfen define schedule --schedule estm-collect --calendar 'every 10m'`) und die Einstellung (`aoex cfgs set key --key estm.collect.interval --value 10m`).

## Warum die Workflow-Engine und kein systemd-Timer

- Ein periodischer Kollektor der Flotte ist eine Karte mit eigenem Zeitplan (`collect` von obsv alle 5 Minuten, `measures` von icsm alle 15): Jedes Auslösen ist ein Lauf mit seinem Datensatz, seinen Meldungen und den Grenzen der Workload-Engine, sichtbar unter Runs und Schedules in der GUI, ausschaltbar in der Zeitplantabelle.
- Ein Timer liefe außerhalb der Engine: kein Laufdatensatz, keine Behandlung von Überläufen, nicht in der Zeitplantabelle.

## Ein anderes Kommando einplanen

```sh
aoex wfen schedule map assign --family estm --command check.classes --schedule daily-0700
```

- Die Zeitplantabelle bindet eine Karte an ein Zeitplanobjekt, ohne einen Aufruf zu speichern ([die Zeitplantabelle](../../../wfen/docs/md/schedules.md#the-schedule-map)).
