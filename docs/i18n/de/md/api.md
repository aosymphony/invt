---
kind: reference
topic: api
translated_from: {source: md/api.md, sha256: acc8decfec6ae8a4df7e8753d2caf9a4e722d8c919a9f73e66861d1c94e27adf, lang: de}
---

# Die API von estm

*Die Leseoberfläche des Bestandsinventars für Programme: die JSON-Antworten der Kommandos und die Routen des GUI-Daemons, die sie ausführen. estm hat keinen eigenen Server. Die Kommandos: [`commands.md`](commands.md); die Zeilen: [`inventory.md`](inventory.md#the-rows).*

## Die zwei Wege hinein

| Weg | Für | Rechte |
|---|---|---|
| `aoex estm <command> --output json` | ein Skript oder eine Karte auf einem Knoten des Bestands | die Rechte des Kontos auf das Kommando, wie bei jeder Familie |
| `GET /api/v1/estm/<table>` am GUI-Daemon | ein Programm über HTTPS | die Anmeldung des Daemons (ein Bearer-Token); die Namen der Secrets brauchen das Recht `configure` |

- Beide antworten mit demselben JSON: Eine Route führt das Kommando mit `--output json` aus und gibt es unter `data` zurück.
- Jede Antwort ist nur lesend; die Kommandos, die den eigenen Speicher von estm ändern (`set owner`, `set label`, `collect node`, `import`), sind keine Routen: Ein Programm führt sie als Kommandos oder als ihre Karten aus (`POST /api/v1/exec`, Rechte, Vier-Augen-Prinzip und der Probelauf des Kommandos).

## Die Routen

| Route | Das Kommando, das sie ausführt |
|---|---|
| `GET /api/v1/estm/vms` | `aoex estm list vms --output json` |
| `GET /api/v1/estm/containers` | `aoex estm list containers --output json` |
| `GET /api/v1/estm/platforms` | `aoex estm list platforms --output json` |
| `GET /api/v1/estm/capacity` | `aoex estm list capacity --output json` |
| `GET /api/v1/estm/security` | `aoex estm list security --output json` |
| `GET /api/v1/estm/findings` | `aoex estm check classes --output json` (Exit 1 = Befunde, eine Antwort) |

- Die Antwort: `{estm: "answers", table, node, said, data}`; `said` = die Meldungen des Kommandos (ESTM<NNNN><severity>), `data` = sein JSON.
- Dass estm nicht antwortet, ist auch eine Antwort: `{estm: "unreachable", table, node, error, said}`, nie ein 5xx.
- Eine Tabelle, die keine davon ist: 400 mit der Liste.
- Die Sicherheitstabelle ohne das Recht `configure`: die Namen der Secrets zurückgehalten, ihre Anzahl behalten.

## Die Kommandos als API

| Kommando | JSON-Antwort | Filter |
|---|---|---|
| `list vms` | `{vms, unreached, not_collected, collected, interval_s, stale_after_s}` | `--node`, `--class`, `--owner`, `--platform`, `--state` |
| `list containers` | `{containers, unreached, not_collected, …}` | `--node`, `--class`, `--owner`, `--state` |
| `list workloads` | `{workloads, not_collected, …}` | `--text` (jedes Wort in der Zeile) |
| `list platforms` | `{platforms, not_collected, …}` | `--kind` |
| `list capacity` | `{nodes, not_collected, …}` | `--node` |
| `list security` | `{rows, not_collected, …}` | `--kind`, `--node` |
| `list coverage` | `{rows, findings, missing, not_collected, …}` | `--kind`, `--node`, `--missing` |
| `list resources` | `{resources, count, unreached, not_collected, …}` | `--platform`, `--type`, `--region` |
| `list relations` | `{relations, count, not_collected, …}` | `--row`, `--relation`, `--depth` |
| `check classes` | `{findings, warn, fail, checked}` | — |
| `show vm --row R` | die Zeile der VM mit `coverage` und den Feldern zur Frische | die Zeile über ihre URI oder ihren eindeutigen Namen |
| `show container --row R` | die Zeile des Containers mit `coverage` und den Feldern zur Frische | die Zeile über ihre URI oder ihren eindeutigen Namen |

- Jede Auflistung trägt `collected` (das Alter der Erfassung jedes Knotens), `interval_s` und `stale_after_s`; eine Zeile eines veralteten Knotens trägt `stale: true`.
- Die Felder einer VM-Zeile: `uri`, `name`, `kind`, `platform`, `platform_name`, `node`, `state`, `uuid`, `cpus`, `memory_mib`, `disks`, `addresses`, `labels`, `class`, `lab`, `lab_owner`, `owner`, `overlay`, `acts`, `source`, `seen`, `stale`, `actions`.
- Die Felder einer Container-Zeile: `uri`, `name`, `kind`, `platform`, `platform_name`, `node`, `id`, `image`, `state`, `ports`, `pod`, `labels`, `class`, `lab`, `lab_owner`, `owner`, `overlay`, `acts`, `read_only`, `source`, `seen`, `stale`, `actions`.
- Eine Zeile wird überall mit ihrer URI genannt: `<platform URI>/<name>` (`libvirt+node://ao01/system/web01`, `podman+node://ao02/system/ceph-mon-ao02`).
- Exit: 0 eine Antwort; 1 Klassenbefunde (`check classes`); 2 Aufruf; 3 der Speicher, eine Datei, ein Wert oder eine Zeile hält nicht.

## Die Referenz einer Zeile

- Jede VM- und Container-Zeile trägt `ref`: `estm:<row URI>` (`estm:libvirt+node://ao01/system/web01`).
- Die Familien, die auf eine Zeile zeigen, halten die Referenz, nie eine Kopie der Zeile: das Asset-Register asum, die CMDB von icsf, die Register-Audits von asim.
- `aoex estm show vm --row estm:<URI>` und `show container --row estm:<URI>` lösen sie auf; die Bibliothek löst sie als `estm_lib::model::resolve_ref` auf.
- Eine Referenz auf eine Zeile, die nicht mehr im Inventar ist, löst sich zu nichts auf (ESTM1023E, Exit 3); `show history --row <URI>` sagt, wann sie verschwand.
- Die Seite von asum — die Referenzen als Asset-Datensätze aufzunehmen — gehört asum.
