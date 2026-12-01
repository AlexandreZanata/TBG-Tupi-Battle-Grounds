#!/usr/bin/env bash
# Read-only preflight for the planned dual-slot rolling deploy (BE19); it always refuses afterwards.
#
# Usage: rolling-deploy.sh ACTIVE CANDIDATE   (each exactly `a` or `b`; CANDIDATE differs from ACTIVE)
#
# Status: NOT OPERATIONAL. tbg-world-server implements no gateway or worker role, no binary
# serves a worker readiness endpoint, and the controller, deployment journal and
# owner_generation fencing exist only as an in-memory model
# (crates/tbg-world-backend/src/rolling_deploy.rs). This script therefore starts and stops
# nothing, performs no region handoff, writes no deployment_journal row and fences nothing.
# It validates its arguments and the host headroom, then exits 3 so that no caller can
# mistake it for a deployment. Live releases are installed by ops/install-release.sh.
set -euo pipefail

readonly EXIT_NOT_IMPLEMENTED=3
readonly RELEASE_ROOT=/opt/tbg-origins
MIN_FREE_MIB="${TBG_ROLLING_MIN_FREE_MIB:-2048}"
MIN_FREE_GIB="${TBG_ROLLING_MIN_FREE_GIB:-10}"

usage() {
	echo "usage: $0 ACTIVE CANDIDATE   (slots: a | b; CANDIDATE must differ from ACTIVE)" >&2
	exit 2
}

fail() {
	echo "ERROR: $*" >&2
	exit 1
}

[[ $# -eq 2 ]] || usage
active="$1"
candidate="$2"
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

# Planned (docs/backend/ROLLING-DEPLOY.md): start tbg-world-worker@CANDIDATE, poll a real
# readiness endpoint, hand each region off with a journaled, fenced owner_generation cutover,
# then stop tbg-world-worker@ACTIVE. `systemctl is-active` is not readiness: it only says
# the process was started, so it must never stand in for the missing endpoint.
echo "REFUSED: no worker role and no worker readiness endpoint exist yet. Nothing was started" >&2
echo "         or stopped, no region was handed off, no deployment_journal row was written." >&2
exit "$EXIT_NOT_IMPLEMENTED"
