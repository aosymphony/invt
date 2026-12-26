---
kind: design
topic: inventory
translated_from: {source: md/inventory.md, sha256: 185402f32a6fe21f36abaa70dc8f5b42c0dc4e29a78ee979f9b7d3f17781693a, lang: de}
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

- `source` sagt, woher eine Zeile kommt: `collect:<node>`, `import:<name>`, `vvft`, `vcft`, `registry`; `overlay`, was ein Betreiber auf ihr gesetzt hat (das Overlay von estm).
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
| `estm/history/<source>/<time>.yaml` | DIE HISTORIE: ein Datensatz je Schreibvorgang einer Quelle (`collect-<node>`, `import-<name>`), der etwas geändert hat – ihre Änderungen mit den Feldern davor und danach | `collect node`, `import findings` |
| `estm/queries.yaml` | die gespeicherten Abfragen: Name, Ausdruck, Auflistung, Beschreibung, von, am | `set query`, `delete query` (unter der Sperre des Speichers) |
| `estm/overlay.yaml` | DAS OVERLAY: Eigentümer und Labels, die Betreiber auf Zeilen gesetzt haben, nach Zeilen-URI, jeweils mit wer und wann | `set owner`, `set label` (unter der Sperre des Speichers) |
| `estm/platforms.yaml.lock` | gehalten für eine Änderung der Registry (`flock`) – von vvft und vcft gleichermaßen, auf jedem Knoten | der Schreiber |
| `nodes/<node>.yaml` (im Bestandsspeicher) | die Knoten des Bestands: Name, die Adresse, unter der sein GUI-Daemon seinen Peers antwortet, sein libvirt (`system`: eine VM-Plattform für sich) | `aoex vvft add node` über die Bibliothek von estm (Modul `estate`) |

- Jeder Schreibvorgang ist eine ganze Datei, die an ihren Platz umbenannt wird: Ein Leser sieht nie eine halbe Datei, zwei Knoten schreiben nie dieselbe.
- Daneben gelesen, bis sie importiert sind, nie von estm geschrieben: die Registries, die die Familien vorher führten – `vvft/platforms.yaml` von vvft, `vcft/platforms.yaml` von vcft (die eines einzelnen Knotens unter `$AO_HOME`: `vvft.platforms.file`, `vcft.engines.file`).

## Die Historie

- Jede Erfassung und jeder Import wird vor dem Schreiben mit dem Teil verglichen, den er ersetzt; die Unterschiede sind ein Datensatz in `estm/history/<source>/`.
- Eine Änderung: Eine Zeile erschien, verschwand oder änderte sich; eine geänderte Zeile nennt ihre Felder mit den Werten davor und danach.
- Die verglichenen Felder: bei einer VM Zustand, Knoten, Plattform, CPUs, Speicher, Disks, Labels, Adressen, uuid; bei einem Container Zustand, Knoten, Plattform, Image, Ports, Pod, Labels, ID; bei einer Plattform Zustand, Grund, Name, Knoten, Cluster, Labels, Art, Typ; der Sicherheitszustand eines Knotens (sudo, NOPASSWD ALL, lauschende Ports, Firewall, was sie öffnet).
- Wann eine Zeile gesehen wurde (`seen`), ist keine Änderung; ein Schreibvorgang ohne Änderung schreibt keinen Datensatz.
- Datensätze, die älter sind als `estm.history.keep` (Standard 90d), werden gelöscht, wenn ihre Quelle den nächsten schreibt.
- Ein Datensatz, der sich nicht schreiben lässt, wird gemeldet (ESTM1027W); die Erfassung oder der Import selbst bleibt bestehen.
- Gelesen von `aoex estm list changes` und `show history`.

## Die Änderungsereignisse

- Jede Änderung, die eine Erfassung oder ein Import aufzeichnet, geht an den Benachrichtiger, die Familie ntfr (`aoex ntfr send`); seine Routen senden sie weiter – an einen Webhook, einen Chat, eine Mail, einen Service Desk. Niemand muss eine Auflistung abfragen.

| Ereignis | Schweregrad | Wann |
|---|---|---|
| `estm.row.appeared` | info | eine VM, ein Container oder eine Plattform erschien |
| `estm.row.vanished` | warning | eine VM, ein Container oder eine Plattform ist nicht mehr in der Quelle |
| `estm.row.changed` | info | Zustand, Knoten, Klasse, Eigentümer oder ein anderes Feld änderte sich |
| `estm.security.changed` | warning | sudo, NOPASSWD ALL, lauschende Ports oder Firewall eines Knotens änderten sich |
| `estm.rows.changed` | info | mehr Änderungen in einem Schreibvorgang als estm.events.max (20): eine Meldung, die sie zählt |

