---
kind: reference
topic: scripts
---

# INVT scripts

*The shell entry point of the inventory family and the shell forms of its cards. The commands themselves are in [`commands.md`](commands.md).*

## The entry point

- `scripts/aoex.sh` delegates every verb to the fleet driver: [the entry point](../../../ao/docs/md/scripts.md#the-entry-point).

```sh
scripts/aoex.sh invt test cli          # the shell scenario suite
scripts/aoex.sh invt example estate-tables
```

## The shell forms of the cards

- `scripts/wf/atomic/<command>.sh` — one standalone shell form per card of `specs/run/wf/atomic/` (9 of them): the compiled command as plain shell, for a host without the workflow engine.
- How the shell forms are made and run: [the shell forms of the cards](../../../ao/docs/md/scripts.md#the-shell-forms-of-the-cards-in-every-family).

| Script | Card |
|---|---|
| `check.classes.sh` | `check classes` |
| `collect.node.sh` | `collect node` |
| `get.policy.sh` | `get policy` |
| `import.findings.sh` | `import findings` |
| `list.containers.sh` | `list containers` |
| `list.platforms.sh` | `list platforms` |
| `list.security.sh` | `list security` |
| `list.vms.sh` | `list vms` |
| `set.policy.sh` | `set policy` |

## The stand-ins of the scenarios

- `specs/test/cli/fixtures/standins/` — `virsh`, `podman`, `sudo`, `ss`, `firewall-cmd` answering the collectors' read-only calls from `fixtures/estate/` and logging every call; a call that is not a read is refused.
