---
kind: reference
topic: security
translated_from: {source: md/security.md, sha256: 5d280c0c700db913e8afd0d04a73b16ed25bc84f1450d1a0d01ff8e54ab9369a, lang: de}
---

# Die Sicherheitstabelle

*Eine Zeile je Knoten, VM und Container des Bestands: `aoex estm list security`, in der GUI Estate › Inventory › Security. Nur lesend — keine Korrekturen; die Zeilen bieten die Kommandos der Familien an, die handeln.*

## Die Spalten

| Spalte | Liest | Ohne das |
|---|---|---|
| Zertifikate | das Inventar der Familie cert (`$AO_DATA/cert/inventory/*.json`): die Datensätze, die die Zeile nennen, der früheste Ablauf | `unknown — needs cert` |
| Secrets | die env- und yaml-Dateien unter `$AO_HOME/config`: ein Schlüssel mit Secret-Namen, der einen Wert hält, keine Referenz | `unknown — needs safe` |
| sudo | die sudoers des Knotens (`/etc/sudoers`, seine Includes) aus seiner Erfassung | `unknown — <why it was not read>` |
| Ports | die lauschenden Sockets des Knotens (`ss -Htlnu`) gegen seine aktiven firewalld-Zonen | `unknown — <why>` |
| Vier-Augen-Prinzip | die Anforderungen von usrm (`requirements.yaml` neben der Rollendatei, `$AO_HOME/config`), gelesen, wie der Router sie liest (`usrl_lib::requirements`): Produktion, die Regeln, die vier Augen verlangen | `unknown — needs usrm` |
| Break-Glass | der Kontenspeicher von usrm (`$AO_DATA/ao/users.toml`, `AO_USERS_FILE` hat Vorrang), wie `aoex usrm show break-glass` ihn sieht (`usrl_lib::break_glass::view`) | `unknown — needs usrm` |

## Was jede sagt

### Zertifikate

- `valid`, `expiring` (innerhalb von `estm.security.cert-warn-days`, standardmäßig 30), `expired`, `none recorded`.
- Ein Datensatz nennt eine Zeile, wenn seine Spezifikation, seine Auslieferungsziele oder seine bedienten Adressen den Namen der Zeile tragen.
- Ein ablaufendes oder abgelaufenes Zertifikat bietet `cert renew certificate --id <spec>` an.

### Secrets

- Die Regel ist die von safe: ein Schlüssel, dessen Name Secret sagt (password, token, secret, api_key, private_key, passphrase, …), mit einem wörtlichen Wert; eine Referenz (`safe://`, `env:`, `file:`, `vault:`), ein Pfad, eine Interpolation, ein Platzhalter oder ein Schlüssel `<x>_file` ist keines.
- Nur die Datei und der Schlüssel werden gezeigt, nie ein Wert.
- Ein Knoten mit einem Secret-Wert bietet `safe move secrets` als Probelauf an.

### sudo

- Jedes Konto und jede Gruppe mit einer Regel; NOPASSWD ALL markiert (auch über einen Kommando-Alias von ALL).
- `#includedir` / `@includedir` werden verfolgt; eine Datei mit einem `.` oder am Ende `~` wird übersprungen, wie sudo es tut.
- Die sudoers darf nur root lesen: Eine Erfassung durch ein anderes Konto liest sie über den Lesehelfer des Knotens (unten); ohne ihn sagt die Zelle `unknown` mit dem Grund und wie man den Helfer installiert.

### sudo über den Lesehelfer

