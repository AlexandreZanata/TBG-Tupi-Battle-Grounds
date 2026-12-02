#!/usr/bin/env bash
# Promote a verified Origins release on the single-listener host with a recoverable database.
set -Eeuo pipefail
umask 077
release=$(realpath "${1:?provide the uploaded release directory}")
[[ $(dirname "$release") == /opt/tbg-origins/releases && -x $release/tbg-world-server ]]
(cd "$release" && sha256sum -c --quiet SHA256SUMS)
previous=$(readlink -e /opt/tbg-origins/current)
[[ -x $previous/tbg-world-server && -f $previous/content/catalog.json ]]
exec 9>/run/lock/tbg-origins-promote.lock
flock -n 9 || { echo 'Another promotion is active.' >&2; exit 1; }
stamp=$(date -u +%Y%m%d%H%M%S)
backup="/var/backups/tbg-origins/$(basename "$release")-$stamp"
install -d -m 0700 "$backup"
unit=/etc/systemd/system/tbg-origins.service
edge=/etc/caddy/tbg-origins.caddy
cp -p "$unit" "$backup/server.service"
cp -p "$edge" "$backup/origins.caddy"
bots_were_active=0
bots_were_enabled=0
systemctl is-enabled --quiet tbg-origins-bots.service && bots_were_enabled=1
systemctl is-active --quiet tbg-origins-bots.service && bots_were_active=1
old_digest=$(sha256sum "$previous/content/catalog.json" | cut -d' ' -f1)
new_digest=$(sha256sum "$release/content/catalog.json" | cut -d' ' -f1)
migrations_started=0
migrate() (
    set -a
    . /etc/tbg-origins/migrator.env
    export TBG_ORIGINS_CONTENT_DIR="$1"
    shift
    exec "$release/tbg-world-server" "$@"
)
rollback() {
    trap - ERR INT TERM
    echo 'Restoring the prior Origins release.' >&2
    systemctl stop tbg-origins.service
    if (( migrations_started )); then
        # Keep the failed database intact. The custom dump carries database grants and ownership.
        local failed="tbg_origins_failed_$stamp"
        sudo -u postgres psql -Xq -v ON_ERROR_STOP=1 -d postgres -c "ALTER DATABASE tbg_origins RENAME TO $failed"
        sudo -u postgres pg_restore --exit-on-error --create -d postgres < "$backup/world.dump"
    fi
    ln -sfnT "$previous" /opt/tbg-origins/current
    install -m 0644 "$backup/server.service" "$unit"
    install -m 0644 "$backup/origins.caddy" "$edge"
    systemctl daemon-reload
    systemctl start tbg-origins.service
    if (( bots_were_enabled )); then
        systemctl enable tbg-origins-bots.service || echo 'Previous companion enablement needs attention.' >&2
    fi
    if (( bots_were_active )); then
        systemctl start tbg-origins-bots.service || echo 'Previous companion service needs attention.' >&2
    fi
    if ! caddy validate --config /etc/caddy/Caddyfile >/dev/null || ! systemctl reload caddy; then
        echo 'Previous game service started; Caddy needs attention.' >&2
    fi
    exit 1
}
trap rollback ERR INT TERM
if (( bots_were_active )); then systemctl stop tbg-origins-bots.service; fi
systemctl stop tbg-origins.service
sudo -u postgres pg_dump --create -Fc tbg_origins > "$backup/world.dump"
pg_restore --list "$backup/world.dump" >/dev/null
migrations_started=1
if [[ $new_digest != "$old_digest" ]]; then
    migrate "$previous/content" migrate
    migrate "$release/content" rebind-catalog "$old_digest"
fi
migrate "$release/content" migrate
ln -sfnT "$release" /opt/tbg-origins/current
install -m 0644 "$release/ops/systemd/tbg-origins.service" "$unit"
install -m 0644 "$release/ops/caddy/origins.caddy" "$edge"
caddy validate --config /etc/caddy/Caddyfile >/dev/null
systemctl daemon-reload
systemctl start tbg-origins.service
for ((i=0;i<80;i++)); do
    if curl -fsS --max-time 1 http://127.0.0.1:8788/health 2>/dev/null | grep -qx ready; then break; fi
    sleep .2
done
curl -fsS --max-time 2 http://127.0.0.1:8788/health | grep -qx ready
curl -fsS --max-time 2 http://127.0.0.1:8787/account/ >/dev/null
systemctl reload caddy
if systemctl cat tbg-origins-bots.service >/dev/null 2>&1; then systemctl disable --now tbg-origins-bots.service; fi
systemctl is-active --quiet tbg-origins.service
trap - ERR INT TERM
echo "Origins is ready at $(readlink -e /opt/tbg-origins/current). Verified backup: $backup/world.dump"
