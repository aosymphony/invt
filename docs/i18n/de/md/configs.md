---
kind: reference
topic: configs
translated_from: {source: md/configs.md, sha256: 2e50f13f990f631462c9dced4ef9b853466dcea8202afd0faf5e956070712e47, lang: de}
---

# ESTM-Konfiguration

*Die Einstellungen der Inventarfamilie: der Katalog `specs/configs/settings.yaml` (`aoex cfgs help estm`). Jede steht in `$AO_HOME/config/estm/estm.env`; ein Wert in der Prozessumgebung gewinnt; eine Änderung gilt ab dem nächsten Kommando.*

## Der Speicher

| Einstellung | Umgebung | Standard | Was |
|---|---|---|---|
| `estm.estate.store` | `AO_ESTM_ESTATE_STORE` | leer | das Verzeichnis des Bestandsspeichers — auch das von vvft und vcft; leer = der Speicher des Bestands (`AO_ESTATE_STORE`, sonst die Notiz dieses Knotens `$AO_DATA/estm/estate-store`, sonst `$AO_DATA/cephfs/estate`, wo es da ist), sonst dieser Knoten allein; `none` = dieser Knoten allein |
| `estm.history.keep` | `AO_ESTM_HISTORY_KEEP` | `90d` | wie lange die Historie der Zeilen aufbewahrt wird (`list changes`, `show history`); die älteren Datensätze einer Quelle werden gelöscht, wenn sie ihren nächsten schreibt |
| `estm.events.enabled` | `AO_ESTM_EVENTS_ENABLED` | true | jede aufgezeichnete Änderung an den Benachrichtiger (ntfr) geben: `estm.row.appeared`, `vanished`, `changed`, `estm.security.changed` |
| `estm.events.max` | `AO_ESTM_EVENTS_MAX` | 20 | mehr Änderungen in einem Schreibvorgang als das: eine Meldung `estm.rows.changed`, die sie zählt |

## Die Kollektoren

