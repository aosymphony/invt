---
kind: reference
topic: configs
---

# ESTM configuration

*The settings of the inventory family: the catalogue `specs/configs/settings.yaml` (`aoex cfgs help estm`). Every one lives in `$AO_HOME/config/estm/estm.env`; a value in the process environment wins; a change applies at the next command.*

## The store

| Setting | Environment | Default | What |
|---|---|---|---|
| `estm.estate.store` | `AO_ESTM_ESTATE_STORE` | empty | the estate store's directory — vvft's and vcft's too; empty = the estate's store (`AO_ESTATE_STORE`, else this node's note `$AO_DATA/estm/estate-store`, else `$AO_DATA/cephfs/estate` where it is there), else this node alone; `none` = this node alone |
| `estm.history.keep` | `AO_ESTM_HISTORY_KEEP` | `90d` | how long the history of the rows is kept (`list changes`, `show history`); a source's older records are deleted when it writes its next one |
| `estm.events.enabled` | `AO_ESTM_EVENTS_ENABLED` | true | hand every recorded change to the notifier (ntfr): `estm.row.appeared`, `vanished`, `changed`, `estm.security.changed` |
| `estm.events.max` | `AO_ESTM_EVENTS_MAX` | 20 | more changes in one write than this: one notice `estm.rows.changed` that counts them |

## The collectors

| Setting | Environment | Default | What |
|---|---|---|---|
| `estm.collect.libvirt` | `AO_ESTM_COLLECT_LIBVIRT` | true | read the node's libvirt |
| `estm.collect.libvirt-uri` | `AO_ESTM_COLLECT_LIBVIRT_URI` | `qemu:///system` | the libvirt connection read |
| `estm.collect.podman` | `AO_ESTM_COLLECT_PODMAN` | true | read the node's Podman, rootless and rootful |
| `estm.collect.system-podman` | `AO_ESTM_COLLECT_SYSTEM_PODMAN` | `sudo` | the rootful Podman, for `collect` and for vcft on the node: `sudo` (the read-only sudoers rule), `socket`, `off` |
| `estm.collect.hypervisors` | `AO_ESTM_COLLECT_HYPERVISORS` | `off` | which registered VM platforms beyond the own nodes `collect node` reads through vvft: `off`, `reach` (those whose reach is this node), `all` |
| `estm.collect.vvft-program` | `AO_ESTM_COLLECT_VVFT_PROGRAM` | empty | the program of vvft's reads; empty = `aoex vvft` |
| `estm.collect.kubernetes` | `AO_ESTM_COLLECT_KUBERNETES` | empty | the Kubernetes clusters this node reads through their API: `name=<kubeconfig>`, comma separated (a viewer account: get and list on nodes and pods); one node per cluster |
| `estm.collect.kubectl` | `AO_ESTM_COLLECT_KUBECTL` | empty | the kubectl program; empty = kubectl on PATH |
| `estm.collect.security` | `AO_ESTM_COLLECT_SECURITY` | true | read the sudoers, the listening ports, the firewall zone |
| `estm.collect.interval` | `AO_ESTM_COLLECT_INTERVAL` | `5m` | how often every node collects itself (a duration: `300`, `90s`, `5m`, `1h`, `1h30m`); a collection older than 3 × it is stale; the schedule `estm-collect` fires at it ([`schedules.md`](schedules.md)) |
| `estm.collect.sudoers-helper` | `AO_ESTM_COLLECT_SUDOERS_HELPER` | `/usr/local/libexec/ao-invt-sudoers-read` | the node's read-only sudoers helper whose published answer is read when the sudoers are not readable (a login shell may still run `sudo -n <helper>`); empty = none ([`security.md`](security.md#sudo-through-the-read-helper)) |
| `estm.collect.readings` | `AO_ESTM_COLLECT_READINGS` | `/run/ao-read` | where the node publishes the helper's answer (`<helper's name>.out`, the kit's root unit + timer); one older than 20 minutes is not taken |

## The classes

- The classes are the estate's, one set: vvft and vcft read them through estm; their old names (`vvft.class.*.nodes`, `.spread`, `vcft.class.*.acts`, `.match`, `.nodes`) are read this release only ([`inventory.md`](inventory.md#the-old-setting-names)).

| Setting | Environment | Default | What |
|---|---|---|---|
| `estm.class.lab.nodes`, `estm.class.test.nodes`, `estm.class.infra.nodes` | `AO_ESTM_CLASS_LAB_NODES`, `_TEST_NODES`, `_INFRA_NODES` | `all` | the nodes a row of the class may run on; vvft refuses to place a VM elsewhere |
| `estm.class.service.nodes` | `AO_ESTM_CLASS_SERVICE_NODES` | `all` | the nodes a service row may run on; `!<node>` excludes one |
| `estm.class.lab.spread`, `estm.class.test.spread` | `AO_ESTM_CLASS_LAB_SPREAD`, `_TEST_SPREAD` | `any` | `nodes`: not every VM of the class on one node |
| `estm.class.service.acts`, `estm.class.lab.acts`, `estm.class.test.acts` | `AO_ESTM_CLASS_SERVICE_ACTS`, `_LAB_ACTS`, `_TEST_ACTS` | `all` | what vcft does on a container of the class and what its rows offer: none, restart, all |
| `estm.class.service.spread` | `AO_ESTM_CLASS_SERVICE_SPREAD` | `nodes` | the service VMs spread over the nodes, each service placed on a second node; `any` = neither rule |
| `estm.class.service.single-node-fail` | `AO_ESTM_CLASS_SERVICE_SINGLE_NODE_FAIL` | `ao02` | the nodes (comma-separated) where a service with no placement on another node is a FAIL; elsewhere a WARN; empty = WARN everywhere |
| `estm.class.infra.acts` | `AO_ESTM_CLASS_INFRA_ACTS` | `none` | what an infra row offers: none (read only), restart, all |
| `estm.class.infra.match` | `AO_ESTM_CLASS_INFRA_MATCH` | Ceph, Keycloak, Pomerium, RustFS, pg_auto_failover names and images | containers recognised as AO's infrastructure |
| `estm.class.service.match` | `AO_ESTM_CLASS_SERVICE_MATCH` | `ao-*` | containers recognised as a service |
| `estm.class.test.match` | `AO_ESTM_CLASS_TEST_MATCH` | kind and k3s nodes, `aodb-*` | containers recognised as a test lab |

## The security table

| Setting | Environment | Default | What |
|---|---|---|---|
| `estm.security.cert-warn-days` | `AO_ESTM_SECURITY_CERT_WARN_DAYS` | 30 | a certificate expiring within this many days is `expiring` |
| `estm.scope.listings` | `AO_ESTM_SCOPE_LISTINGS` | `off` | `organisation`: an account sees the rows of its organisation (usrm's), the estate's accounts every row |
| `estm.scope.estate-accounts` | `AO_ESTM_SCOPE_ESTATE_ACCOUNTS` | `aoadm,root` | the accounts that see every row when the listings are scoped |
| `estm.report.keep` | `AO_ESTM_REPORT_KEEP` | `30` | how many reports of each saved query `send report` keeps (the newest); 0 = all |
| `estm.rules.file` | `AO_ESTM_RULES_FILE` | empty | the declared rules, placements and expected rows `check classes` holds the rows to; empty = `$AO_HOME/config/estm/rules.yaml` |

## Read by estm, owned by other families

- The cert inventory: `$AO_DATA/cert/inventory/`.
- user's requirements: `requirements.yaml` beside the roles file (`AO_ROLES_FILE`, else `$AO_HOME/config/roles.yaml`); the account store: `AO_USERS_FILE`, else `$AO_DATA/ao/users.toml` — both read through usrl-lib.
- The registries vvft and vcft kept before, until `import registry` takes them over: `vvft/platforms.yaml`, `vcft/platforms.yaml` in the estate store; a single node's `$AO_HOME/config/vvft/platforms.yaml` (`AO_VVFT_PLATFORMS_FILE`), `$AO_HOME/config/vcft/engines.yaml` (`AO_VCFT_ENGINES_FILE`).
- The old setting names in `$AO_HOME/config/vvft/vvft.env` and `$AO_HOME/config/vcft/vcft.env`, this release only ([`inventory.md`](inventory.md#the-old-setting-names)).
- The node's sudoers: `/etc/sudoers` (`AO_ESTM_SUDOERS` names another file, the scenarios' fixture), else through the read helper; the helper's test mode reads `AO_ESTM_SUDOERS_READ_MAIN` when it does not run as root.
- cfgs has no duration or list type: `estm.collect.interval` is a string of the duration grammar (a value that does not hold counts as `5m`), `estm.class.service.single-node-fail` a comma-separated string, like `estm.class.service.nodes`.

<!-- GENERATED by ao-ao/scripts/build/gen-firewall-docs.py — do not edit; source: specs/deploy/host/ports.yaml -->
## Firewall configuration

The ports the estm family listens on, and what opens them.
The zone, the GUI and REST port blocks, the services `ao-gui` and `ao-api`, and opening or checking a port by hand are the same for every family: [the fleet's firewall](../../../ao/docs/md/firewall.md).

| port | proto | what | binds by default | opened by |
|---|---|---|---|---|
| 7885 | tcp | the GUI (its port P in `$AO_DATA/ao/guip-ports.map`) | 127.0.0.1 (`AO_GUIP_HOST`) | service `ao-gui` |

- 7885 is the reference host's value of P.
<!-- END GENERATED firewall -->
