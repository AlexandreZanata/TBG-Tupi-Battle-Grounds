#!/usr/bin/env bash
# Pulls verified PostgreSQL backup dumps from the VPS to the owner's local PC over SSH/rsync,
# verifies every SHA-256 checksum locally, and prunes old local copies (`BE22`, Decision 9).
#
# Run this script FROM YOUR LOCAL PC (never on the VPS); requires no paid cloud service.
#
# Example:
#   TBG_VPS_HOST=tupibg-vps ./ops/origins/pull-backups-offhost.sh
#
# Environment variables:
#   TBG_VPS_HOST              SSH host alias configured in ~/.ssh/config (default: tupibg-vps)
#   TBG_REMOTE_BACKUP_DIR     Backup dir on the VPS (default: /var/backups/tbg-origins)
#   TBG_LOCAL_BACKUP_DIR      Local destination directory (default: $HOME/backups/tbg-origins)
#   TBG_LOCAL_RETENTION_DAYS  Local retention in days (default: 30; VPS keeps 7 days)
#   TBG_RSYNC_REMOTE_PATH     Optional sudo rsync path on VPS if backups dir is root-only
#                             (default: "sudo rsync")
set -euo pipefail
umask 077

VPS_HOST="${TBG_VPS_HOST:-tupibg-vps}"
REMOTE_DIR="${TBG_REMOTE_BACKUP_DIR:-/var/backups/tbg-origins}"
LOCAL_DIR="${TBG_LOCAL_BACKUP_DIR:-${HOME}/backups/tbg-origins}"
LOCAL_RETENTION_DAYS="${TBG_LOCAL_RETENTION_DAYS:-30}"
RSYNC_PATH="${TBG_RSYNC_REMOTE_PATH:-sudo rsync}"

fail() {
	echo "ERROR: $*" >&2
	exit 1
}

command -v rsync >/dev/null 2>&1 || fail "rsync is required on the local workstation"
command -v sha256sum >/dev/null 2>&1 || fail "sha256sum is required on the local workstation"
[[ "$REMOTE_DIR" == /* ]] || fail "TBG_REMOTE_BACKUP_DIR must be an absolute path"
[[ "$LOCAL_DIR" == /* ]] || fail "TBG_LOCAL_BACKUP_DIR must be an absolute path"
[[ "$LOCAL_RETENTION_DAYS" =~ ^[1-9][0-9]*$ ]] || fail "TBG_LOCAL_RETENTION_DAYS must be a positive integer"

install -d -m 0700 "$LOCAL_DIR"

echo "INFO: pulling verified dumps from ${VPS_HOST}:${REMOTE_DIR} -> ${LOCAL_DIR}"
rsync -avz --partial --protect-args \
	--rsync-path="$RSYNC_PATH" \
	--include='*.dump' \
	--include='*.dump.sha256' \
	--exclude='*' \
	"${VPS_HOST}:${REMOTE_DIR}/" "${LOCAL_DIR}/"

chmod 0600 "${LOCAL_DIR}"/*.dump "${LOCAL_DIR}"/*.dump.sha256 2>/dev/null || true

checked=0
while IFS= read -r -d '' sha_file; do
	echo "INFO: verifying $(basename "$sha_file")"
	(cd "$LOCAL_DIR" && sha256sum -c -- "$(basename "$sha_file")")
	checked=$((checked + 1))
done < <(find "$LOCAL_DIR" -maxdepth 1 -type f -name '*.dump.sha256' -print0)

((checked > 0)) || fail "no .dump.sha256 files found after pull from ${VPS_HOST}:${REMOTE_DIR}"
echo "INFO: verified ${checked} backup checksum file(s) locally"

echo "INFO: pruning local backups older than ${LOCAL_RETENTION_DAYS} days"
find "$LOCAL_DIR" -maxdepth 1 -type f \( -name '*.dump' -o -name '*.dump.sha256' \) \
	-mtime +"$LOCAL_RETENTION_DAYS" -print -delete

echo "INFO: off-host backup pull complete (${LOCAL_DIR})"
