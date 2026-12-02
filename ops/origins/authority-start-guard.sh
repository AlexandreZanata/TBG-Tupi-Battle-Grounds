#!/usr/bin/env bash
# Keep boot-time systemd starts on the selected PostgreSQL authority. A reboot
# destroys public TCP sessions and pauses any unfinished rollout for reconciliation.
set -euo pipefail
slot=${1:?slot or edge}
[[ $slot == a || $slot == b || $slot == edge ]]
if [[ -d /var/lib/tbg-origins-rollout/pending && ! -f /run/tbg-origins-rollout/same-boot ]]; then
    echo 'An unfinished deployment crossed a host reboot. Verify the journal before admitting players.' >&2
    exit 1
fi
[[ $slot == edge || $slot == "$(cat /var/lib/tbg-origins-live/active)" || -f /run/tbg-origins-rollout/allow-$slot ]]