| Teil | Wo | Was |
|---|---|---|
| der Helfer | `/usr/local/libexec/ao-invt-sudoers-read` (root:root 0755; Quelle `specs/deploy/host/ao-invt-sudoers-read`) | nimmt keine Argumente, ändert nichts; gibt `ao-invt-sudoers-read 1`, `visudo: ok` (oder was `visudo -c` abgelehnt hat) aus, dann jede Datei, die sudo ab `/etc/sudoers` über dessen Include-Anweisungen liest, jede Zeile mit dem Präfix `\| ` |
| die Veröffentlichung | `ao-invt-sudoers-read.service` (root, oneshot) durch `ao-invt-sudoers-read.timer` (alle 5 Minuten) | führt den Helfer aus und schreibt seine Antwort nach `/run/ao-read/ao-invt-sudoers-read.out` (Verzeichnis 0750, Datei 0640, `root:<the owner's group>`), durch Umbenennen an ihren Platz |
| die Installation | op/ao `fleet/nodes/install/invt-sudoers-ro.sh` | standardmäßig ein Probelauf, `--apply` als root; sie startet die erste Lesung, zeigt, dass der Eigentümer sie liest, und entfernt die sudoers-Regel, die ein älteres Kit geschrieben hat |

- Der Kollektor liest die veröffentlichte Antwort (estm.collect.readings) nur, wenn die Dateien für sein Konto nicht lesbar sind.
- Der Kollektor bekommt kein Vorrecht: Er läuft als Schritt der Engine, deren Units `NoNewPrivileges` haben — `sudo` kann dort nicht arbeiten, und für ihn gibt es keine sudoers-Regel.
- Eine veröffentlichte Antwort, die älter als 20 Minuten ist, wird nicht genommen: Die Zelle ist `unknown` mit ihrem Alter und dem Timer, nach dem man sehen soll.
- Eine Login-Shell auf einem Host, der noch die Regel eines älteren Kits hat, weicht auf `sudo -n <helper>` aus.
- Die Zelle sagt, wie die sudoers gelesen wurden (`via`), und das Urteil von visudo, wenn es nicht `ok` ist.
- Kein Helfer auf dem Knoten: `unknown — … no read helper … — install the node kit's read-only helper …`; nichts veröffentlicht und von sudo abgelehnt: `unknown` mit den Worten von sudo und demselben Hinweis.
- Der Helfer nimmt nie einen Pfad oder ein Muster: Nichts, was der Aufrufer übergibt, wählt aus, was root liest (kein `cat` mit Platzhaltern).

### Ports

- `open and listening`: ein Port außerhalb des Loopbacks, den die Zone öffnet (oder jeder äußere Port, wenn firewalld nicht läuft).
- `behind the firewall`: lauscht außerhalb des Loopbacks, von der Zone nicht geöffnet.
- `opened but nothing listens`: ein Port der Zone ohne Lauscher.
- Eine vertrauenswürdige Zone öffnet alles.
- Die veröffentlichten Ports eines Containers werden gegen die Zone seines Knotens geprüft: auf dem Loopback veröffentlicht oder nicht geöffnet = von außen nicht erreichbar.

### Vier-Augen-Prinzip

- `on`: die eingebaute Regel eines Produktionsbestands (das zerstörende Kommando eines Plattformadministrators) und die Regeln von requirements.yaml, die vier Augen verlangen.
- `off`: ein Laborbestand (`production: false`) ohne eine solche Regel.
- `unknown — <why>`: requirements.yaml ist keine gültige Anforderungsdatei (der Router lehnt sie ab und zählt den Bestand als Produktion).

### Break-Glass

- `sealed`: Seit seiner Versiegelung hat sich niemand als das Konto angemeldet.
- `open`: Das Siegel ist gebrochen — der Text sagt, seit wann (`opened_at` von usrm).
- `disabled`: Das Konto ist deaktiviert und würde sich nicht öffnen, wenn man es braucht.
- `missing`: Das Konto ist weg oder hält das Recht admin-users nicht mehr.
- `none`: Kein Break-Glass-Konto ist definiert (`aoex usrm define break-glass`).
- `unknown — <why>`: Der Kontenspeicher lässt sich hier nicht lesen (die Rechte seines Eigentümers, nicht eingehängt, kein Speicher).
