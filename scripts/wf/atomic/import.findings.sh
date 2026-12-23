#!/usr/bin/env bash
# import findings.sh — standalone shell form of ../../../specs/run/wf/atomic/import.findings.yaml.
# Disc's findings or a family's export into the store: platforms, VMs,
# containers — an imported platform is not connected
# 1 step(s).
# Required (export as environment variables): FILE
# Optional (--flag, or environment variable): --workflow, --workload,
# --format, --columns, --name, --dry-run, --output, --time-limit,
# --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

: "${FILE:?required — set the FILE environment variable}"

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
FORMAT="${FORMAT:-auto}"
COLUMNS="${COLUMNS:-}"
NAME="${NAME:-}"
DRY_RUN="${DRY_RUN:-false}"
OUTPUT="${OUTPUT:-text}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --format) FORMAT="$2"; shift 2 ;;
    --columns) COLUMNS="$2"; shift 2 ;;
    --name) NAME="$2"; shift 2 ;;
    --dry-run) DRY_RUN="$2"; shift 2 ;;
    --output) OUTPUT="$2"; shift 2 ;;
    --time-limit) TIME_LIMIT="$2"; shift 2 ;;
    --memory-limit) MEMORY_LIMIT="$2"; shift 2 ;;
    -h | --help) grep "^# " "$0" | sed "s/^# //"; exit 0 ;;
    *) echo "unknown flag: $1" >&2; exit 2 ;;
  esac
done

log() { printf '[%s] %s\n' "$(date -u +%FT%TZ)" "$*" >&2; }

log "Step 1/1: findings"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm import findings --file "${FILE}" --format "${FORMAT}" --columns "${COLUMNS}" --name "${NAME}" --dry-run "${DRY_RUN}" --output "${OUTPUT}"

log "import findings complete."
