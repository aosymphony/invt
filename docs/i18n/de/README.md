---
translated_from: {source: ../README.md, sha256: 70cc6e9eb6441b1c07d83191f82f927afda9307dc5e05309ad52ac96a2fbcf33, lang: de}
---

# estm — das Inventar des Bestands

**Eine Antwort auf „was läuft wo“ — auch in einem Bestand ohne vvft oder vcft: die Plattformen, Knoten, VMs und Container des Bestands in einem Inventar, jede Zeile mit Klasse, Eigentümer und Platzierung, ihrem Sicherheitszustand und den Kommandos, die die installierten Familien darauf anbieten.**

- Ein Inventar für den Bestand, gehalten auf der gemeinsamen Ebene des Bestands: Jeder Knoten schreibt seine eigene Sammlung, ein Import seine eigene Datei; jeder Knoten liest dieselben Tabellen.
- Nur lesende Sammler auf jedem Knoten, jeder eine Einstellung: libvirt (Domains, Zustand, vCPU, Speicher, Platten, die Labels von vvft), Podman rootless und rootful (rootful über die nur lesende sudoers-Regel des Knotens), der Sicherheitszustand des Knotens (die sudoers über das root-eigene Lese-Hilfsprogramm des Knotens).
- Jeder Knoten sammelt sich selbst alle 5 Minuten (die Karte `collect` mit ihrem eigenen Zeitplan `estm-collect`, ausgelöst von der Workflow-Engine des Knotens); jede Tabelle nennt das Alter der Sammlung jedes Knotens, veraltet nach 3 × estm.collect.interval.
- Externe Plattformen über Importe: die Befunde von disc und die Exporte der Familien (vvft, vcft); eine Plattform, die nichts anbindet, ist eine Zeile „not connected — needs disc or vvft“, fehlt nie.
- Die Klassen lab, test, service, infra und ihre Prüfungen (WARN oder FAIL): ein Dienst auf einem zweiten Knoten platziert (allein auf ao02 ist ein FAIL), nie dort, wo der Bestand es verbietet (`!ao02`); Infra-Container nur lesend; eine Zeile der Klasse lab oder test hat einen Eigentümer.
- Hypervisor-Manager außerhalb der eigenen Knoten (über vvft) und Kubernetes-Cluster werden gelesen, wenn Sie ihre Sammler einschalten.
- Die Sicherheitstabelle: Ablauf von Zertifikaten, Secrets nicht in safe, Konten mit sudo-Rechten (NOPASSWD ALL markiert), lauschende Ports gegenüber der Firewall-Zone, Vier-Augen-Prinzip und Break-Glass — nur lesend.
- Jede Zeile bietet die Kommandos der installierten Familien (vvft, vcft, prot, cert, safe, idpr, idra, usrm) über deren eigenes `aoex <family> …` an — Rechte, Vier-Augen-Prinzip und Probelauf unverändert; eine nicht installierte Familie erscheint als „needs <family>“ mit ihrem Installationskommando.
- Der Entwurf, der Store und die Register der Familien darauf: [docs/md/inventory.md](docs/md/inventory.md).

## Was hier liegt

| Crate | Was es enthält |
|---|---|
| `estm-lib` | das Modell (Plattformen, Knoten, VMs, Container), den Store, die Sammler, die Importe, die Klassen und ihre Prüfungen, die Aktionen der installierten Familien, die Sicherheitstabelle, die Einstellungen |
| `aoex-estm` | die 27 Kommandos von `aoex estm`: die Auflistungen, `show`, `check classes`, `collect node`, die Importe, das Overlay, gespeicherte Abfragen, Berichte ([commands.md](docs/md/commands.md)) |

> **Substrat · Plattform** · Art Modell · Oberflächen: CLI (`aoex estm`), GUI (Estate › Inventory)

## Verwendung

```sh
aoex estm collect node
aoex estm list vms
aoex estm list containers --class infra
aoex estm list workloads --text nginx      # VMs and containers in one search
aoex estm list capacity                    # what is free on each node
aoex estm list platforms
aoex estm list security --kind node
aoex estm check classes
aoex estm import findings --file disc-dc1.json
aoex estm import registry --from vvft --dry-run true
```

## Dokumentation

- [inventory.md](docs/md/inventory.md) — das Modell, der Store, die Sammler, die Importe, die Klassen, die Aktionen, die Register der Familien auf dem Inventar
- [security.md](docs/md/security.md) — die Sicherheitstabelle: was jede Spalte liest und aussagt
- [api.md](docs/md/api.md) — die Leseschnittstelle für Programme
- [commands.md](docs/md/commands.md) — jedes Kommando
- [configs.md](docs/md/configs.md) — die Einstellungen
- [schedules.md](docs/md/schedules.md) — die zwei mitgelieferten Zeitpläne: Jeder Knoten sammelt sich selbst alle 5 Minuten; ein täglicher Bericht, ausgeschaltet
- [scripts.md](docs/md/scripts.md) — der Einstiegspunkt, die Shell-Formen der Karten, das Lese-Hilfsprogramm des Knotens
- [tests.md](docs/md/tests.md) — die Tests

## Diagramme

- Jedes Bild unten wird von `aoex diag` aus einer Quelle erzeugt, die AO hält — nie von Hand gezeichnet; `aoex diag export --docs` auf dieser Seite zeichnet sie neu, und die Flotten-Prüfung check-doc-diagrams schlägt bei einem veralteten Bild fehl.
- Die Begriffe: Ein DAG (gerichteter azyklischer Graph) hat Pfeile in eine Richtung und keinen Pfad, der zurückkommt — eine Karte, eine Build-Reihenfolge, eine Kette; ein DG (gerichteter Graph) darf einen haben — die Abhängigkeiten der Familien, ein Netzwerk, ein Zustandsautomat.

- Als UML-Komponente: was sie nutzt, wer sie nutzt, die Daemons, die sie mitliefert.

<!-- diag:view uml_component_estm -->
![UML: estm — Komponenten](docs/diagrams/types/uml_component_estm.svg)

- Die Anforderungen der Standards, denen ihre Funktionen dienen (SysML-Anforderungsdiagramm).

<!-- diag:view sysml_requirement_estm -->
![SysML: estm — die Anforderungen, denen sie dient](docs/diagrams/types/sysml_requirement_estm.svg)
