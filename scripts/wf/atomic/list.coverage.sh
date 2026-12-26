#!/usr/bin/env bash
# list coverage.sh — standalone shell form of ../../../specs/run/wf/atomic/list.coverage.yaml.
# Is every VM and container backed up (prot), watched (moni),
# certified (cert) and owned? Each gap with the command that closes it
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --kind, --node, --aspect, --output, --where, --query, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
KIND="${KIND:-all}"
NODE="${NODE:-}"
ASPECT="${ASPECT:-}"
OUTPUT="${OUTPUT:-text}"
WHERE="${WHERE:-}"
QUERY="${QUERY:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --kind) KIND="$2"; shift 2 ;;
    --node) NODE="$2"; shift 2 ;;
    --aspect) ASPECT="$2"; shift 2 ;;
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

log "Step 1/1: coverage"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm list coverage --kind "${KIND}" --node "${NODE}" --missing "${ASPECT}" --output "${OUTPUT}" --where "${WHERE}" --query "${QUERY}"

log "list coverage complete."
