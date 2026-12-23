---
kind: design
topic: inventory
translated_from: {source: md/inventory.md, sha256: b4312890e244ebc118d509a019de673b4512b664f73b479c72efd6da1827effc, lang: de}
---

# Das Inventar des Bestands

*Was estm hält, wo es dies aufbewahrt, wie es gefüllt wird und wie die Aktionsfamilien darauf aufsetzen. Die Kommandos: [`commands.md`](commands.md); die Sicherheitstabelle: [`security.md`](security.md).*

## Wofür es da ist

- Die VM-, Container- und Sicherheitstabellen eines Bestands gehören estm: Sie gibt es in jedem Bestand, mit oder ohne vvft und vcft.
- estm besitzt das eine Inventar des Bestands; die Aktionsfamilien führen daneben keine eigene Registry: vvft und vcft lesen und schreiben ihre Plattformen über die Bibliothek von estm.
- Die Aktionsfamilien (vvft, vcft, prot, cert, safe, idpr, idra, usrm) fügen Kommandos auf seinen Zeilen hinzu.
- estm ist gegenüber dem Bestand nur lesend: Es liest und hält fest, es ändert nie eine Plattform, eine VM oder einen Container.

## Die Zeilen

| Zeile | Identität | Was sie trägt |
|---|---|---|
| Plattform | ihre URI (`libvirt+node://ao01/system`, `podman+node://ao02/system`, `proxmox://pve9:8006/pve9`) | Name, Art (vm, container), Typ (libvirt, podman, proxmox, vsphere, kubernetes, …), Knoten, Cluster, Labels, Erreichbarkeit, Zugangsdaten per Referenz, hinzugefügt, von, Zustand, Grund, Quelle, gesehen |
| Knoten | sein Name | wann er zuletzt erfasst wurde, die Adresse seines GUI-Daemons |
| VM | `<platform URI>/<name>` | Plattform, Knoten, Zustand, uuid, vCPU, Speicher, Disks (Ziel, Gerät, Quelle, Format), Labels, Adressen (von innen; bei einer laufenden libvirt-VM aus ihren Leases oder der ARP-Tabelle des Hosts; die der Zeile einer Familie), Quelle, gesehen |
| Host außerhalb der eigenen Knoten | seine URI (`proxmox://pve9:8006/pve9`) | Name, Plattform, Cluster, CPUs, Speicher, laufende VMs, Wartung, Quelle, gesehen – ein Import der Hosts einer Familie (`aoex vvft list hosts`) |
| Container | `<engine URI>/<name>` | Plattform (seine Engine), Knoten, ID, Image, Zustand, veröffentlichte Ports, Pod, Labels, Quelle, gesehen |

- `source` sagt, woher eine Zeile kommt: `collect:<node>`, `import:<name>`, `vvft`, `vcft`, `registry`.
- Ein Feld, das eine Quelle nicht nennt, bleibt leer und wird nie erfunden.
- Zwei Quellen, die eine Zeile nennen, ergeben eine Zeile: Die eigene Erfassung eines Knotens gewinnt, dann die Registries der Familien, dann die Importe; eine spätere Quelle füllt, was die erste leer gelassen hat.
- Eine Plattform, die eine VM oder ein Container nennt, die aber keine Quelle registriert hat, ist eine eigene Zeile, nicht verbunden.

## Der Speicher

- Der Speicher ist das Verzeichnis `estm/` des Bestandsspeichers: das gemeinsame Dateisystem, das jeder Knoten unter demselben Pfad einhängt (auf ao01–ao03 CephFS, `$AO_DATA/cephfs/estate`).
- Die Einstellung `estm.estate.store` nennt ihn; leer = der Speicher des Bestands (`AO_ESTATE_STORE`, sonst der Speicher, in den dieser Knoten geschrieben wurde – `$AO_DATA/estm/estate-store`, die Notiz von vvft `$AO_DATA/vvft/estate-store` daneben –, sonst `$AO_DATA/cephfs/estate`, wo es vorhanden ist), sonst dieser Knoten allein (`$AO_DATA/estm`).
- Die alten Namen `vvft.estate.store` (`AO_ESTATE_STORE` in `vvft.env`) und `vcft.estate.store` werden nur in diesem Release als `estm.estate.store` gelesen (ESTM1018W); das nächste Release liest nur `estm.estate.store`.
- estm legt das Verzeichnis des Bestandsspeichers nie an: Ein Knoten, dessen gemeinsames Dateisystem nicht eingehängt ist, sagt das (ESTM1001E), statt ein eigenes Inventar zu beginnen.

