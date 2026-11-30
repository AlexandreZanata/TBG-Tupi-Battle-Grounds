#!/bin/sh
# Install an uploaded Origins release directory and switch the service to it.
# Usage on the host: sudo ops/install-release.sh /opt/tbg-origins/releases/<release>
set -eu
release="$1"
test -x "$release/tbg-world-server" && test -x "$release/tbg-world-loadtest" && test -f "$release/content/catalog.json"
(cd "$release" && sha256sum -c SHA256SUMS >/dev/null)
install -m 0644 "$release/ops/systemd/tbg-origins.service" /etc/systemd/system/tbg-origins.service
install -m 0644 "$release/ops/systemd/tbg-origins-bots.service" /etc/systemd/system/tbg-origins-bots.service
systemctl daemon-reload
systemctl stop tbg-origins-bots.service 2>/dev/null || true
systemctl stop tbg-origins.service 2>/dev/null || true
ln -sfn "$release" /opt/tbg-origins/current
# Migrations run with the separate migrator role, never the runtime role.
env $(grep -v '^#' /etc/tbg-origins/migrator.env | xargs) \
	TBG_ORIGINS_CONTENT_DIR=/opt/tbg-origins/current/content \
	/opt/tbg-origins/current/tbg-world-server migrate
systemctl enable --now tbg-origins.service
systemctl enable --now tbg-origins-bots.service
systemctl --no-pager --lines=0 status tbg-origins.service tbg-origins-bots.service | grep -E "Active|Loaded"
