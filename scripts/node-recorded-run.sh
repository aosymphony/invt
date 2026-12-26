#!/usr/bin/env bash
# THE RECORDED RUN of the node collector against the real libvirt and
# Podman of the node it runs on — read only: the same reads the collector
# makes (`virsh list --all --name`, `podman ps --all` as this account and
# through the node's read-only sudo rule), then `aoex estm collect node`
# into a scratch store, and the listings (platforms, VMs, containers,
# capacity, security).
#
#   scripts/node-recorded-run.sh [<out dir>]
#
# Writes <out dir>/node-<node>-<time>/: what the tools answered, the
# collection, the listings and a summary (PASS: every platform the
# collector read is connected, as many VM rows as virsh listed, as many
# container rows as Podman listed, a measured capacity row and a security
# row of the node). Starts, stops and changes nothing on the node and
# writes nothing into the estate's store or the node's AO data.
set -euo pipefail
node="${AO_NODE:-$(hostname -s)}"
out="${1:-${TMPDIR:-/tmp}}/node-$node-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$out/data"
conn="${AO_ESTM_COLLECT_LIBVIRT_URI:-qemu:///system}"
podman_bin="$(command -v podman || echo /usr/bin/podman)"
virsh -c "$conn" list --all --name > "$out/virsh-list.txt" 2> "$out/virsh-list.err" || echo unreached > "$out/virsh.state"
podman ps --all --format json > "$out/podman-user.json" 2> "$out/podman-user.err" || echo unreached > "$out/podman-user.state"
sudo -n "$podman_bin" ps --all --format json > "$out/podman-system.json" 2> "$out/podman-system.err" || echo unreached > "$out/podman-system.state"
export AO_DATA="$out/data" AO_ESTM_ESTATE_STORE=none AO_NODE="$node" AO_ESTM_EVENTS_ENABLED=false
rc=0
aoex estm collect node --output json > "$out/collect.json" 2> "$out/collect.err" || rc=$?
for t in platforms vms containers capacity security; do
  aoex estm list "$t" --output json > "$out/$t.json" 2> "$out/$t.err" || rc=$?
done
python3 - "$out" "$node" "$rc" <<'PY'
import json, os, sys
o, node, rc = sys.argv[1], sys.argv[2], int(sys.argv[3])
def load(name, default):
    try:
        return json.load(open(f"{o}/{name}"))
    except (OSError, ValueError):
        return default
def reached(what):
    return not os.path.exists(f"{o}/{what}.state")
want_vms = len([l for l in open(f"{o}/virsh-list.txt").read().split("\n") if l.strip()]) if reached("virsh") else None
user = len(load("podman-user.json", [])) if reached("podman-user") else None
system = len(load("podman-system.json", [])) if reached("podman-system") else None
plats = [p for p in load("platforms.json", {}).get("platforms", []) if p.get("source") == f"collect:{node}"]
vms = [v for v in load("vms.json", {}).get("vms", []) if v.get("source") == f"collect:{node}"]
cts = [c for c in load("containers.json", {}).get("containers", []) if c.get("source") == f"collect:{node}"]
cap = [n for n in load("capacity.json", {}).get("nodes", []) if n.get("node") == node]
sec = load("security.json", {}).get("rows", [])
checks = {
    "collect node ended 0": rc == 0,
    "libvirt answered virsh": want_vms is not None,
    "Podman answered this account": user is not None,
    "Podman answered through the read-only sudo rule": system is not None,
    "every collected platform connected": bool(plats) and all(p.get("connected") for p in plats),
    "VM rows = virsh list": want_vms is not None and len(vms) == want_vms,
    "container rows = podman ps (account + system)": None not in (user, system) and len(cts) == user + system,
    "capacity measured": bool(cap) and bool(cap[0].get("measured")),
    "security row": bool(sec),
}
ok = all(checks.values())
with open(f"{o}/summary.txt", "w") as f:
    f.write(f"{node}: virsh {want_vms} VMs, estm {len(vms)} rows; podman {user} + {system} containers, estm {len(cts)} rows; "
            f"{len(plats)} platform(s); {'PASS' if ok else 'FAIL'}\n")
    for k, v in checks.items():
        f.write(f"  {'ok  ' if v else 'FAIL'} {k}\n")
print(open(f"{o}/summary.txt").read(), end="")
sys.exit(0 if ok else 1)
PY
echo "recorded: $out"