| Datei | Was | Geschrieben von |
|---|---|---|
| `estm/collected/<node>.yaml` | die Erfassung eines Knotens: Plattformen, VMs, Container, Kapazität, Sicherheitszustand | `collect node` auf diesem Knoten – jeder Knoten seine eigene Datei |
| `estm/imports/<name>.yaml` | ein Import | `import findings` |
| `estm/platforms.yaml` | DIE PLATTFORM-REGISTRY DES BESTANDS: die VM-Plattformen (Art `vm`) und die Container-Engines (Art `container`) und welche alten Registries von Familien importiert wurden (`imported`) | vvft und vcft über die Bibliothek von estm (`estm-lib`, Modul `registry`), `import registry` |
| `estm/platforms.yaml.lock` | gehalten für eine Änderung der Registry (`flock`) – von vvft und vcft gleichermaßen, auf jedem Knoten | der Schreiber |
| `nodes/<node>.yaml` (im Bestandsspeicher) | die Knoten des Bestands: Name, die Adresse, unter der sein GUI-Daemon seinen Peers antwortet, sein libvirt (`system`: eine VM-Plattform für sich) | `aoex vvft add node` über die Bibliothek von estm (Modul `estate`) |

- Jeder Schreibvorgang ist eine ganze Datei, die an ihren Platz umbenannt wird: Ein Leser sieht nie eine halbe Datei, zwei Knoten schreiben nie dieselbe.
- Daneben gelesen, bis sie importiert sind, nie von estm geschrieben: die Registries, die die Familien vorher führten – `vvft/platforms.yaml` von vvft, `vcft/platforms.yaml` von vcft (die eines einzelnen Knotens unter `$AO_HOME`: `vvft.platforms.file`, `vcft.engines.file`).

## Die Kollektoren

| Kollektor | Liest | Einstellung |
|---|---|---|
| libvirt | `virsh -c <uri> list --all --name`, `domstate`, `dumpxml` | `estm.collect.libvirt`, `estm.collect.libvirt-uri` |
| Podman, rootless | `podman ps --all --format json` als das Konto | `estm.collect.podman` |
| Podman, rootful | `sudo -n <podman> ps --all --format json` (die lesende sudoers-Regel des Knotens `/etc/sudoers.d/ao-vcft-podman-ro`) oder der rootful-Socket | `estm.collect.system-podman` |
| Kapazität | `/proc` (CPUs, Last, Speicher), `virsh pool-list`, `pool-info`, `df` des Container-Speichers | mit den Einstellungen von libvirt und Podman |
| Sicherheit | die sudoers (die Dateien, sonst die veröffentlichte Antwort des Lesehelfers des Knotens), `ss -Htlnu`, Abfragen mit `firewall-cmd` | `estm.collect.security`, `estm.collect.sudoers-helper`, `estm.collect.readings` |

- Jeder Kollektor ist standardmäßig an und lässt sich abschalten.
- Die Labels einer VM sind die Labels von vvft in `<metadata>` der Domain (Namespace `https://aomation.de/ns/vvft/1`): Sie bleiben bei der VM.
- Ein Kollektor, der nicht lesen kann, setzt seine Plattform auf `unreached` mit dem Grund des Werkzeugs.
- Eine Auflistung auf einem noch nicht erfassten Knoten liest diesen Knoten sofort, ohne ihn zu speichern.
- Jeder Knoten erfasst sich alle 5 Minuten selbst: Die Karte `collect` trägt den Zeitplan `estm-collect`, ausgelöst von der Workflow-Engine jedes Knotens als dessen Dienstkonto ([`schedules.md`](schedules.md)).
- Jede Auflistung nennt das Alter der Erfassung jedes Knotens (`collected`); eine Erfassung, die älter als 3 × estm.collect.interval ist, ist veraltet: Die Zeilen ihres Knotens tragen `stale: true`, und die Auflistung sagt es (ESTM1015W).

