#!/bin/sh
# Install an uploaded Origins release directory and switch the service to it.
# Usage on the host: sudo ops/install-release.sh /opt/tbg-origins/releases/<release>
set -eu
release="$1"
test -x "$release/tbg-world-server" && test -x "$release/tbg-world-loadtest" && test -f "$release/content/catalog.json"
(cd "$release" && sha256sum -c SHA256SUMS >/dev/null)
previous="$(readlink /opt/tbg-origins/current || true)"
# Run the release's server as the migrator role against a chosen content directory.
migrator() {
	env $(grep -v '^#' /etc/tbg-origins/migrator.env | xargs) \
		TBG_ORIGINS_CONTENT_DIR="$1" "$release/tbg-world-server" "$2" ${3:+"$3"}
}
resume_previous() {
	systemctl start tbg-origins.service tbg-origins-bots.service
	echo "$1; the previous release keeps serving" >&2
	exit 1
}
# A changed gameplay catalog is rebound from the old digest (ADR-0024).
old_digest=""
if [ -n "$previous" ] && ! cmp -s "$previous/content/catalog.json" "$release/content/catalog.json"; then
	old_digest="$(sha256sum "$previous/content/catalog.json" | cut -d' ' -f1)"
fi
install -m 0644 "$release/ops/systemd/tbg-origins.service" /etc/systemd/system/tbg-origins.service
install -m 0644 "$release/ops/systemd/tbg-origins-bots.service" /etc/systemd/system/tbg-origins-bots.service
systemctl daemon-reload
systemctl stop tbg-origins-bots.service 2>/dev/null || true
systemctl stop tbg-origins.service 2>/dev/null || true
# A consistent dump before any schema or catalog change.
install -d -m 0700 /var/backups/tbg-origins
dump="/var/backups/tbg-origins/$(basename "$release")-$(date -u +%Y%m%dT%H%M%SZ).dump"
sudo -u postgres pg_dump -Fc tbg_origins >"$dump"
if [ -n "$old_digest" ] && ! migrator "$release/content" rebind-catalog "$old_digest"; then
	# A rebind needs the current schema and a migration verifies the stored
	# catalog: when the schema is behind, migrate under the previous catalog
	# first (the new server must still read it), then rebind.
	migrator "$previous/content" migrate || resume_previous "catalog rebind and migration failed"
	if ! migrator "$release/content" rebind-catalog "$old_digest"; then
		sudo -u postgres pg_restore --clean --if-exists -d tbg_origins "$dump"
		resume_previous "catalog rebind failed and the database was restored"
	fi
fi
ln -sfn "$release" /opt/tbg-origins/current
# Migrations run with the separate migrator role, never the runtime role.
migrator /opt/tbg-origins/current/content migrate
systemctl enable --now tbg-origins.service
systemctl enable --now tbg-origins-bots.service
systemctl --no-pager --lines=0 status tbg-origins.service tbg-origins-bots.service | grep -E "Active|Loaded"
