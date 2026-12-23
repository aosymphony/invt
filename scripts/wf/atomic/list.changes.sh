#!/usr/bin/env bash
# list changes.sh — standalone shell form of ../../../specs/run/wf/atomic/list.changes.yaml.
# What changed in the estate since a time: rows appeared, vanished or
# changed (state, node, class labels, CPUs, memory, image, ports, the
# nodes' security), from which source
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --since, --node, --kind, --output, --where, --query, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
SINCE="${SINCE:-24h}"
NODE="${NODE:-}"
KIND="${KIND:-}"
OUTPUT="${OUTPUT:-text}"
WHERE="${WHERE:-}"
QUERY="${QUERY:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --since) SINCE="$2"; shift 2 ;;
    --node) NODE="$2"; shift 2 ;;
    --kind) KIND="$2"; shift 2 ;;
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

log "Step 1/1: changes"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm list changes --since "${SINCE}" --node "${NODE}" --kind "${KIND}" --output "${OUTPUT}" --where "${WHERE}" --query "${QUERY}"

log "list changes complete."