- Jede Meldung trägt die Labels `row` und `source` und die Felder `kind`, `node`, `change`, `fields` (davor → danach), `at`.
- Der erste Schreibvorgang einer Quelle löst nichts aus: Jede Zeile wäre neu.
- Die Routen: `$AO_HOME/config/estm/notify.toml` über der zentralen Datei; ein Beispiel in `specs/example/ntfr/notify.toml`.
- Das Auslösen lässt die Erfassung oder den Import nie scheitern; was wohin gesendet wurde oder warum nicht, wird gesagt (ESTM1030I); ist ntfr nicht installiert, wird nichts gesendet, und die Historie bleibt.
- `estm.events.enabled false`: keine Ereignisse.

## Das Overlay

- Eigentümer und Labels (eigene Felder) eines Betreibers auf einer VM- oder Container-Zeile, gesetzt mit `aoex estm set owner` und `set label`, gehalten in `estm/overlay.yaml`.
- Das Overlay gewinnt über ein erfasstes Label desselben Namens; wo es nichts sagt, gilt das erfasste Label.
- Sein Eigentümer ist der `owner` der Zeile und das Label `owner`; seine Labels zählen für die Klassen wie erfasste.
- Jede Zeile sagt, was das Overlay gesetzt hat (`overlay`: Eigentümer, Labelnamen, von, am).
- estm bleibt gegenüber dem Bestand nur lesend: Das Overlay ist die eigene Datei von estm, nie die Metadaten der VM oder die Labels des Containers.
- Eine Zeile, die das Overlay nennt, die aber keine Quelle mehr hält, wird nicht aufgelistet; ihr Eintrag bleibt, bis er weggenommen wird.

## Die Kollektoren

| Kollektor | Liest | Einstellung |
|---|---|---|
| libvirt | `virsh -c <uri> list --all --name`, `domstate`, `dumpxml` | `estm.collect.libvirt`, `estm.collect.libvirt-uri` |
| Podman, rootless | `podman ps --all --format json` als das Konto | `estm.collect.podman` |
| Podman, rootful | `sudo -n <podman> ps --all --format json` (die lesende sudoers-Regel des Knotens `/etc/sudoers.d/ao-vcft-podman-ro`) oder der rootful-Socket | `estm.collect.system-podman` |
| Kapazität | `/proc` (CPUs, Last, Speicher), `virsh pool-list`, `pool-info`, `df` des Container-Speichers | mit den Einstellungen von libvirt und Podman |
| Hypervisor-Manager | die registrierten VM-Plattformen außerhalb der eigenen Knoten (Proxmox VE, vSphere, Nutanix, ein entferntes libvirt) über die Lesezugriffe von vvft `aoex vvft list vms` und `list hosts --platform <uri> --output json`: ihre VMs als Zeilen der Erfassung dieses Knotens, ihre Hosts in `list capacity` | `estm.collect.hypervisors` (standardmäßig `off`, `reach`, `all`), `estm.collect.vvft-program` |
| Kubernetes | `kubectl --kubeconfig <viewer> get nodes` und `get pods --all-namespaces -o json` je Cluster: der Cluster eine Plattform `kubernetes://<name>`, seine Knoten Hosts, seine Pods Container-Zeilen | `estm.collect.kubernetes` (aus: keiner genannt), `estm.collect.kubectl` |
| Sicherheit | die sudoers (die Dateien, sonst die veröffentlichte Antwort des Lesehelfers des Knotens), `ss -Htlnu`, Abfragen mit `firewall-cmd` | `estm.collect.security`, `estm.collect.sudoers-helper`, `estm.collect.readings` |

