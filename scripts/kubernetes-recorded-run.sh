#!/usr/bin/env bash
# THE RECORDED RUN of the Kubernetes collector against a real cluster (the
# maturity rule: live only after a recorded run against the real product).
# Read only: kubectl get nodes and pods with a viewer account's kubeconfig,
# then `aoex estm collect node` into a scratch store and the listings.
#
#   scripts/kubernetes-recorded-run.sh <name> <viewer-kubeconfig> [<out dir>]
#
# Writes <out dir>/kubernetes-<name>-<time>/: the kubectl answers, the
# collection, the listings and a summary; changes nothing in the cluster
# and nothing in the estate's store (AO_ESTM_ESTATE_STORE is the scratch).
set -euo pipefail
name="${1:?usage: kubernetes-recorded-run.sh <name> <viewer-kubeconfig> [<out dir>]}"
cfg="${2:?the viewer account's kubeconfig}"
out="${3:-${TMPDIR:-/tmp}}/kubernetes-$name-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$out/store" "$out/home" "$out/data"
kubectl --kubeconfig "$cfg" auth can-i --list > "$out/rights.txt" 2>&1 || true
kubectl --kubeconfig "$cfg" get nodes -o json > "$out/nodes.json"
kubectl --kubeconfig "$cfg" get pods --all-namespaces -o json > "$out/pods.json"
export AO_HOME="$out/home" AO_DATA="$out/data" AO_ESTM_ESTATE_STORE="$out/store"
export AO_ESTM_COLLECT_LIBVIRT=false AO_ESTM_COLLECT_PODMAN=false AO_ESTM_COLLECT_SECURITY=false AO_ESTM_EVENTS_ENABLED=false
export AO_ESTM_COLLECT_KUBERNETES="$name=$cfg"
aoex estm collect node --output json > "$out/collect.json" 2> "$out/collect.err"
aoex estm list platforms --output json > "$out/platforms.json"
aoex estm list containers --output json > "$out/containers.json"
aoex estm list capacity --output json > "$out/capacity.json"
python3 - "$out" <<'PY'
import json, sys
o = sys.argv[1]
nodes = len(json.load(open(f"{o}/nodes.json"))["items"])
pods = len(json.load(open(f"{o}/pods.json"))["items"])
rows = [c for c in json.load(open(f"{o}/containers.json"))["containers"] if c["uri"].startswith("kubernetes://")]
plat = [p for p in json.load(open(f"{o}/platforms.json"))["platforms"] if p["uri"].startswith("kubernetes://")]
ok = len(rows) == pods and all(p["connected"] for p in plat)
open(f"{o}/summary.txt", "w").write(f"nodes {nodes}, pods {pods}, container rows {len(rows)}, platforms {[(p['uri'], p['connection']) for p in plat]}: {'PASS' if ok else 'FAIL'}\n")
print(open(f"{o}/summary.txt").read(), end="")
sys.exit(0 if ok else 1)
PY
echo "recorded: $out"
