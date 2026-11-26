---
kind: reference
topic: configs
---

# INVT configuration

*The settings of the inventory family: the catalogue `specs/configs/settings.yaml` (`aoex cfgs help invt`). Every one lives in `$AO_HOME/config/invt/invt.env`; a value in the process environment wins; a change applies at the next command.*

## The store

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.estate.store` | `AO_INVT_ESTATE_STORE` | empty | the estate store's directory; empty = the estate's store (`AO_ESTATE_STORE`, else `$AO_DATA/cephfs/estate` where it is there), else this node alone; `none` = this node alone |

## The collectors

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.collect.libvirt` | `AO_INVT_COLLECT_LIBVIRT` | true | read the node's libvirt |
| `invt.collect.libvirt-uri` | `AO_INVT_LIBVIRT_URI` | `qemu:///system` | the libvirt connection read |
| `invt.collect.podman` | `AO_INVT_COLLECT_PODMAN` | true | read the node's Podman, rootless and rootful |
| `invt.collect.system-podman` | `AO_INVT_SYSTEM_PODMAN` | `sudo` | the rootful Podman: `sudo` (the read-only sudoers rule), `socket`, `off` |
| `invt.collect.security` | `AO_INVT_COLLECT_SECURITY` | true | read the sudoers, the listening ports, the firewall zone |

## The classes

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.class.service.nodes` | `AO_INVT_CLASS_SERVICE_NODES` | `all` | the nodes a service row may run on; `!<node>` excludes one |
| `invt.class.service.spread` | `AO_INVT_CLASS_SERVICE_SPREAD` | `nodes` | the service VMs spread over the nodes; `any` = no rule |
| `invt.class.infra.acts` | `AO_INVT_CLASS_INFRA_ACTS` | `none` | what an infra row offers: none (read only), restart, all |
| `invt.class.infra.match` | `AO_INVT_CLASS_INFRA_MATCH` | Ceph, DAOS, Keycloak, Pomerium, RustFS, pg_auto_failover names and images | containers recognised as AO's infrastructure |
| `invt.class.service.match` | `AO_INVT_CLASS_SERVICE_MATCH` | `ao-*` | containers recognised as a service |
| `invt.class.test.match` | `AO_INVT_CLASS_TEST_MATCH` | kind and k3s nodes, `aodb-*` | containers recognised as a test lab |

## The security table

| Setting | Environment | Default | What |
|---|---|---|---|
| `invt.security.cert-warn-days` | `AO_INVT_CERT_WARN_DAYS` | 30 | a certificate expiring within this many days is `expiring` |

## Read by invt, owned by other families

- The cert inventory: `$AO_DATA/cert/inventory/`.
- user's requirements: `$AO_HOME/config/requirements.yaml`; the account store: `AO_USERS_FILE`, else `$AO_HOME/config/users.toml`.
- vvft's and vcft's registries in the estate store: `vvft/platforms.yaml`, `nodes/<node>.yaml`, `vcft/platforms.yaml`.
- The node's sudoers: `/etc/sudoers` (`AO_INVT_SUDOERS` names another file, the scenarios' fixture).
