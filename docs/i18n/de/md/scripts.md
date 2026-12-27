---
kind: reference
topic: scripts
translated_from: {source: md/scripts.md, sha256: 8242ec9e25852bb6f7ca502527aaee9ed7eb7cc67b02627ffdd06296c1090457, lang: de}
---

# ESTM-Skripte

*Der Shell-Einstiegspunkt der Inventarfamilie und die Shell-Formen ihrer Karten. Die Kommandos selbst stehen in [`commands.md`](commands.md).*

## Der Einstiegspunkt

- `scripts/aoex.sh` gibt jedes Kommando an den Treiber der Flotte weiter: [der Einstiegspunkt](../../../ao/docs/md/scripts.md#the-entry-point).

```sh
aoex sdlc run test --family estm          # the shell scenario suite
aoex sdlc run example --family estm --name estate-tables
```

## Die Shell-Formen der Karten

- `scripts/wf/atomic/<command>.sh` — eine eigenständige Shell-Form je Karte von `specs/run/wf/atomic/` (26 davon), und `scripts/wf/base/collect.sh` für die Karte `specs/run/wf/base/collect.yaml`, `scripts/wf/base/report.sh` für die Karte `specs/run/wf/base/report.yaml`: das kompilierte Kommando als reine Shell, für einen Host ohne die Workflow-Engine.
- Wie die Shell-Formen gemacht und ausgeführt werden: [die Shell-Formen der Karten](../../../ao/docs/md/scripts.md#the-shell-forms-of-the-cards-in-every-family).

| Skript | Karte |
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

## Der Lesehelfer des Knotens

- `specs/deploy/host/ao-invt-sudoers-read` — der root gehörende, nur lesende Helfer für die sudoers, den das Knoten-Kit als `/usr/local/libexec/ao-invt-sudoers-read` installiert (op/ao `fleet/nodes/install/invt-sudoers-ro.sh`); was er ausgibt: [`security.md`](security.md#sudo-through-the-read-helper).
- Von einem anderen Konto als root ausgeführt, liest er `AO_ESTM_SUDOERS_READ_MAIN` statt `/etc/sudoers` (das Szenario `sudoers-helper`); root ignoriert die Variable.

## Die Nachbauten der Szenarien

- `specs/test/cli/fixtures/standins/` — `virsh`, `podman`, `sudo`, `ss`, `firewall-cmd` beantworten die nur lesenden Aufrufe der Kollektoren aus `fixtures/estate/` und protokollieren jeden Aufruf; ein Aufruf, der kein Lesen ist, wird abgelehnt.
- `standins/ntfr-standin` — der Benachrichtiger (mit `AO_NOTIFY_BIN` genannt): jede Meldung eine Zeile in `$ESTM_NOTIFY_LOG`, beantwortet als an `log` zugestellt.
- `standins/kubectl` — die Lesezugriffe der Kubernetes-API (`get nodes|pods -o json`), beantwortet aus `fixtures/estate/kubernetes/`; eine kubeconfig namens `*down*` verbindet nicht; alles außer `get` wird abgelehnt.
- `standins/vvft-standin` — die Lesezugriffe von vvft (`list vms|hosts --platform <uri> --output json`), beantwortet aus `fixtures/estate/vvft/`; eine Plattform, deren Host `down` ist, wird nicht erreicht; alles außer `list` wird abgelehnt.

## Die aufgezeichneten Läufe

- Ein Kollektor ist erst nach einem aufgezeichneten Lauf gegen das echte Produkt live; jedes Skript unten macht diesen Lauf nur lesend und bewahrt auf, was es gelesen hat, die Erfassung, die Auflistungen und eine Zusammenfassung (PASS oder FAIL), in einem eigenen Verzeichnis, mit einem Wegwerf-Speicher — der Speicher des Bestands wird nie beschrieben.

| Skript | Was es aufzeichnet |
|---|---|
| `scripts/node-recorded-run.sh [<out dir>]` | der Knotenkollektor gegen das echte libvirt und Podman des Knotens, auf dem es läuft: `virsh list --all --name`, `podman ps --all` als das Konto und über die nur lesende sudo-Regel, `collect node` in einen Wegwerf-Speicher, die Plattformen, VMs, Container, Kapazität und Sicherheit, die es auflistet; PASS, wenn die Zeilen dem gleichen, was die Werkzeuge aufgelistet haben, jede erfasste Plattform verbunden ist, die Kapazität gemessen ist und der Knoten eine Sicherheitszeile hat; auf den Nachbauten bewiesen durch das Szenario `node-recorded-run` |
| `scripts/kubernetes-recorded-run.sh <name> <viewer-kubeconfig> [<out dir>]` | der Kubernetes-Kollektor gegen einen echten Cluster: `kubectl get nodes`, `get pods`, `collect node`, die Plattformen, Container und Kapazität, die er auflistet |
| `scripts/hypervisor-recorded-run.sh <platform uri> [<out dir>]` | der Hypervisor-Kollektor gegen ein echtes Proxmox VE, vSphere oder Nutanix, das im Bestand registriert ist: `list vms` und `list hosts` von vvft, `collect node` mit einer Kopie der Registry-Zeile, die Plattformen, VMs und Kapazität, die er auflistet |