- Die eigenen Kollektoren des Knotens (libvirt, Podman, Kapazität, Sicherheit) sind standardmäßig an und lassen sich abschalten; die Hypervisor-Manager sind standardmäßig aus (`estm.collect.hypervisors`), der Kubernetes-Kollektor liest nur die Cluster, die `estm.collect.kubernetes` nennt.
- Ein Kubernetes-Cluster wird nur über seine API gelesen, mit der kubeconfig eines Viewer-Kontos (get und list auf Knoten und Pods); ein Pod ist eine Container-Zeile `kubernetes://<cluster>/<namespace>/<pod>` mit seinem Namespace (`pod`), seinen Labels, dem Label `kubernetes.node`, seinem ersten Image (alle in `images`), seinen Ports und seiner Phase; ein Pod von kube-system, kube-public oder kube-node-lease hat die Klasse infra, außer er nennt seine Klasse; ein Clusterknoten ist ein Host außerhalb der eigenen Knoten in `list capacity` (seine CPUs, sein Speicher, laufende Pods; cordoned oder nicht bereit = Wartung).
- Ein Hypervisor-Manager wird über die Provider von vvft gelesen, mit den Zugangsdaten, die die Registry per Referenz nennt; estm hält keine. Eine so gelesene Plattform ist über den Kollektor des Knotens verbunden; eine, die vvft nicht erreicht, ist `unreached` mit dem Grund von vvft. Solange sie nicht gelesen wird (`off`), kommen ihre Zeilen über einen Import des Exports von vvft.
- Die Labels einer VM sind die Labels von vvft in `<metadata>` der Domain (Namespace `https://aomation.de/ns/vvft/1`): Sie bleiben bei der VM.
- Ein Kollektor, der nicht lesen kann, setzt seine Plattform auf `unreached` mit dem Grund des Werkzeugs.
- Eine Auflistung auf einem noch nicht erfassten Knoten liest diesen Knoten sofort, ohne ihn zu speichern.
- Jeder Knoten erfasst sich alle 5 Minuten selbst: Die Karte `collect` trägt den Zeitplan `estm-collect`, ausgelöst von der Workflow-Engine jedes Knotens als dessen Dienstkonto ([`schedules.md`](schedules.md)).
- Jede Auflistung nennt das Alter der Erfassung jedes Knotens (`collected`); eine Erfassung, die älter als 3 × estm.collect.interval ist, ist veraltet: Die Zeilen ihres Knotens tragen `stale: true`, und die Auflistung sagt es (ESTM1015W).

## Die Importe

| Format | Das Dokument | Was zur Zeile wird |
|---|---|---|
| `estm` | `platforms`, `vms`, `containers`, `resources` in der eigenen Form von estm | jedes, wie es ist |
| `disc` | die Asset-Datensätze von disc (`assets`, `relationships`) oder eine Liste von Assets | ein Hypervisor, Cluster, eine Engine oder ein Host, auf dem etwas `hosted_on` ist → eine Plattform; eine virtuelle Maschine oder Cloud-Instanz → eine VM; ein Container oder Pod → ein Container |
| `vvft` | `aoex vvft list vms --output json`, `list platforms --output json`, `list hosts --output json` | seine VMs (mit ihrer Adresse), seine Plattformen und die Hosts seiner Plattformen – die Hosts außerhalb der eigenen Knoten, die `list capacity` zeigt |
| `vcft` | `aoex vcft list containers --output json`, `list platforms --output json` | seine Container und Engines |
| `csv` | eine Kopfzeile und eine VM oder ein Container je Zeile (`--columns field=Header,…`) | jede Zeile eine VM (Art `vm`, der Standard) oder ein Container; ihre Plattform ein Name (`csv://<import>/<name>`) oder eine URI; jede andere Spalte ein Label |
| `netbox` | die virtuellen Maschinen von NetBox: seine REST-Antwort oder sein CSV-Export | jede eine VM ihres Clusters `netbox://<import>/<cluster>`; Tenant → Eigentümer, Rolle und Site → Labels, Tags `key=value` → Labels, eigene Felder → `cf-<name>` |
| `secm` | die gehaltene Lesung eines Cloud-Kontos von secm (`secm/clouds/<account>.yaml`) | das Konto → eine Plattform der Art `cloud` (`<provider>://<account>`); seine Identitäten, Richtlinien, Buckets, Sicherheitsgruppen und Trails → Cloud-Ressourcen (Namen, IDs, Regionen) |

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

## Die deklarierten Regeln

- Neben den fünf eingebauten Klassenregeln deklariert ein Betreiber Regeln, Platzierungen und erwartete Zeilen in `$AO_HOME/config/estm/rules.yaml` (estm.rules.file); `check classes` misst die Zeilen an ihnen, `list rules` listet sie.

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

- Der gewollte Zustand gegen den erfassten: Eine Platzierung, die weniger ausführt als deklariert, auf weniger Knoten oder an einem Ort, an dem sie nicht sein darf, eine erwartete Zeile, die fehlt, in einem anderen Zustand oder auf einem anderen Knoten ist, ist ein Befund (Abweichung).
- Jeder Befund trägt seine Regel `declared:<name>`, `placement:<service>` oder `expect:<row>` und seinen Schweregrad WARN oder FAIL, wie ein eingebauter.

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
| Sicherheit, Knoten | usrm | check break-glass |

- Eine infra-Zeile bietet nur Lesezugriffe; mit `estm.class.infra.acts restart` bietet sie auch start und restart.

## Die Abdeckung