## Die Importe

| Format | Das Dokument | Was zur Zeile wird |
|---|---|---|
| `estm` | `platforms`, `vms`, `containers` in der eigenen Form von estm | jedes, wie es ist |
| `disc` | die Asset-Datensätze von disc (`assets`, `relationships`) oder eine Liste von Assets | ein Hypervisor, Cluster, eine Engine oder ein Host, auf dem etwas `hosted_on` ist → eine Plattform; eine virtuelle Maschine oder Cloud-Instanz → eine VM; ein Container oder Pod → ein Container |
| `vvft` | `aoex vvft list vms --output json`, `list platforms --output json`, `list hosts --output json` | seine VMs (mit ihrer Adresse), seine Plattformen und die Hosts seiner Plattformen – die Hosts außerhalb der eigenen Knoten, die `list capacity` zeigt |
| `vcft` | `aoex vcft list containers --output json`, `list platforms --output json` | seine Container und Engines |

- `auto` bestimmt das Format aus dem Dokument.
- Eine importierte Plattform ist nicht verbunden, bis der Kollektor eines Knotens, vvft oder vcft sie erreicht.
- Die Tags `key=value` eines disc-Assets werden zu Labels (`class=service`).

## Die Klassen

| Klasse | Was | Ihre Regeln |
|---|---|---|
| `lab` | die Lab-VM oder der Lab-Container eines Benutzers | ein Eigentümer (`lab=<owner>`); nur auf den Knoten, die `estm.class.lab.nodes` erlaubt |
| `test` | ein Test-Lab eines Providers | ein Eigentümer; nur auf den Knoten, die `estm.class.test.nodes` erlaubt |
| `service` | was AO für den Bestand liefert oder betreibt | nur auf den Knoten, die `estm.class.service.nodes` erlaubt (`!ao02`: nie auf dem öffentlichen Eingang); die Dienst-VMs verteilen sich über die Knoten (`estm.class.service.spread`); jeder Dienst auf einem zweiten Knoten platziert (Regel `single-node`) |
| `infra` | AOs eigene Infrastruktur: Ceph, der Anmelde-Cluster, Pomerium, RustFS | nur lesend: ihre Zeilen bieten keine Aktion (`estm.class.infra.acts`) |

- Die Klasse einer Zeile: ihr Label `class=`, sonst das ihrer Plattform, sonst `lab` für eine Lab-Zeile, sonst (bei einem Container) die Klasse, als die sein Name oder Image erkannt wird (`estm.class.<class>.match`), sonst keine.
- `class=none` auf einer Zeile sagt, dass sie keine hat.
- Eine Lab-Zeile: `lab=<owner>` auf der Zeile oder ihrer Plattform, `env=lab` mit `owner=`, das eigene rootless Podman eines Benutzers.
- `check classes` nennt jede Zeile, die die Regeln ihrer Klasse verletzt, jeden Befund als WARN oder FAIL.
- DIE KLASSEN GEHÖREN DEM BESTAND, EIN SATZ: vvft platziert und sperrt VMs nach ihnen (`estm.class.<class>.nodes`, `.spread`), vcft sperrt Container nach ihnen (`estm.class.<class>.acts`, `.match`, `.nodes`); die eigenen Sperren von vvft `vvft.class.<class>.caps`, `.protect`, `.reset`, `.move` bleiben bei vvft.

| Regel | Befund | Schweregrad |
|---|---|---|
| `owner` | eine Lab- oder Test-Zeile ohne Eigentümer | WARN |
| `nodes` | eine Zeile auf einem Knoten, auf dem ihre Klasse nicht laufen darf (`estm.class.<class>.nodes`) | WARN |
| `spread` | jede VM einer Klasse, die sich verteilt (`estm.class.<class>.spread nodes`; standardmäßig service), auf einem Knoten | WARN |
| `single-node` | ein Dienst ohne Platzierung auf einem anderen Knoten | WARN; FAIL auf einem Knoten von `estm.class.service.single-node-fail` (`ao02`) |
| `read-only` | ein infra-Container, der Aktionen anbietet | WARN |

