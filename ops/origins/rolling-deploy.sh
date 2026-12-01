#!/usr/bin/env bash
# Dual-slot rolling deployment wrapper backed by PostgreSQL deployment_journal,
# fenced_advance_region_owner, real loopback /health/ready, and UDS handoff (`BE20`, `BE25` F7).
#
# Usage:
#   rolling-deploy.sh ACTIVE CANDIDATE          (each exactly `a` or `b`; CANDIDATE != ACTIVE)
#   rolling-deploy.sh --rollback ACTIVE TARGET  (forward generation cutover back to TARGET)
#   rolling-deploy.sh --recover                 (forward-recover an interrupted deployment_journal)
#
# When called with no arguments (e.g. from tbg-deploy-controller.service), reads
# TBG_ROLLING_ACTIVE and TBG_ROLLING_CANDIDATE from the environment.
set -euo pipefail

readonly RELEASE_ROOT="${TBG_RELEASE_ROOT:-/opt/tbg-origins}"
readonly ADMIN_BIN="${TBG_ADMIN_BIN:-${RELEASE_ROOT}/current/tbg-backend-admin}"
readonly UDS_DIR="${TBG_ORIGINS_UDS_DIR:-/run/tbg-origins}"
readonly WORLD_ID="${TBG_ORIGINS_WORLD_ID:-1}"
MIN_FREE_MIB="${TBG_ROLLING_MIN_FREE_MIB:-2048}"
MIN_FREE_GIB="${TBG_ROLLING_MIN_FREE_GIB:-10}"

usage() {
	cat >&2 <<USAGE
usage:
  $0 ACTIVE CANDIDATE             (slots: a | b; CANDIDATE must differ from ACTIVE)
  $0 --rollback ACTIVE CANDIDATE  (forward-generation handoff back to CANDIDATE)
  $0 --recover                    (recover an interrupted open deployment_journal)
USAGE
	exit 2
}

fail() {
	echo "ERROR: $*" >&2
	exit 1
}

slot_admin_addr() {
	case "$1" in
	a) echo "127.0.0.1:8790" ;;
	b) echo "127.0.0.1:8791" ;;
	*) fail "invalid worker slot '$1'" ;;
	esac
}

[[ -x "$ADMIN_BIN" ]] || fail "admin binary not executable: ${ADMIN_BIN}"
[[ -n "${TBG_ORIGINS_DB_URL:-}" ]] || fail "TBG_ORIGINS_DB_URL must be set in environment"

if [[ $# -eq 1 && "$1" == "--recover" ]]; then
	echo "INFO: running forward crash-recovery via tbg-backend-admin"
	exec "$ADMIN_BIN" rolling-deploy --recover --uds-dir "$UDS_DIR" --world-id "$WORLD_ID"
fi

rollback_flag=""
if [[ $# -eq 3 && "$1" == "--rollback" ]]; then
	rollback_flag="--rollback"
	active="$2"
	candidate="$3"
elif [[ $# -eq 2 ]]; then
	active="$1"
	candidate="$2"
elif [[ $# -eq 0 && -n "${TBG_ROLLING_ACTIVE:-}" && -n "${TBG_ROLLING_CANDIDATE:-}" ]]; then
	active="$TBG_ROLLING_ACTIVE"
	candidate="$TBG_ROLLING_CANDIDATE"
else
	usage
fi

[[ "$active" == a || "$active" == b ]] || usage
[[ "$candidate" == a || "$candidate" == b ]] || usage
[[ "$candidate" != "$active" ]] || usage
[[ "$MIN_FREE_MIB" =~ ^[0-9]+$ ]] || fail "TBG_ROLLING_MIN_FREE_MIB must be a non-negative integer"
[[ "$MIN_FREE_GIB" =~ ^[0-9]+$ ]] || fail "TBG_ROLLING_MIN_FREE_GIB must be a non-negative integer"

free_mib=$(free -m | awk '/^Mem:/ {print $7}')
free_gib=$(df -BG --output=avail "$RELEASE_ROOT" | tail -n 1 | tr -dc '0-9')
[[ "$free_mib" =~ ^[0-9]+$ ]] || fail "could not read available RAM"
[[ "$free_gib" =~ ^[0-9]+$ ]] || fail "could not read free disk space for ${RELEASE_ROOT}"

echo "INFO: preflight available_ram=${free_mib}MiB free_disk=${free_gib}GiB active=${active} candidate=${candidate}"
((free_mib >= MIN_FREE_MIB)) || fail "insufficient available RAM (${free_mib} MiB < ${MIN_FREE_MIB} MiB) for a dual-slot overlap"
((free_gib >= MIN_FREE_GIB)) || fail "insufficient free disk (${free_gib} GiB < ${MIN_FREE_GIB} GiB)"
echo "INFO: preflight headroom passed"

target_slot="$candidate"
source_slot="$active"
if [[ -n "$rollback_flag" ]]; then
	# --rollback swaps from/to inside tbg-backend-admin; keep systemctl unit names aligned.
	target_slot="$active"
	source_slot="$candidate"
fi
candidate_admin="$(slot_admin_addr "$target_slot")"

echo "INFO: starting candidate worker slot tbg-world-worker@${target_slot}.service"
systemctl start "tbg-world-worker@${target_slot}.service"

echo "INFO: handing off regions via fenced deployment_journal (${source_slot} -> ${target_slot}, admin=${candidate_admin})"
cmd=(
	"$ADMIN_BIN" rolling-deploy
	--from "$active"
	--to "$candidate"
	--uds-dir "$UDS_DIR"
	--candidate-admin "$candidate_admin"
	--world-id "$WORLD_ID"
)
if [[ -n "$rollback_flag" ]]; then
	cmd+=(--rollback)
fi

if ! "${cmd[@]}"; then
	echo "WARN: rolling handoff failed; attempting forward recovery on open deployment_journal" >&2
	"$ADMIN_BIN" rolling-deploy --recover --uds-dir "$UDS_DIR" --world-id "$WORLD_ID" || true
	fail "rolling deploy aborted; source slot ${source_slot} kept running"
fi

echo "INFO: stopping drained worker slot tbg-world-worker@${source_slot}.service"
systemctl stop "tbg-world-worker@${source_slot}.service"
echo "INFO: rolling deploy completed cleanly (active slot is now ${target_slot})"
