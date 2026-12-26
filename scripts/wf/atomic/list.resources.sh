#!/usr/bin/env bash
# list resources.sh — standalone shell form of ../../../specs/run/wf/atomic/list.resources.yaml.
# The cloud accounts' resources: identities, policies, buckets,
# security groups, trails — per account and region
# 1 step(s).
# Optional (--flag, or environment variable): --workflow, --workload,
# --platform, --type, --region, --output, --where, --query, --time-
# limit, --memory-limit
# Generated from the wfen workflow by ao/gen-wf-scripts.py — edit the yaml.

set -euo pipefail

WORKFLOW="${WORKFLOW:-wfen}"
WORKLOAD="${WORKLOAD:-wlen}"
PLATFORM="${PLATFORM:-}"
TYPE="${TYPE:-}"
REGION="${REGION:-}"
OUTPUT="${OUTPUT:-text}"
WHERE="${WHERE:-}"
QUERY="${QUERY:-}"
TIME_LIMIT="${TIME_LIMIT:-}"
MEMORY_LIMIT="${MEMORY_LIMIT:-}"

while [ $# -gt 0 ]; do
  case "$1" in
    --workflow) WORKFLOW="$2"; shift 2 ;;
    --workload) WORKLOAD="$2"; shift 2 ;;
    --platform) PLATFORM="$2"; shift 2 ;;
    --type) TYPE="$2"; shift 2 ;;
    --region) REGION="$2"; shift 2 ;;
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

log "Step 1/1: resources"
${TIME_LIMIT:+timeout ${TIME_LIMIT}} aoex estm list resources --platform "${PLATFORM}" --type "${TYPE}" --region "${REGION}" --output "${OUTPUT}" --where "${WHERE}" --query "${QUERY}"

log "list resources complete."
