#!/usr/bin/env bash
# list relations.sh — standalone shell form of ../../../specs/run/wf/atomic/list.relations.yaml.
# The relations between the inventory's objects: what runs on what,
# who owns it, its service, lab, pod, image and storage
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --row, --relation, --depth, --output, --where, --query, --time-
# limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
ROW="${ROW:-}"
RELATION="${RELATION:-}"
DEPTH="${DEPTH:-1}"
OUTPUT="${OUTPUT:-text}"
WHERE="${WHERE:-}"
QUERY="${QUERY:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --row) ROW="$2"; shift 2 ;;
    --relation) RELATION="$2"; shift 2 ;;
    --depth) DEPTH="$2"; shift 2 ;;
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

log "Step 1/1: relations"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm list relations --row "${ROW}" --relation "${RELATION}" --depth "${DEPTH}" --output "${OUTPUT}" --where "${WHERE}" --query "${QUERY}"

log "list relations complete."
