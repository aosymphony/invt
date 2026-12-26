#!/usr/bin/env bash
# list vms.sh — standalone shell form of ../../../specs/run/wf/atomic/list.vms.yaml.
# The estate's VMs: node, platform, state, vCPU, memory, disks, class,
# lab owner, and the actions of the installed families
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --node, --class, --owner, --platform, --state, --output, --where,
# --query, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
NODE="${NODE:-}"
CLASS="${CLASS:-}"
OWNER="${OWNER:-}"
PLATFORM="${PLATFORM:-}"
STATE="${STATE:-}"
OUTPUT="${OUTPUT:-text}"
WHERE="${WHERE:-}"
QUERY="${QUERY:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --node) NODE="$2"; shift 2 ;;
    --class) CLASS="$2"; shift 2 ;;
    --owner) OWNER="$2"; shift 2 ;;
    --platform) PLATFORM="$2"; shift 2 ;;
    --state) STATE="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --where) WHERE="$2"; shift 2 ;;
    --query) QUERY="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: vms"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm list vms --node "${NODE}" --class "${CLASS}" --owner "${OWNER}" --platform "${PLATFORM}" --state "${STATE}" --output "${OUTPUT}" --where "${WHERE}" --query "${QUERY}"

log "list vms complete."
