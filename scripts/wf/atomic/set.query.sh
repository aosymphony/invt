#!/usr/bin/env bash
# set query.sh — standalone shell form of ../../../specs/run/wf/atomic/set.query.yaml.
# A query saved by name for every listing's --query: a --where
# expression, the listing it is for, a description
# 1 step(s).
# Required (export as environment variables): NAME, WHERE
# Optional (--flag, or environment variable): --workflow, --workload,
# --command, --description, --dry-run, --output, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${NAME:?required — set the NAME environment variable}"
: "${WHERE:?required — set the WHERE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
COMMAND="${COMMAND:-}"
DESCRIPTION="${DESCRIPTION:-}"
DRY_RUN="${DRY_RUN:-false}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --command) COMMAND="$2"; shift 2 ;;
    --description) DESCRIPTION="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: query"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm set query --name "${NAME}" --where "${WHERE}" --command "${COMMAND}" --description "${DESCRIPTION}" --dry-run "${DRY_RUN}" --output "${OUTPUT}"

log "set query complete."