- `aoex estm list coverage`: je VM und Container, ob prot sie sichert, moni sie überwacht, cert ein Zertifikat für sie hat und sie einen Eigentümer hat.
- Ein fehlender Aspekt ist ein Befund mit dem Kommando, das ihn schließt; eine nicht installierte Familie ist `unknown — needs <family>`, nie abgedeckt und nie fehlend.
- Es liest die eigenen Dateien der Familien auf diesem Knoten (die Richtlinien von prot, den Bestand von moni, das Inventar von cert) und ändert nichts.

## Die Cloud-Ressourcen

- Die Ressourcen eines Cloud-Kontos sind Zeilen des Inventars neben den VMs und Containern: `aoex estm list resources`.
- estm liest selbst keine Cloud: secm liest das Konto, nur lesend, und hält seine Lesung; `aoex estm import findings --format secm` nimmt die Lesung auf – das Konto als Plattform der Art `cloud`, seine Identitäten, Richtlinien, Buckets, Sicherheitsgruppen und Trails als Ressourcen mit Typ, ID, Konto und Region.
- Übernommen werden nur Namen, IDs und Regionen; die Bewertung einer Ressource bleibt bei secm.
- Die Form der Lesung ist die von secm (`secm/clouds/<account>.yaml`); das Szenario `cloud-resources` läuft auf einer Fixture in dieser Form, und die Zeile ist live nach einem aufgezeichneten Lauf mit der Lesung eines echten Kontos.

## Die Beziehungen

- `aoex estm list relations`: was worauf läuft, wem es gehört, zu welchem Dienst, Lab und Pod es gehört, welches Image und welchen Speicher es nutzt – eine Zeile je Beziehung.
- Jede Beziehung wird aus einem Feld gelesen, das eine Zeile schon hat (`platform`, `node`, `cluster`, der Eigentümer, das Label `service`, das Lab, `pod`, `image`, die Quellen der Disks); estm speichert keine eigene Beziehung.
- `--row` fragt von einem Objekt aus – alles auf einem Knoten, jedes Mitglied eines Dienstes, alles, was einem Konto gehört –, und `--depth` folgt den Beziehungen weiter: was einen Knoten oder einen Dienst mit einer VM teilt.
- Die Beziehungszeilen nehmen `--where`, gespeicherte Abfragen und CSV wie jede Auflistung.
- Eine Tabelle zum Abfragen, keine Graph-Ansicht: Die typisierten Beziehungen der CMDB und ihre Ansicht gehören icsf.

## Der Geltungsbereich der Organisation

- Mit `estm.scope.listings organisation` (Standard `off`) sind die Auflistungen eine Sicht je Organisation: Ein Konto sieht die Zeilen seiner Organisation – die Organisation des Kontos in usrm, der Lab-Bereich je Organisation.
- Eine Zeile gehört zu der Organisation, die ihr Label `organisation=` nennt, sonst zu ihrem Eigentümer (eines Labs, eines Labels, des Overlays) und dessen Organisation.
- Infra-Zeilen und die Knotentabellen (Plattformen, Kapazität, Sicherheit) gehören dem Bestand: Nur seine Konten (`estm.scope.estate-accounts`, Standard `aoadm,root`) sehen sie.
- `list changes` zeigt die Änderungen der Zeilen, die das Konto jetzt sieht; `check classes` und `list coverage` beurteilen die Zeilen, die es sieht.
- `list relations` zeigt die Beziehungen der Zeilen, die das Konto sieht; die eigenen Beziehungen der Plattformen gehören den Konten des Bestands.
- Was ausgelassen wurde, wird einmal gesagt (ESTM1036I).
- Eine Sicht, keine Mauer: Wer die Dateien des Speichers liest, liest jede Zeile, und die Kommandos auf einer Zeile bleiben durch die Rechte der Familien geschützt.
- Die Tabellen der GUI führen die Auflistungen als das Konto des GUI-Daemons aus; sie sind eingeschränkt, wenn der Daemon dem Kommando das angemeldete Konto nennt (eine Änderung in guip, hier nicht gebaut).

## Die Berichte

- Die Zeilen einer gespeicherten Abfrage als CSV, gehalten in `estm/reports/<query>/<time>.csv` des Speichers und über ntfr angekündigt (`estm.report`): `aoex estm send report --query <name>`, von Hand oder täglich mit dem Zeitplan `estm-report` ([`commands.md`](commands.md#send-report)).
- Die neuesten `estm.report.keep` Berichte jeder Abfrage bleiben; der Rest wird entfernt, wenn ein neuer geschrieben wird.

## In der GUI

- Estate › Inventory öffnet VMs, Containers und Security; ein Klick auf eines öffnet dieses (op/guip: die Route `GET /api/v1/estm/<table>` führt `aoex estm list <table> --output json` aus, `GET /api/v1/estm/findings` führt `aoex estm check classes --output json` aus).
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
