---
kind: reference
title: ESTM — examples of every command
---

# ESTM: examples of every command

26 commands, 74 examples. Find the task in the list, copy the call, change the names.

Names, paths and addresses are examples (`example.com`, `192.0.2.x`, `/srv/demo`). A secret is always a reference (`safe://…`, `file:…`, `env:…`), never a value.

What stands behind an example:

- **tested in** a scenario: the test suite runs a call with these parameters; names and paths are replaced here. *Needs the real system* means the scenario runs only where that system is present.
- **checked against the command's parameters**: every name and value is accepted, but nobody ran this call in a test.

Every parameter of a command: `aoex estm <command> --help`. The tests: [`tests.md`](tests.md).

## Find a task

**Look** (see, changing nothing)

| You want to | Command |
|---|---|
| What each node has and what is free, over its VMs and containers together | [`list capacity`](#estm-list-capacity) |
| What changed in the estate since a time | [`list changes`](#estm-list-changes) |
| The estate's containers | [`list containers`](#estm-list-containers) |
| One container with every field | [`show container`](#estm-show-container) |
| Is every VM and container backed up | [`list coverage`](#estm-list-coverage) |
| The history of one row | [`show history`](#estm-show-history) |
| The estate's platforms | [`list platforms`](#estm-list-platforms) |
| The saved queries | [`list queries`](#estm-list-queries) |
| The relations between the inventory's objects | [`list relations`](#estm-list-relations) |
| The cloud accounts' resources | [`list resources`](#estm-list-resources) |
| The rules in force | [`list rules`](#estm-list-rules) |
| The security state of every node, VM and container | [`list security`](#estm-list-security) |
| The estate's VMs | [`list vms`](#estm-list-vms) |
| One VM with every field | [`show vm`](#estm-show-vm) |
| The estate's VMs and containers in one list, found by a text | [`list workloads`](#estm-list-workloads) |
| A saved query's rows as a CSV report in the store, announced through the notifier | [`report`](#estm-report) |

**Check** (judge whether it is right)

| You want to | Command |
|---|---|
| Every VM and container held to its class's rules | [`check classes`](#estm-check-classes) |

**Make & delete** (AO makes something new, or deletes it)

| You want to | Command |
|---|---|
| A saved query, by its name | [`delete query`](#estm-delete-query) |

**Change** (change something that exists)

| You want to | Command |
|---|---|
| A row's labels | [`set label`](#estm-set-label) |
| A row's owner, kept in estm's overlay | [`set owner`](#estm-set-owner) |
| A query saved by name for every listing's --query | [`set query`](#estm-set-query) |

**Move data** (content in or out)

| You want to | Command |
|---|---|
| Disc's findings or a family's export into the store | [`import findings`](#estm-import-findings) |
| This node's collectors into the store | [`collect node`](#estm-collect-node) |
| A family's old platform registry | [`import registry`](#estm-import-registry) |
| A saved query's rows as a CSV report, kept in the store and announced through the notifier | [`send report`](#estm-send-report) |
| Collect: node — this node's collectors (libvirt, Podman, security) into the store | [`collect`](#estm-collect) |

## Look

### estm list capacity

**What each node has and what is free, over its VMs and containers together**

```sh
aoex estm list capacity
```

Result: Exit 0; 3 the store does not hold. Checked against the command's parameters.

**For one node**

```sh
aoex estm list capacity --node n2
```

Shows: `--node`. Tested in [`search-and-capacity`](../../specs/test/cli/wf/search-and-capacity.yaml).

**The answer as CSV, for a spreadsheet**

```sh
aoex estm list capacity --output csv
```

Shows: `--output csv`. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**The answer as JSON, for a script**

```sh
aoex estm list capacity --output json
```

Shows: `--output json`. Tested in [`hypervisor-collector`](../../specs/test/cli/wf/hypervisor-collector.yaml).

### estm list changes

**What changed in the estate since a time**

```sh
aoex estm list changes
```

Result: Exit 0; 3 the store or a value does not hold. Checked against the command's parameters.

**The answer as JSON, for a script; only what happened since a day**

```sh
aoex estm list changes --since 1h --kind vm --output json
```

Shows: `--since`, `--kind`, `--output json`. Tested in [`row-history`](../../specs/test/cli/wf/row-history.yaml).

**For one node**

```sh
aoex estm list changes --node node01
```

Shows: `--node`. Checked against the command's parameters.

### estm list containers

**The estate's containers**

```sh
aoex estm list containers
```

Result: Exit 0; 3 the store does not hold. Checked against the command's parameters.

**The answer as JSON, for a script; for one node**

```sh
aoex estm list containers --node n1 --output json
```

Shows: `--node`, `--output json`. Tested in [`show-row`](../../specs/test/cli/wf/show-row.yaml).

**Only this class**

```sh
aoex estm list containers --class infra
```

Shows: `--class`. Checked against the command's parameters.

### estm show container

**One container with every field**

```sh
aoex estm show container --row nothing-is-called-this
```

Result: Exit 0; 3 the row or the store does not hold. Checked against the command's parameters.

**The answer as JSON, for a script**

```sh
aoex estm show container --row nothing-is-called-this --output json
```

Shows: `--output json`. Tested in [`show-row`](../../specs/test/cli/wf/show-row.yaml).

### estm list coverage

**Is every VM and container backed up**

```sh
aoex estm list coverage --kind vm
```

Shows: `--kind vm`. Result: Exit 0; 3 the store does not hold. Tested in [`coverage`](../../specs/test/cli/wf/coverage.yaml).

**The answer as JSON, for a script; only the rows that miss this**

```sh
aoex estm list coverage --kind vm --missing backup --output json
```

Shows: `--missing`, `--output json`. Tested in [`coverage`](../../specs/test/cli/wf/coverage.yaml).

**For kind `container`**

```sh
aoex estm list coverage --kind container
```

Shows: `--kind container`. Checked against the command's parameters.

### estm show history

**The history of one row**

```sh
aoex estm show history --row libvirt+node://n1/system/web01
```

Result: Exit 0; 3 the store or a value does not hold. Tested in [`row-history`](../../specs/test/cli/wf/row-history.yaml).

**The answer as JSON, for a script**

```sh
aoex estm show history --row lab-anna --output json
```

Shows: `--output json`. Tested in [`row-history`](../../specs/test/cli/wf/row-history.yaml).

### estm list platforms

**The estate's platforms**

```sh
aoex estm list platforms
```

Result: Exit 0; 3 the store does not hold. Checked against the command's parameters.

**For kind `vm`: hypervisors**

```sh
aoex estm list platforms --kind vm
```

Shows: `--kind vm`. Tested in [`import-registry`](../../specs/test/cli/wf/import-registry.yaml).

**The answer as JSON, for a script**

```sh
aoex estm list platforms --output json
```

Shows: `--output json`. Tested in [`cloud-resources`](../../specs/test/cli/wf/cloud-resources.yaml).

### estm list queries

**The saved queries**

```sh
aoex estm list queries
```

Result: Exit 0; 3 the store does not hold. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**The answer as JSON, for a script**

```sh
aoex estm list queries --output json
```

Shows: `--output json`. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

### estm list relations

**The relations between the inventory's objects**

```sh
aoex estm list relations
```

Result: Exit 0; 3 the store does not hold, the row names nothing or more than one object, a relation or depth that is none. Checked against the command's parameters.

**The answer as CSV, for a spreadsheet; only the relations that reach this object**

```sh
aoex estm list relations --row estm:libvirt+node://n1/system/web01 --relation owned-by --output csv
```

Shows: `--row`, `--relation`, `--output csv`. Result: The text `account:berta`. Tested in [`relations`](../../specs/test/cli/wf/relations.yaml).

**The answer as JSON, for a script; with --row: the steps to follow from it, 1 to 8 (1 = its own relations)**

```sh
aoex estm list relations --row shop --depth 2 --output json
```

Shows: `--depth`, `--output json`. Tested in [`relations`](../../specs/test/cli/wf/relations.yaml).

**Only the rows that hold this**

```sh
aoex estm list relations --where 'to_kind=node and from_kind=vm' --output json
```

Shows: `--where`. Tested in [`relations`](../../specs/test/cli/wf/relations.yaml).

### estm list resources

**The cloud accounts' resources**

```sh
aoex estm list resources
```

Result: Exit 0; 3 the store does not hold or a type that is none. Checked against the command's parameters.

**The answer as CSV, for a spreadsheet; only the rows that hold this**

```sh
aoex estm list resources --where 'type~identity and account=prod' --output csv
```

Shows: `--where`, `--output csv`. Result: The text `alice`. Tested in [`cloud-resources`](../../specs/test/cli/wf/cloud-resources.yaml).

**Only the resources of this account; only this type**

```sh
aoex estm list resources --platform prod --type bucket
```

Shows: `--platform`, `--type`. Tested in [`cloud-resources`](../../specs/test/cli/wf/cloud-resources.yaml).

**The answer as JSON, for a script; in one region**

```sh
aoex estm list resources --region eu-west-1 --output json
```

Shows: `--region`, `--output json`. Tested in [`cloud-resources`](../../specs/test/cli/wf/cloud-resources.yaml).

### estm list rules

**The rules in force**

```sh
aoex estm list rules
```

Result: Exit 0; 3 the file or the store does not hold. Checked against the command's parameters.

**The answer as JSON, for a script**

```sh
aoex estm list rules --output json
```

Shows: `--output json`. Tested in [`declared-rules`](../../specs/test/cli/wf/declared-rules.yaml).

### estm list security

**The security state of every node, VM and container**

```sh
aoex estm list security --kind vm
```

Shows: `--kind vm`. Result: Exit 0; 3 the store does not hold. Tested in [`security-table`](../../specs/test/cli/wf/security-table.yaml).

**For kind `node`; the answer as JSON, for a script**

```sh
aoex estm list security --kind node --output json
```

Shows: `--kind node`, `--output json`. Tested in [`collected-age`](../../specs/test/cli/wf/collected-age.yaml).

**For kind `container`**

```sh
aoex estm list security --kind container --output json
```

Shows: `--kind container`. Tested in [`security-table`](../../specs/test/cli/wf/security-table.yaml).

### estm list vms

**The estate's VMs**

```sh
aoex estm list vms
```

Result: Every VM the store knows — each node's collection (libvirt), the imports (disc, family exports), the families' registries — one row per VM, the best source first. Tested in [`actions-needs`](../../specs/test/cli/wf/actions-needs.yaml).

**The answer as JSON, for a script; only the rows that hold this saved query**

```sh
aoex estm list vms --query n2-web --output json
```

Shows: `--query`, `--output json`. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**Only one owner**

```sh
aoex estm list vms --owner bert
```

Shows: `--owner`. Tested in [`import-findings`](../../specs/test/cli/wf/import-findings.yaml).

**The answer as CSV, for a spreadsheet**

```sh
aoex estm list vms --output csv
```

Shows: `--output csv`. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**Only this class**

```sh
aoex estm list vms --class service
```

Shows: `--class`. Tested in [`collect-node`](../../specs/test/cli/wf/collect-node.yaml).

### estm show vm

**One VM with every field**

```sh
aoex estm show vm --row libvirt+node://n1/system/web01
```

Result: Exit 0; 3 the row or the store does not hold. Tested in [`show-row`](../../specs/test/cli/wf/show-row.yaml).

**The answer as JSON, for a script**

```sh
aoex estm show vm --row libvirt+node://n1/system/web01 --output json
```

Shows: `--output json`. Tested in [`show-row`](../../specs/test/cli/wf/show-row.yaml).

### estm list workloads

**The estate's VMs and containers in one list, found by a text**

```sh
aoex estm list workloads
```

Result: Exit 0; 3 the store does not hold. Checked against the command's parameters.

**The answer as JSON, for a script; only the rows that hold this saved query**

```sh
aoex estm list workloads --query n2-web --output json
```

Shows: `--query`, `--output json`. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**With the words to find, in any order**

```sh
aoex estm list workloads --text 'checked and agreed'
```

Shows: `--text`. Checked against the command's parameters.

### estm report

**A saved query's rows as a CSV report in the store, announced through the notifier**

```sh
aoex estm report --query backup
```

Shows: `--query`. Checked against the command's parameters.

**See what would happen, and change nothing**

```sh
aoex estm report --query backup --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Checked against the command's parameters.

## Check

### estm check classes

**Every VM and container held to its class's rules**

```sh
aoex estm check classes
```

Result: Each finding is said with its severity (WARN, FAIL); exit 0 none, 1 findings, 3 the store does not hold. Tested in [`check-classes`](../../specs/test/cli/wf/check-classes.yaml).

**The answer as JSON, for a script**

```sh
aoex estm check classes --output json
```

Shows: `--output json`. Checked against the command's parameters.

## Make & delete

### estm delete query

**A saved query, by its name**

```sh
aoex estm delete query --name n2-web
```

Result: Exit 0; 3 no such query or the store does not hold. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**See what would happen, and change nothing**

```sh
aoex estm delete query --name demo --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Checked against the command's parameters.

## Change

### estm set label

**A row's labels**

```sh
aoex estm set label --row web01 --label service=shop
```

Result: Exit 0; 3 the row, a label or the store does not hold. Tested in [`relations`](../../specs/test/cli/wf/relations.yaml).

**The answer as JSON, for a script**

```sh
aoex estm set label --row web01 --label cost-centre=c42 --label class=service --output json
```

Shows: `--output json`. Tested in [`set-overlay`](../../specs/test/cli/wf/set-overlay.yaml).

### estm set owner

**A row's owner, kept in estm's overlay**

```sh
aoex estm set owner --row web01 --owner anna
```

Result: Exit 0; 3 the row or the store does not hold. Tested in [`set-overlay`](../../specs/test/cli/wf/set-overlay.yaml).

**See what would happen, and change nothing**

```sh
aoex estm set owner --row web01 --owner anna --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`set-overlay`](../../specs/test/cli/wf/set-overlay.yaml).

### estm set query

**A query saved by name for every listing's --query**

```sh
aoex estm set query --name demo --where 'node=n2 and name~web'
```

Result: Exit 0; 3 the name, the expression or the store does not hold. Checked against the command's parameters.

**Set the command**

```sh
aoex estm set query --name n2-web --where 'node=n2 and name~web' --command 'list vms'
```

Shows: `--command`. Tested in [`query-filter`](../../specs/test/cli/wf/query-filter.yaml).

**See what would happen, and change nothing**

```sh
aoex estm set query --name demo --where 'node=n2 and name~web' --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Checked against the command's parameters.

## Move data

### estm import findings

**Disc's findings or a family's export into the store**

```sh
aoex estm import findings --file /srv/demo/disc-dc1.json
```

Result: Exit 0; 3 the file or the format does not hold. Tested in [`import-findings`](../../specs/test/cli/wf/import-findings.yaml).

**Under a name you choose**

```sh
aoex estm import findings --file /srv/demo/netbox-vms.json --name nb
```

Shows: `--name`. Result: The text `(netbox)`. Tested in [`import-tabular`](../../specs/test/cli/wf/import-tabular.yaml).

**The answer as JSON, for a script; csv: estm's fields read from other headers, field=Header,… (kind, name, uri, platform**

```sh
aoex estm import findings \
  --file /srv/demo/cmdb.csv \
  --columns 'name=Host Name,kind=Type,platform=Cluster,cpus=CPU,memory_mib=RAM,addresses=IP' \
  --output json
```

Shows: `--columns`, `--output json`. Tested in [`import-tabular`](../../specs/test/cli/wf/import-tabular.yaml).

**See what would happen, and change nothing**

```sh
aoex estm import findings --file /srv/demo/prod.yaml --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`cloud-resources`](../../specs/test/cli/wf/cloud-resources.yaml).

### estm collect node

**This node's collectors into the store**

```sh
aoex estm collect node
```

Result: The text `proxmox://down`. Tested in [`hypervisor-collector`](../../specs/test/cli/wf/hypervisor-collector.yaml).

**The answer as JSON, for a script**

```sh
aoex estm collect node --output json
```

Shows: `--output json`. Tested in [`collect-node`](../../specs/test/cli/wf/collect-node.yaml).

**See what would happen, and change nothing**

```sh
aoex estm collect node --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`collect-node`](../../specs/test/cli/wf/collect-node.yaml).

### estm import registry

**A family's old platform registry**

```sh
aoex estm import registry --from vvft
```

Result: The text `2 there with other values`. Tested in [`import-registry`](../../specs/test/cli/wf/import-registry.yaml).

**Set the from**

```sh
aoex estm import registry --from vcft
```

Shows: `--from vcft`. Tested in [`import-registry`](../../specs/test/cli/wf/import-registry.yaml).

**The answer as JSON, for a script**

```sh
aoex estm import registry --from vvft --output json
```

Shows: `--output json`. Tested in [`import-registry`](../../specs/test/cli/wf/import-registry.yaml).

**See what would happen, and change nothing**

```sh
aoex estm import registry --from vvft --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`import-registry`](../../specs/test/cli/wf/import-registry.yaml).

### estm send report

**A saved query's rows as a CSV report, kept in the store and announced through the notifier**

```sh
aoex estm send report --query n2-web
```

Result: Exit 0; 3 no such query, the listing refused or the store does not hold. Tested in [`send-report`](../../specs/test/cli/wf/send-report.yaml).

**The answer as JSON, for a script**

```sh
aoex estm send report --query n2-web --output json
```

Shows: `--output json`. Tested in [`send-report`](../../specs/test/cli/wf/send-report.yaml).

**See what would happen, and change nothing**

```sh
aoex estm send report --query n2-web --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Tested in [`send-report`](../../specs/test/cli/wf/send-report.yaml).

### estm collect

**Collect: node — this node's collectors (libvirt, Podman, security) into the store**

```sh
aoex estm collect
```

Checked against the command's parameters.

**See what would happen, and change nothing**

```sh
aoex estm collect --dry-run true
```

Shows: `--dry-run true`. Result: What it would do; nothing is changed. Checked against the command's parameters.

## Without an example

- `delete policy`, `get policy`, `set policy`: the same in every family
