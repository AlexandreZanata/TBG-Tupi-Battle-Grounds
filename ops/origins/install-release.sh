#!/usr/bin/env bash
# Promote the PostgreSQL-bound world while keeping Caddy and its existing sockets alive.
set -Eeuo pipefail
umask 077
release=$(realpath "${1:?provide the uploaded release directory}")
[[ $(dirname "$release") == /opt/tbg-origins/releases && -x $release/tbg-world-server ]]
(cd "$release" && sha256sum -c --quiet SHA256SUMS)
exec 9>/run/lock/tbg-origins-promote.lock
flock -n 9 || { echo 'Another promotion is active.' >&2; exit 75; }
previous=$(readlink -e /opt/tbg-origins/current)
[[ -x $previous/tbg-world-server && -f $previous/content/catalog.json ]]
[[ -z ${TBG_EXPECT_CURRENT_RELEASE:-} || $previous == "$TBG_EXPECT_CURRENT_RELEASE" ]] || exit 75
[[ "$(systemctl show caddy -p User --value)" == caddy ]]
# An edge configuration change needs a separate, stream-aware Caddy maintenance procedure.
cmp -s "$release/ops/caddy/origins.caddy" /etc/caddy/tbg-origins.caddy || {
    echo 'The installed edge differs from the release. Keeping existing traffic on the current release.' >&2; exit 1;
}
[[ -x $release/tbg-world-edge && -f $release/release-contract.json ]]
if systemctl is-active --quiet tbg-origins-edge.service; then
    mode=$(python3 "$release/ops/release_contract.py" plan "$previous/release-contract.json" "$release/release-contract.json")
    exec /bin/bash "$release/ops/live-authority.sh" promote "$release" "$mode" "$previous"
fi
[[ ! -e /var/lib/tbg-origins-live/active || ! -e $previous/release-contract.json ]] || {
    echo 'The installed gateway needs recovery before another promotion.' >&2; exit 1; }
source "$release/ops/edge-admissions.sh"
stamp=$(date -u +%Y%m%d%H%M%S)
backup="/var/backups/tbg-origins/$(basename "$release")-$stamp"
install -d -m 0700 "$backup"
unit=/etc/systemd/system/tbg-origins.service
cp -p "$unit" "$backup/server.service"
bots_were_active=0
bots_were_enabled=0
systemctl is-enabled --quiet tbg-origins-bots.service && bots_were_enabled=1
systemctl is-active --quiet tbg-origins-bots.service && bots_were_active=1
old_digest=$(sha256sum "$previous/content/catalog.json" | cut -d' ' -f1)
new_digest=$(sha256sum "$release/content/catalog.json" | cut -d' ' -f1)
migrate() (
    set -a
    . /etc/tbg-origins/migrator.env
    export TBG_ORIGINS_CONTENT_DIR="$1"
    shift
    exec "$release/tbg-world-server" "$@"
)
ready() {
    local url=http://127.0.0.1:8787
    for _ in {1..80}; do
        if [[ "$(curl -fsS --max-time 1 http://127.0.0.1:8788/health 2>/dev/null)" == ready ]]; then break; fi
        sleep .1
    done
    [[ "$(curl -fsS --max-time 1 http://127.0.0.1:8788/health)" == ready ]] || return 1
    curl -fsS --max-time 2 "$url/account/options" |
        python3 -c 'import json,sys; d=json.load(sys.stdin); assert d["mail_available"] and len(d["appearances"])==3' || return 1
    # Exercise the real read-only authentication adapter without creating a production identity.
    if [[ "$1" == candidate ]]; then
        local status
        status=$(printf '{"action":"check_session","session":"%064d"}' 0 | curl -sS --max-time 2 -o /dev/null -w '%{http_code}' \
            -H 'Content-Type: application/json' --data-binary @- "$url/account/api") || return 1
        [[ "$status" == 401 ]] || return 1
    fi
}
on_exit() {
    local status=$?
    trap - EXIT INT TERM HUP
    if (( status != 0 )); then
        if ! bootstrap_reconcile; then
            echo "Automatic restoration failed. Admissions remain held unless readiness already passed. Backup: $backup" >&2
        fi
    fi
    exit "$status"
}
bootstrap_arm
trap on_exit EXIT
trap 'exit 130' INT TERM HUP
if (( bots_were_active )); then systemctl stop tbg-origins-bots.service; fi
gate_prepare
gate_close
gate_probe || { echo "Caddy UID did not reach the holding listener." >&2; exit 1; }
# Every new Caddy TCP connection is now held. A pre-existing player, HTTP request or
# handshake can finish naturally. A busy world returns immediately to its old release.
old_idle || { echo 'Existing upstream connections are active; promotion deferred.' >&2; exit 75; }
bootstrap_stage sealed
echo "Admissions sealed; zero old upstream sockets."
bootstrap_stage stopping
systemctl stop tbg-origins.service
sudo -u postgres pg_dump --create -Fc tbg_origins > "$backup/world.dump"
pg_restore --list "$backup/world.dump" >/dev/null
bootstrap_stage dumped
bootstrap_stage migrating
if [[ $new_digest != "$old_digest" ]]; then
    migrate "$previous/content" migrate
    migrate "$release/content" rebind-catalog "$old_digest"
fi
migrate "$release/content" migrate
ln -sfnT "$release" /opt/tbg-origins/current
/bin/bash "$release/ops/live-authority.sh" bootstrap "$release"
ready candidate
systemctl is-active --quiet tbg-origins-edge.service
systemctl is-active --quiet tbg-origins-authority@a.service
if systemctl cat tbg-origins-bots.service >/dev/null 2>&1; then systemctl disable --now tbg-origins-bots.service; fi
# Once the first queue can write, restoring an older dump would discard accepted work.
bootstrap_stage committed
trap - EXIT INT TERM HUP
gate_open
bootstrap_done
echo "Origins is ready at $(readlink -e /opt/tbg-origins/current). Verified backup: $backup/world.dump"
