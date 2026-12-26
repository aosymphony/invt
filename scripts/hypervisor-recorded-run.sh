#!/usr/bin/env bash
# THE RECORDED RUN of the hypervisor collector against a real hypervisor
# manager (Proxmox VE, vSphere, Nutanix) registered in the estate's
# registry — read only: vvft's `list vms` and `list hosts` for that one
# platform, then `aoex estm collect node` into a scratch store holding a
# copy of the registry row, and the listings.
#
#   scripts/hypervisor-recorded-run.sh <platform uri> [<out dir>]
#
# Writes <out dir>/hypervisor-<host>-<time>/: vvft's answers, the
# collection, the listings and a summary (PASS: the platform connected, as
# many VM rows as vvft listed). Changes nothing on the platform and nothing
# in the estate's store.
set -euo pipefail
uri="${1:?usage: hypervisor-recorded-run.sh <platform uri> [<out dir>]}"
host="${uri#*://}"; host="${host%%[:/]*}"
out="${2:-${TMPDIR:-/tmp}}/hypervisor-$host-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir -p "$out/store/estm" "$out/data"
aoex vvft list vms --platform "$uri" --output json > "$out/vvft-vms.json"
aoex vvft list hosts --platform "$uri" --output json > "$out/vvft-hosts.json"
aoex vvft list platforms --output json > "$out/vvft-platforms.json"
python3 - "$out" "$uri" <<'PY'
import json, sys
o, uri = sys.argv[1], sys.argv[2]
p = [x for x in json.load(open(f"{o}/vvft-platforms.json")).get("platforms", []) if x.get("uri") == uri]
if not p:
    sys.exit(f"{uri}: not a registered platform of vvft")
row = {k: p[0].get(k, "") for k in ("uri", "name", "cluster", "reach", "credentials")}
row.update(kind="vm", type=uri.split("://")[0], reach="recorded")
open(f"{o}/store/estm/platforms.yaml", "w").write(json.dumps({"platforms": [row]}))
PY
export AO_DATA="$out/data" AO_ESTM_ESTATE_STORE="$out/store" AO_NODE=recorded
export AO_ESTM_COLLECT_LIBVIRT=false AO_ESTM_COLLECT_PODMAN=false AO_ESTM_COLLECT_SECURITY=false AO_ESTM_EVENTS_ENABLED=false AO_ESTM_COLLECT_HYPERVISORS=reach
aoex estm collect node --output json > "$out/collect.json" 2> "$out/collect.err"
aoex estm list platforms --output json > "$out/platforms.json"
aoex estm list vms --output json > "$out/vms.json"
aoex estm list capacity --output json > "$out/capacity.json"
python3 - "$out" "$uri" <<'PY'
import json, sys
o, uri = sys.argv[1], sys.argv[2]
want = len(json.load(open(f"{o}/vvft-vms.json")).get("vms", []))
rows = [v for v in json.load(open(f"{o}/vms.json"))["vms"] if v["platform"] == uri]
plat = [p for p in json.load(open(f"{o}/platforms.json"))["platforms"] if p["uri"] == uri]
ok = bool(plat) and plat[0]["connected"] and len(rows) == want
open(f"{o}/summary.txt", "w").write(f"{uri}: vvft {want} VMs, estm {len(rows)} rows, {plat[0]['connection'] if plat else 'no platform row'}: {'PASS' if ok else 'FAIL'}\n")
print(open(f"{o}/summary.txt").read(), end="")
sys.exit(0 if ok else 1)
PY
echo "recorded: $out"
