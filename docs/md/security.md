---
kind: reference
topic: security
---

# The security table

*One row per node, VM and container of the estate: `aoex invt list security`, the GUI's Estate › Inventory › Security. Read only — no fixes; the rows offer the commands of the families that act.*

## The columns

| Column | Reads | Without it |
|---|---|---|
| certificates | the cert family's inventory (`$AO_DATA/cert/inventory/*.json`): the records naming the row, the earliest expiry | `unknown — needs cert` |
| secrets | the env and yaml files under `$AO_HOME/config`: a secret-named key holding a value, not a reference | `unknown — needs safe` |
| sudo | the node's sudoers (`/etc/sudoers`, its includes) from its collection | `unknown — <why it was not read>` |
| ports | the node's listening sockets (`ss -Htlnu`) against its active firewalld zones | `unknown — <why>` |
| four eyes | user's requirements (`$AO_HOME/config/requirements.yaml`): production, the rules asking four eyes | `unknown — needs user` |
| break-glass | the account store's `[break_glass]` (`AO_USERS_FILE`, else `$AO_HOME/config/users.toml`) | `unknown — needs user` |

## What each says

### certificates

- `valid`, `expiring` (within `invt.security.cert-warn-days`, 30 by default), `expired`, `none recorded`.
- A record names a row when its spec, its deploy targets or its served addresses carry the row's name.
- An expiring or expired certificate offers `cert renew certificate --id <spec>`.

### secrets

- The rule is safe's: a key whose name says secret (password, token, secret, api_key, private_key, passphrase, …) with a literal value; a reference (`safe://`, `env:`, `file:`, `vault:`), a path, an interpolation, a placeholder or a `<x>_file` key is none.
- Only the file and the key are shown, never a value.
- A node with a secret value offers `safe move secrets` as a dry run.

### sudo

- Every account and group with a rule; NOPASSWD ALL flagged (also through a command alias of ALL).
- `#includedir` / `@includedir` are followed; a file with a `.` or ending in `~` is skipped, as sudo does.
- The sudoers are root's to read: a collection by another account says `unknown` with the reason.

### ports

- `open and listening`: a port outside loopback that the zone opens (or every outside port when firewalld is not running).
- `behind the firewall`: listening outside loopback, not opened by the zone.
- `opened but nothing listens`: a zone's port with no listener.
- A trusted zone opens everything.
- A container's published ports are checked against its node's zone: published on loopback or not opened = not reachable from outside.

### four eyes

- `on`: the built-in rule of a production estate (a platform administrator's destructive command), and the rules of requirements.yaml asking four eyes.
- `off`: a laboratory estate (`production: false`) without such a rule.

### break-glass

- `sealed`, `open` (the seal is broken), `unsealed`, `none`.
