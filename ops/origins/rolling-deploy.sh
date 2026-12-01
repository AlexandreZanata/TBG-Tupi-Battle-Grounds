#!/usr/bin/env bash
# Single-VPS dual-slot rolling deployment orchestrator (Worker A <-> Worker B) with headroom & health gates (BE19).
set -euo pipefail

MIN_FREE_MIB="${TBG_ROLLING_MIN_FREE_MIB:-2048}"
MIN_FREE_GIB="${TBG_ROLLING_MIN_FREE_GIB:-10}"
ACTIVE_SLOT="${1:-a}"
CANDIDATE_SLOT="b"
if [[ "$ACTIVE_SLOT" == "b" ]]; then
  CANDIDATE_SLOT="a"
fi

free_mib=$(free -m | awk '/^Mem:/ {print $7}')
free_gib=$(df -BG --output=avail /opt/tbg-origins | tail -n 1 | tr -dc '0-9')

echo "INFO: preflight check free_ram=${free_mib}MiB free_disk=${free_gib}GiB active=${ACTIVE_SLOT} candidate=${CANDIDATE_SLOT}"
if [[ "$free_mib" -lt "$MIN_FREE_MIB" ]]; then
  echo "ERROR: insufficient free RAM (${free_mib} MiB < ${MIN_FREE_MIB} MiB) for dual-slot overlap" >&2
  exit 1
fi
if [[ "$free_gib" -lt "$MIN_FREE_GIB" ]]; then
  echo "ERROR: insufficient free disk (${free_gib} GiB < ${MIN_FREE_GIB} GiB)" >&2
  exit 1
fi

echo "INFO: starting candidate worker slot tbg-world-worker@${CANDIDATE_SLOT}"
systemctl start "tbg-world-worker@${CANDIDATE_SLOT}.service"

for attempt in $(seq 1 20); do
  if systemctl is-active --quiet "tbg-world-worker@${CANDIDATE_SLOT}.service"; then
    echo "INFO: candidate slot ${CANDIDATE_SLOT} active (attempt ${attempt})"
    break
  fi
  sleep 0.5
done

if ! systemctl is-active --quiet "tbg-world-worker@${CANDIDATE_SLOT}.service"; then
  echo "ERROR: candidate slot ${CANDIDATE_SLOT} failed readiness; active slot ${ACTIVE_SLOT} untouched" >&2
  systemctl stop "tbg-world-worker@${CANDIDATE_SLOT}.service" || true
  exit 1
fi

echo "INFO: candidate slot ready for controller region handoff (${ACTIVE_SLOT} -> ${CANDIDATE_SLOT})"
echo "INFO: after controller confirms 0 regions remain on ${ACTIVE_SLOT}, stop old slot with:"
echo "      systemctl stop tbg-world-worker@${ACTIVE_SLOT}.service"
