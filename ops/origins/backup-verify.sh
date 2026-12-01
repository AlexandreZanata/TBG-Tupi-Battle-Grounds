#!/usr/bin/env bash
# Automated PostgreSQL consistent backup, SHA-256 checksum, isolated restore test, and retention pruning (BE22).
set -euo pipefail

BACKUP_DIR="${TBG_BACKUP_DIR:-/opt/tbg-origins/backups}"
DB_NAME="${TBG_DB_NAME:-tbg_origins}"
VERIFY_DB="${TBG_VERIFY_DB:-tbg_origins_restore_check}"
RETENTION_DAYS="${TBG_BACKUP_RETENTION_DAYS:-7}"
MIN_FREE_GIB="${TBG_MIN_FREE_GIB:-15}"

mkdir -p "$BACKUP_DIR"

free_gib=$(df -BG --output=avail "$BACKUP_DIR" | tail -n 1 | tr -dc '0-9')
if [[ -n "$free_gib" && "$free_gib" -lt "$MIN_FREE_GIB" ]]; then
  echo "ERROR: refusing backup with ${free_gib} GiB free (< ${MIN_FREE_GIB} GiB floor)" >&2
  exit 1
fi

stamp=$(date -u +%Y%m%dT%H%M%SZ)
dump_file="${BACKUP_DIR}/${DB_NAME}_${stamp}.dump"

echo "INFO: dumping ${DB_NAME} to ${dump_file}"
sudo -u postgres pg_dump -Fc --no-owner --no-privileges "$DB_NAME" -f "$dump_file"
sha256sum "$dump_file" > "${dump_file}.sha256"
sha256sum -c "${dump_file}.sha256"

echo "INFO: verifying restore into ephemeral database ${VERIFY_DB}"
trap 'sudo -u postgres dropdb --if-exists "$VERIFY_DB" >/dev/null 2>&1 || true' EXIT
sudo -u postgres dropdb --if-exists "$VERIFY_DB"
sudo -u postgres createdb "$VERIFY_DB"
sudo -u postgres pg_restore --no-owner --no-privileges -d "$VERIFY_DB" "$dump_file"

neg_wallets=$(sudo -u postgres psql -Atqc \
  "SELECT COUNT(*) FROM tbg_origins.character_balances WHERE balance < 0" "$VERIFY_DB")
if [[ "$neg_wallets" != "0" ]]; then
  echo "ERROR: negative character_balances detected in backup verification (${neg_wallets})" >&2
  exit 1
fi

echo "INFO: restore verification passed (0 negative balances)"
find "$BACKUP_DIR" -type f \( -name "*.dump" -o -name "*.sha256" \) -mtime +"$RETENTION_DAYS" -delete
echo "INFO: backup complete: ${dump_file}"
