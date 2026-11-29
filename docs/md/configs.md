---
kind: reference
topic: configs
---

# INVT configuration

*The settings of the inventory family: the catalogue `specs/configs/settings.yaml` (`aoex cfgs help invt`). Every one lives in `$AO_HOME/config/invt/invt.env`; a value in the process environment wins; a change applies at the next command.*

## The store

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.estate.store` | `AO_INVT_ESTATE_STORE` | empty | the estate store's directory — vvft's and vcft's too; empty = the estate's store (`AO_ESTATE_STORE`, else this node's note `$AO_DATA/invt/estate-store`, else `$AO_DATA/cephfs/estate` where it is there), else this node alone; `none` = this node alone |

## The collectors

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.collect.libvirt` | `AO_INVT_COLLECT_LIBVIRT` | true | read the node's libvirt |
| `invt.collect.libvirt-uri` | `AO_INVT_COLLECT_LIBVIRT_URI` | `qemu:///system` | the libvirt connection read |
| `invt.collect.podman` | `AO_INVT_COLLECT_PODMAN` | true | read the node's Podman, rootless and rootful |
| `invt.collect.system-podman` | `AO_INVT_COLLECT_SYSTEM_PODMAN` | `sudo` | the rootful Podman, for `collect` and for vcft on the node: `sudo` (the read-only sudoers rule), `socket`, `off` |
| `invt.collect.security` | `AO_INVT_COLLECT_SECURITY` | true | read the sudoers, the listening ports, the firewall zone |
| `invt.collect.interval` | `AO_INVT_COLLECT_INTERVAL` | `5m` | how often every node collects itself (a duration: `300`, `90s`, `5m`, `1h`, `1h30m`); a collection older than 3 × it is stale; the schedule `invt-collect` fires at it ([`schedules.md`](schedules.md)) |
| `invt.collect.sudoers-helper` | `AO_INVT_COLLECT_SUDOERS_HELPER` | `/usr/local/libexec/ao-invt-sudoers-read` | the node's read-only sudoers helper whose published answer is read when the sudoers are not readable (a login shell may still run `sudo -n <helper>`); empty = none ([`security.md`](security.md#sudo-through-the-read-helper)) |
| `invt.collect.readings` | `AO_INVT_COLLECT_READINGS` | `/run/ao-read` | where the node publishes the helper's answer (`<helper's name>.out`, the kit's root unit + timer); one older than 20 minutes is not taken |

## The classes

- The classes are the estate's, one set: vvft and vcft read them through invt; their old names (`vvft.class.*.nodes`, `.spread`, `vcft.class.*.acts`, `.match`, `.nodes`) are read this release only ([`inventory.md`](inventory.md#the-old-setting-names)).

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.class.lab.nodes`, `invt.class.test.nodes`, `invt.class.infra.nodes` | `AO_INVT_CLASS_LAB_NODES`, `_TEST_NODES`, `_INFRA_NODES` | `all` | the nodes a row of the class may run on; vvft refuses to place a VM elsewhere |
| `invt.class.service.nodes` | `AO_INVT_CLASS_SERVICE_NODES` | `all` | the nodes a service row may run on; `!<node>` excludes one |
| `invt.class.lab.spread`, `invt.class.test.spread` | `AO_INVT_CLASS_LAB_SPREAD`, `_TEST_SPREAD` | `any` | `nodes`: not every VM of the class on one node |
| `invt.class.service.acts`, `invt.class.lab.acts`, `invt.class.test.acts` | `AO_INVT_CLASS_SERVICE_ACTS`, `_LAB_ACTS`, `_TEST_ACTS` | `all` | what vcft does on a container of the class and what its rows offer: none, restart, all |
| `invt.class.service.spread` | `AO_INVT_CLASS_SERVICE_SPREAD` | `nodes` | the service VMs spread over the nodes, each service placed on a second node; `any` = neither rule |
| `invt.class.service.single-node-fail` | `AO_INVT_CLASS_SERVICE_SINGLE_NODE_FAIL` | `ao02` | the nodes (comma-separated) where a service with no placement on another node is a FAIL; elsewhere a WARN; empty = WARN everywhere |
| `invt.class.infra.acts` | `AO_INVT_CLASS_INFRA_ACTS` | `none` | what an infra row offers: none (read only), restart, all |
| `invt.class.infra.match` | `AO_INVT_CLASS_INFRA_MATCH` | Ceph, Keycloak, Pomerium, RustFS, pg_auto_failover names and images | containers recognised as AO's infrastructure |
| `invt.class.service.match` | `AO_INVT_CLASS_SERVICE_MATCH` | `ao-*` | containers recognised as a service |
| `invt.class.test.match` | `AO_INVT_CLASS_TEST_MATCH` | kind and k3s nodes, `aodb-*` | containers recognised as a test lab |

## The security table

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.security.cert-warn-days` | `AO_INVT_SECURITY_CERT_WARN_DAYS` | 30 | a certificate expiring within this many days is `expiring` |

## Read by invt, owned by other families

- The cert inventory: `$AO_DATA/cert/inventory/`.
- user's requirements: `requirements.yaml` beside the roles file (`AO_ROLES_FILE`, else `$AO_HOME/config/roles.yaml`); the account store: `AO_USERS_FILE`, else `$AO_DATA/ao/users.toml` — both read through user-lib.
- The registries vvft and vcft kept before, until `import registry` takes them over: `vvft/platforms.yaml`, `vcft/platforms.yaml` in the estate store; a single node's `$AO_HOME/config/vvft/platforms.yaml` (`AO_VVFT_PLATFORMS_FILE`), `$AO_HOME/config/vcft/engines.yaml` (`AO_VCFT_ENGINES_FILE`).
- The old setting names in `$AO_HOME/config/vvft/vvft.env` and `$AO_HOME/config/vcft/vcft.env`, this release only ([`inventory.md`](inventory.md#the-old-setting-names)).
- The node's sudoers: `/etc/sudoers` (`AO_INVT_SUDOERS` names another file, the scenarios' fixture), else through the read helper; the helper's test mode reads `AO_INVT_SUDOERS_READ_MAIN` when it does not run as root.
- cfgs has no duration or list type: `invt.collect.interval` is a string of the duration grammar (a value that does not hold counts as `5m`), `invt.class.service.single-node-fail` a comma-separated string, like `invt.class.service.nodes`.

<!-- GENERATED by ao-ao/scripts/build/gen-firewall-docs.py — do not edit; source: specs/deploy/host/ports.yaml -->
## Firewall configuration

The ports the invt family listens on, and what opens them.
The zone, the GUI and REST port blocks, the services `ao-gui` and `ao-api`, and opening or checking a port by hand are the same for every family: [the fleet's firewall](../../../ao/docs/md/firewall.md).

| port | proto | what | binds by default | opened by |
|---|---|---|---|---|
| 7885 | tcp | the GUI (its port P in `$AO_DATA/ao/fgui-ports.map`) | 127.0.0.1 (`AO_FGUI_HOST`) | service `ao-gui` |

- 7885 is the reference host's value of P.
<!-- END GENERATED firewall -->