- Die Platzierungen eines Dienstes sind seine VMs mit demselben Label `service=<name>` (die Labels von vvft, ein disc-Tag, ein Import); eine VM ohne das Label ist ein eigener Dienst, daher ist eine einzelne Dienst-VM ein Befund `single-node`, bis eine zweite Platzierung auf einem anderen Knoten dasselbe Label trägt.
- Eine VM, deren Knoten nicht bekannt ist (ein Import ohne ihn), ist kein Platzierungsbefund.
- `estm.class.service.spread any` schaltet `spread` und `single-node` ab.

## Die Aktionen

- Jede Zeile listet, was die installierten Familien für sie anbieten: `family`, `command` (das Kommando und die Karte der Familie), `params` (die Variablen der Karte, die die Zeile füllt), `ask` (die Pflichtangaben, die die Zeile nicht füllen kann), `read`, `line`.
- Eine nicht installierte Familie ist ein Eintrag `{family, needs: true, hint: "aoex install --family <family>"}`.
- Die installierten Familien folgen der einen Regel der Flotte: `ao` und jede Familie, deren Installationsstempel `$AO_HOME/<family>/.install-stamp` existiert (nichts installiert: ein Entwicklungsbestand, jede Familie zählt).
- Die Kommandos laufen als die der Familie (`aoex <family> …`, der GUI-Lauf der Karte der Familie): Rechte, Vier-Augen-Prinzip und Probelauf sind die der Familie.

| Zeile | Familie | Kommandos |
|---|---|---|
| VM | vvft | show vm; start vm oder restart, stop vm, open console; create snapshot |
| VM | vvft mit prot | backup vm |
| Container | vcft | show container, logs container; start container oder restart, stop container |
| Plattform | vvft oder vcft | show platform (vcft: show engine), verify platform; nicht verbunden: add platform |
| Plattform, nicht verbunden | disc | discover (Art virt oder ctr) |
| Sicherheit | cert | show expiry; renew certificate, wenn eines abläuft |
| Sicherheit, Knoten | safe | list secrets; move secrets (Probelauf), wenn ein Secret ein Wert ist |
| Sicherheit, Knoten | idpr | show assurance |
| Sicherheit, Knoten | user | check break-glass |

- Eine infra-Zeile bietet nur Lesezugriffe; mit `estm.class.infra.acts restart` bietet sie auch start und restart.

## In der GUI

- Estate › Inventory öffnet VMs, Containers und Security; ein Klick auf eines öffnet dieses (op/fgui: die Route `GET /api/v1/estm/<table>` führt `aoex estm list <table> --output json` aus, `GET /api/v1/estm/findings` führt `aoex estm check classes --output json` aus).
- Jede Tabelle nennt das Erfassungsalter jedes Knotens: `collected: ao01 2m ago · ao02 20m ago (stale)`; die Zeilen eines veralteten Knotens sind ausgegraut, ihr Titel nennt das Alter und den Zeitplan, den man prüfen sollte.
- Die Klassenbefunde stehen über den VMs und den Containern, die FAILs zuerst: FAIL rot, WARN bernsteinfarben; eine Zeile mit einem Befund ist an ihrem linken Rand nach ihrem schwersten Schweregrad markiert.
- Die Schaltflächen jeder Zeile führen die Kommandos der installierten Familien als deren Karten aus (Rechte, Vier-Augen-Prinzip und Probelauf sind die der Familie).

## Die Registries der Familien auf dem Inventar

vvft und vcft führen keine eigene Registry: Ihre Plattformen sind die Zeilen der Bestands-Registry, gelesen und geschrieben über die Bibliothek von estm (`estm-lib`); die Abhängigkeit läuft vvft → estm und vcft → estm, nie zurück. Ein Inventar des Bestands, keine zwei Wahrheiten.

