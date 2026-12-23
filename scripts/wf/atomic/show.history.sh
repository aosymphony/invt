#!/usr/bin/env bash
# show history.sh — standalone shell form of ../../../specs/run/wf/atomic/show.history.yaml.
# The history of one row: every change the collections and imports
# recorded — appeared, vanished, the fields that changed — when, from
# which source
# 1 step(s).
# Required (export as environment variables): ROW
# Optional (--flag, or environment variable): --workflow, --workload,
# --since, --output, --time-limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${ROW:?required — set the ROW environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
SINCE="${SINCE:-}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --since) SINCE="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: history"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm show history --row "${ROW}" --since "${SINCE}" --output "${OUTPUT}"

log "show history complete."