| Einstellung | Umgebung | Standard | Was |
|---|---|---|---|
| `estm.collect.libvirt` | `AO_ESTM_COLLECT_LIBVIRT` | true | das libvirt des Knotens lesen |
| `estm.collect.libvirt-uri` | `AO_ESTM_COLLECT_LIBVIRT_URI` | `qemu:///system` | die gelesene libvirt-Verbindung |
| `estm.collect.podman` | `AO_ESTM_COLLECT_PODMAN` | true | das Podman des Knotens lesen, rootless und rootful |
| `estm.collect.system-podman` | `AO_ESTM_COLLECT_SYSTEM_PODMAN` | `sudo` | das rootful Podman, für `collect` und für vcft auf dem Knoten: `sudo` (die nur lesende sudoers-Regel), `socket`, `off` |
| `estm.collect.hypervisors` | `AO_ESTM_COLLECT_HYPERVISORS` | `off` | welche registrierten VM-Plattformen außerhalb der eigenen Knoten `collect node` über vvft liest: `off`, `reach` (die, die über diesen Knoten erreicht werden), `all` |
| `estm.collect.vvft-program` | `AO_ESTM_COLLECT_VVFT_PROGRAM` | leer | das Programm für die Lesezugriffe von vvft; leer = `aoex vvft` |
| `estm.collect.kubernetes` | `AO_ESTM_COLLECT_KUBERNETES` | leer | die Kubernetes-Cluster, die dieser Knoten über ihre API liest: `name=<kubeconfig>`, durch Kommas getrennt (ein Viewer-Konto: get und list auf Knoten und Pods); ein Knoten je Cluster |
| `estm.collect.kubectl` | `AO_ESTM_COLLECT_KUBECTL` | leer | das Programm kubectl; leer = kubectl im PATH |
| `estm.collect.security` | `AO_ESTM_COLLECT_SECURITY` | true | die sudoers, die lauschenden Ports, die Firewall-Zone lesen |
| `estm.collect.interval` | `AO_ESTM_COLLECT_INTERVAL` | `5m` | wie oft jeder Knoten sich selbst erfasst (eine Dauer: `300`, `90s`, `5m`, `1h`, `1h30m`); eine Erfassung, die älter als 3 × das ist, ist veraltet; der Zeitplan `estm-collect` löst in diesem Takt aus ([`schedules.md`](schedules.md)) |
| `estm.collect.sudoers-helper` | `AO_ESTM_COLLECT_SUDOERS_HELPER` | `/usr/local/libexec/ao-invt-sudoers-read` | der nur lesende sudoers-Helfer des Knotens, dessen veröffentlichte Antwort gelesen wird, wenn die sudoers nicht lesbar sind (eine Login-Shell darf weiterhin `sudo -n <helper>` ausführen); leer = keiner ([`security.md`](security.md#sudo-through-the-read-helper)) |
| `estm.collect.readings` | `AO_ESTM_COLLECT_READINGS` | `/run/ao-read` | wo der Knoten die Antwort des Helfers veröffentlicht (`<helper's name>.out`, die root-Unit und der Timer des Kits); eine, die älter als 20 Minuten ist, wird nicht genommen |

## Die Klassen

- Die Klassen gehören dem Bestand, ein Satz: vvft und vcft lesen sie über estm; ihre alten Namen (`vvft.class.*.nodes`, `.spread`, `vcft.class.*.acts`, `.match`, `.nodes`) werden nur in diesem Release gelesen ([`inventory.md`](inventory.md#the-old-setting-names)).

| Einstellung | Umgebung | Standard | Was |
|---|---|---|---|
| `estm.class.lab.nodes`, `estm.class.test.nodes`, `estm.class.infra.nodes` | `AO_ESTM_CLASS_LAB_NODES`, `_TEST_NODES`, `_INFRA_NODES` | `all` | die Knoten, auf denen eine Zeile der Klasse laufen darf; vvft weigert sich, eine VM woanders zu platzieren |
| `estm.class.service.nodes` | `AO_ESTM_CLASS_SERVICE_NODES` | `all` | die Knoten, auf denen eine Dienst-Zeile laufen darf; `!<node>` schließt einen aus |
| `estm.class.lab.spread`, `estm.class.test.spread` | `AO_ESTM_CLASS_LAB_SPREAD`, `_TEST_SPREAD` | `any` | `nodes`: nicht jede VM der Klasse auf einem Knoten |
| `estm.class.service.acts`, `estm.class.lab.acts`, `estm.class.test.acts` | `AO_ESTM_CLASS_SERVICE_ACTS`, `_LAB_ACTS`, `_TEST_ACTS` | `all` | was vcft mit einem Container der Klasse tut und was seine Zeilen anbieten: none, restart, all |
| `estm.class.service.spread` | `AO_ESTM_CLASS_SERVICE_SPREAD` | `nodes` | die Dienst-VMs über die Knoten verteilt, jeder Dienst auf einem zweiten Knoten platziert; `any` = keine der beiden Regeln |
| `estm.class.service.single-node-fail` | `AO_ESTM_CLASS_SERVICE_SINGLE_NODE_FAIL` | `ao02` | die Knoten (durch Kommas getrennt), auf denen ein Dienst ohne Platzierung auf einem anderen Knoten ein FAIL ist; sonst ein WARN; leer = überall WARN |
| `estm.class.infra.acts` | `AO_ESTM_CLASS_INFRA_ACTS` | `none` | was eine Infra-Zeile anbietet: none (nur lesend), restart, all |
| `estm.class.infra.match` | `AO_ESTM_CLASS_INFRA_MATCH` | Namen und Images von Ceph, Keycloak, Pomerium, RustFS, pg_auto_failover | Container, die als Infrastruktur von AO erkannt werden |
| `estm.class.service.match` | `AO_ESTM_CLASS_SERVICE_MATCH` | `ao-*` | Container, die als Dienst erkannt werden |
| `estm.class.test.match` | `AO_ESTM_CLASS_TEST_MATCH` | Knoten von kind und k3s, `aodb-*` | Container, die als Testlabor erkannt werden |

## Die Sicherheitstabelle

| Einstellung | Umgebung | Standard | Was |
|---|---|---|---|
| `estm.security.cert-warn-days` | `AO_ESTM_SECURITY_CERT_WARN_DAYS` | 30 | ein Zertifikat, das innerhalb so vieler Tage abläuft, ist `expiring` |
| `estm.scope.listings` | `AO_ESTM_SCOPE_LISTINGS` | `off` | `organisation`: Ein Konto sieht die Zeilen seiner Organisation (der von usrm), die Konten des Bestands jede Zeile |
| `estm.scope.estate-accounts` | `AO_ESTM_SCOPE_ESTATE_ACCOUNTS` | `aoadm,root` | die Konten, die jede Zeile sehen, wenn die Auflistungen eingeschränkt sind |
| `estm.report.keep` | `AO_ESTM_REPORT_KEEP` | `30` | wie viele Berichte jeder gespeicherten Abfrage `send report` behält (die neuesten); 0 = alle |
| `estm.rules.file` | `AO_ESTM_RULES_FILE` | leer | die deklarierten Regeln, Platzierungen und erwarteten Zeilen, an denen `check classes` die Zeilen misst; leer = `$AO_HOME/config/estm/rules.yaml` |

## Von estm gelesen, im Besitz anderer Familien

- Das Inventar von cert: `$AO_DATA/cert/inventory/`.
- Die Anforderungen von usrm: `requirements.yaml` neben der Rollendatei (`AO_ROLES_FILE`, sonst `$AO_HOME/config/roles.yaml`); der Kontenspeicher: `AO_USERS_FILE`, sonst `$AO_DATA/ao/users.toml` — beide über usrl-lib gelesen.
- Die Registries, die vvft und vcft vorher hielten, bis `import registry` sie übernimmt: `vvft/platforms.yaml`, `vcft/platforms.yaml` im Bestandsspeicher; auf einem einzelnen Knoten `$AO_HOME/config/vvft/platforms.yaml` (`AO_VVFT_PLATFORMS_FILE`), `$AO_HOME/config/vcft/engines.yaml` (`AO_VCFT_ENGINES_FILE`).
- Die alten Einstellungsnamen in `$AO_HOME/config/vvft/vvft.env` und `$AO_HOME/config/vcft/vcft.env`, nur in diesem Release ([`inventory.md`](inventory.md#the-old-setting-names)).
- Die sudoers des Knotens: `/etc/sudoers` (`AO_ESTM_SUDOERS` nennt eine andere Datei, die Fixture der Szenarien), sonst über den Lesehelfer; der Testmodus des Helfers liest `AO_ESTM_SUDOERS_READ_MAIN`, wenn er nicht als root läuft.
- cfgs hat keinen Typ für Dauer oder Liste: `estm.collect.interval` ist eine Zeichenkette der Dauer-Grammatik (ein Wert, der nicht hält, zählt als `5m`), `estm.class.service.single-node-fail` eine durch Kommas getrennte Zeichenkette, wie `estm.class.service.nodes`.

## Firewall-Konfiguration

Die Ports, auf denen die Familie estm lauscht, und was sie öffnet.
Die Zone, die Portblöcke für GUI und REST, die Dienste `ao-gui` und `ao-api` und das Öffnen oder Prüfen eines Ports von Hand sind für jede Familie gleich: [die Firewall der Flotte](../../../ao/docs/md/firewall.md).

| Port | Protokoll | was | bindet standardmäßig an | geöffnet durch |
|---|---|---|---|---|
| 7885 | tcp | die GUI (ihr Port P in `$AO_DATA/ao/guip-ports.map`) | 127.0.0.1 (`AO_GUIP_HOST`) | Dienst `ao-gui` |

- 7885 ist der Wert von P auf dem Referenzhost.
