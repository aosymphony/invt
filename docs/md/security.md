---
kind: reference
topic: security
---

# The security table

*One row per node, VM and container of the estate: `aoex estm list security`, the GUI's Estate › Inventory › Security. Read only — no fixes; the rows offer the commands of the families that act.*

## The columns

| Column | Reads | Without it |
|---|---|---|
| certificates | the cert family's inventory (`$AO_DATA/cert/inventory/*.json`): the records naming the row, the earliest expiry | `unknown — needs cert` |
| secrets | the env and yaml files under `$AO_HOME/config`: a secret-named key holding a value, not a reference | `unknown — needs safe` |
| sudo | the node's sudoers (`/etc/sudoers`, its includes) from its collection | `unknown — <why it was not read>` |
| ports | the node's listening sockets (`ss -Htlnu`) against its active firewalld zones | `unknown — <why>` |
| four eyes | usrm's requirements (`requirements.yaml` beside the roles file, `$AO_HOME/config`), read as the router reads it (`usrl_lib::requirements`): production, the rules asking four eyes | `unknown — needs usrm` |
| patches | iclm's compliance report (`aoex iclm host compliance`): the errata the operating system of the node or VM lacks, by severity, with their CVEs; a VM is the host of its name | `unknown — needs iclm`, or why iclm did not judge it |
| break-glass | usrm's account store (`$AO_DATA/ao/users.toml`, `AO_USERS_FILE` overrides) as `aoex usrm show break-glass` sees it (`usrl_lib::break_glass::view`) | `unknown — needs usrm` |

## What each says

### certificates

- `valid`, `expiring` (within `estm.security.cert-warn-days`, 30 by default), `expired`, `none recorded`.
- A record names a row when its spec, its deploy targets or its served addresses carry the row's name.
- An expiring or expired certificate offers `cert renew certificate --id <spec>`.

### patches

- `none missing`, or how many errata are missing by severity and how many CVEs they fix; `--output json` names both (`errata`, `cves`).
- `critical` when one of them is, else `missing`; a row iclm has no inventory of is `unknown`, never `none missing`.
- A container has none: its image is patched by its next build.

### secrets

- The rule is safe's: a key whose name says secret (password, token, secret, api_key, private_key, passphrase, …) with a literal value; a reference (`safe://`, `env:`, `file:`, `vault:`), a path, an interpolation, a placeholder or a `<x>_file` key is none.
- Only the file and the key are shown, never a value.
- A node with a secret value offers `safe move secrets` as a dry run.

### sudo

- Every account and group with a rule; NOPASSWD ALL flagged (also through a command alias of ALL).
- `#includedir` / `@includedir` are followed; a file with a `.` or ending in `~` is skipped, as sudo does.
- The sudoers are root's to read: a collection by another account reads them through the node's read helper (below); without it the cell says `unknown` with the reason and how to install the helper.

### sudo through the read helper

| Part | Where | What |
|---|---|---|
| the helper | `/usr/local/libexec/ao-invt-sudoers-read` (root:root 0755; source `specs/deploy/host/ao-invt-sudoers-read`) | takes no arguments, changes nothing; prints `ao-invt-sudoers-read 1`, `visudo: ok` (or what `visudo -c` refused), then every file sudo reads from `/etc/sudoers` through its include directives, each line prefixed `\| ` |
| the publishing | `ao-invt-sudoers-read.service` (root, oneshot) from `ao-invt-sudoers-read.timer` (every 5 minutes) | runs the helper and writes its answer to `/run/ao-read/ao-invt-sudoers-read.out` (directory 0750, file 0640, `root:<the owner's group>`), renamed into place |
| the install | op/ao `fleet/nodes/install/invt-sudoers-ro.sh` | dry run by default, `--apply` as root; it starts the first reading, shows that the owner reads it and removes the sudoers rule an older kit wrote |

- The collector reads the published answer (estm.collect.readings) only when the files are not readable by its account.
- The collector gets no privilege: it runs as a step of the engine, whose units have `NoNewPrivileges` — `sudo` cannot work there, and no sudoers rule exists for it.
- A published answer older than 20 minutes is not taken: the cell is `unknown` with its age and the timer to look at.
- A login shell on a host that still has an older kit's rule falls back to `sudo -n <helper>`.
- The cell says how the sudoers were read (`via`) and visudo's verdict when it is not `ok`.
- No helper on the node: `unknown — … no read helper … — install the node kit's read-only helper …`; nothing published and sudo refusing it: `unknown` with sudo's words and the same hint.
- The helper never takes a path or a pattern: nothing the caller passes chooses what root reads (no `cat` with wildcards).

### ports

- `open and listening`: a port outside loopback that the zone opens (or every outside port when firewalld is not running).
- `behind the firewall`: listening outside loopback, not opened by the zone.
- `opened but nothing listens`: a zone's port with no listener.
- A trusted zone opens everything.
- A container's published ports are checked against its node's zone: published on loopback or not opened = not reachable from outside.

### four eyes

- `on`: the built-in rule of a production estate (a platform administrator's destructive command), and the rules of requirements.yaml asking four eyes.
- `off`: a laboratory estate (`production: false`) without such a rule.
- `unknown — <why>`: requirements.yaml is no valid requirements file (the router refuses it and counts the estate as production).

### break-glass

- `sealed`: nobody has logged in as the account since its seal.
- `open`: the seal is broken — the text says since when (usrm's `opened_at`).
- `disabled`: the account is disabled and would not open when it is needed.
- `missing`: the account is gone or holds the admin-users permission no more.
- `none`: no break-glass account is defined (`aoex usrm define break-glass`).
- `unknown — <why>`: the account store cannot be read here (its owner's mode, not mounted, not a store).