| Was | Wo | Geschrieben von |
|---|---|---|
| die VM-Plattformen von vvft | `estm/platforms.yaml`, Zeilen der Art `vm`: `uri`, `name`, `cluster`, `labels` (`class`, `lab`), `added`, `by`, `reach`, `credentials` (per Referenz), `type` aus der URI | `aoex vvft add platform`, `update platform`, `remove platform`, `import platforms` |
| die Container-Engines von vcft | `estm/platforms.yaml`, Zeilen der Art `container`: `uri`, `name`, `labels`, `added`, `by`, `reach`, `type` aus der URI, `engine` (oci · orchestrator · system · hpc · sandboxed · wasm · non-linux) | `aoex vcft add platform`, `add engine`, `remove platform`, `import platforms` |
| die Knoten des Bestands | `nodes/<node>.yaml`: `node`, `api`, `libvirt`, `seen`, `by` | `aoex vvft add node`, `remove node` |
| das eigene libvirt eines Knotens, sein eigenes Podman | eine Plattform für sich (`libvirt+node://<node>/system`, `podman+node://<node>/system`), nie geschrieben | — |
| die Zugangsdaten der Plattformen | `vvft/credentials/`, `vcft/credentials/` (0600) oder safe; die Zeile nennt sie per Referenz | vvft, vcft |
| der Live-Zustand (Power, Laufzeit, CPU- und Speichernutzung, Workloads) | nicht gehalten: vvft und vcft lesen ihn von den Plattformen | — |

- Eine Änderung wird gelesen, geändert und ganz geschrieben, während die Registry gehalten wird (`estm/platforms.yaml.lock`): Zwei gleichzeitige Änderungen, auf zwei Knoten oder durch vvft und vcft, verlieren einander nie; jede Familie schreibt nur ihre Art.
- Die Schreib-API der Bibliothek: `Store::hold`, `platforms_of(kind)`, `put_platforms(kind, rows, by)`, `add_platform`, `update_platform`, `remove_platform` (`added` und `by` bleiben erhalten, wenn eine Zeile ersetzt wird), `estate::write_node`, `estate::remove_node`.

### Die alten Registries der Familien

- `aoex estm import registry --from vvft|vcft` übernimmt eine Registry, die eine Familie vorher führte: `vvft/platforms.yaml` oder `vcft/platforms.yaml` des Bestandsspeichers, `$AO_HOME/config/vvft/platforms.yaml` oder `$AO_HOME/config/vcft/engines.yaml` eines einzelnen Knotens (`--file` nennt eine andere).
- Jede Plattform, die noch nicht in der Registry steht, wird hinzugefügt; eine, die schon dort steht, bleibt, wie die Registry sie hat (ESTM1021W, wenn ihre Werte abweichen); der Import wird in der Registry vermerkt (`imported.<family>`: wann, von wem, aus welcher Datei, wie viele).
- Ein zweiter Lauf fügt nichts hinzu: Der Import ist idempotent.
- `--dry-run` liest und sagt, was es hinzufügen würde, schreibt nichts und nimmt keine Sperre.
- Bis zum Import wird die alte Registry gelesen, wie sie steht (vvft sagt VVFT1085W, vcft VCFT1094W); die erste Änderung der Familie übernimmt jede Zeile und vermerkt es (`how: first change`).
- Die alte Datei wird von estm nie geschrieben oder gelöscht; entfernen Sie sie, sobald `import registry --dry-run` nichts hinzufügt und `list platforms` der Familie nennt, was es vorher nannte.

### Die alten Namen der Einstellungen

| Alter Name (nur in diesem Release gelesen, ESTM1018W / VVFT1084W / VCFT1093W) | Einstellung von estm |
|---|---|
| `vvft.estate.store` (`AO_ESTATE_STORE` in `vvft.env`), `vcft.estate.store` | `estm.estate.store` |
| `vvft.class.<class>.nodes`, `vcft.class.<class>.nodes` | `estm.class.<class>.nodes` |
| `vvft.class.<class>.spread` | `estm.class.<class>.spread` |
| `vcft.class.<class>.acts` | `estm.class.<class>.acts` |
| `vcft.class.<class>.match` | `estm.class.<class>.match` |
| `vcft.estate.system-podman` (socket · sudo) | `estm.collect.system-podman` (sudo · socket · off; Standard sudo) |

- Ein alter Name wird gelesen, wo die Einstellung von estm nicht gesetzt ist (weder in der Umgebung noch in `estm.env`): aus der Umgebung oder der env-Datei der Familie; die von vvft vor der von vcft; ein zweiter alter Name mit einem anderen Wert wird genannt, nicht gelesen.
- Das nächste Release liest nur die Namen von estm: Die alten Schlüssel verlassen dann die Kataloge von vvft und vcft (`vvft.platforms.file`, `vcft.engines.file` mit ihnen).
