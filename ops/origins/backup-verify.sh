#!/usr/bin/env bash
# Dumps the Origins database, checksums the dump, restores it into a throwaway database,
# checks the restored contents, and prunes this script's own old dumps (BE22).
#
# Usage on the database host: sudo /opt/tbg-origins/current/ops/backup-verify.sh
#
# After the restore it checks exactly this, and nothing more:
#   - the tbg_origins schema exists and tbg_origins.schema_migrations has rows;
#   - tbg_origins.backend_schema_migrations has rows, when any backend table exists;
#   - no negative character_balances.balance, when that table exists;
#   - no negative wallet_accounts.available or .reserved, when that table exists;
#   - the wallet_entries of every transaction sum to zero, when that table exists;
#   - it reports the row count of every tbg_origins table (counts only, never contents).
# It makes no off-host or encrypted copy: the dump stays on this host's disk.
set -euo pipefail
umask 077

BACKUP_DIR="${TBG_BACKUP_DIR:-/var/backups/tbg-origins}"
DB_NAME="${TBG_DB_NAME:-tbg_origins}"
VERIFY_DB="${TBG_VERIFY_DB:-tbg_origins_restore_check}"
RETENTION_DAYS="${TBG_BACKUP_RETENTION_DAYS:-7}"
MIN_FREE_GIB="${TBG_MIN_FREE_GIB:-15}"
readonly LOCK_FILE=/run/lock/tbg-origins-backup-verify.lock
readonly NAME_RE='^[a-z_][a-z0-9_]{0,62}$'

fail() {
	echo "ERROR: $*" >&2
	exit 1
}

# Free GiB on the filesystem holding $1, or a failure when it cannot be read.
free_gib() {
	local gib
	gib=$(df -BG --output=avail "$1" | tail -n 1 | tr -dc '0-9')
	[[ -n "$gib" ]] || fail "could not read free space for $1"
	echo "$gib"
}

# One SQL statement against database $1, unaligned and tuples only; peer auth, no password.
sql() {
	sudo -u postgres psql -X -A -t -q -v ON_ERROR_STOP=1 -d "$1" -c "$2"
}

# Whether tbg_origins.$1 exists in the restored copy; a query error aborts instead of reading as "absent".
has_table() {
	local present
	present=$(sql "$VERIFY_DB" "SELECT to_regclass('tbg_origins.$1') IS NOT NULL") ||
		fail "could not inspect the restored database"
	[[ "$present" == t ]]
}

# Fails unless the count query $2 returns 0; $1 names the violation.
expect_zero() {
	local count
	count=$(sql "$VERIFY_DB" "$2")
	[[ "$count" == 0 ]] || fail "restored backup has ${count} $1"
	echo "INFO: ok: 0 $1"
}

# The verify database is dropped and recreated, so it must never be able to name the live one.
[[ "$EUID" -eq 0 ]] || fail "run as root: the backup directory is root-only"
[[ "$DB_NAME" =~ $NAME_RE ]] || fail "TBG_DB_NAME must match ${NAME_RE}"
[[ "$VERIFY_DB" =~ $NAME_RE ]] || fail "TBG_VERIFY_DB must match ${NAME_RE}"
[[ "$VERIFY_DB" == *_restore_check ]] || fail "TBG_VERIFY_DB must end in _restore_check"
[[ "$VERIFY_DB" != "$DB_NAME" ]] || fail "TBG_VERIFY_DB must differ from TBG_DB_NAME"
[[ "$BACKUP_DIR" == /* ]] || fail "TBG_BACKUP_DIR must be an absolute path"
[[ "$RETENTION_DAYS" =~ ^[1-9][0-9]*$ ]] || fail "TBG_BACKUP_RETENTION_DAYS must be a positive integer"
[[ "$MIN_FREE_GIB" =~ ^[0-9]+$ ]] || fail "TBG_MIN_FREE_GIB must be a non-negative integer"

# sudo -u postgres would otherwise warn that it cannot enter root's working directory.
cd /
# Two concurrent runs would drop each other's verify database.
exec 9>"$LOCK_FILE"
flock -n 9 || fail "another backup-verify run holds ${LOCK_FILE}"

install -d -o root -g root -m 0700 "$BACKUP_DIR"
backup_free=$(free_gib "$BACKUP_DIR")
((backup_free >= MIN_FREE_GIB)) || fail "refusing backup with ${backup_free} GiB free (< ${MIN_FREE_GIB} GiB floor)"

stamp=$(date -u +%Y%m%dT%H%M%SZ)
dump_name="${DB_NAME}_${stamp}.dump"
dump_file="${BACKUP_DIR}/${dump_name}"
partial="${dump_file}.partial"
trap 'rm -f -- "$partial"; sudo -u postgres dropdb --if-exists "$VERIFY_DB" >/dev/null 2>&1 || true' EXIT

# Root's shell writes the file, so postgres needs no access to the directory and umask 077
# makes the dump 0600. A full-fidelity dump (owners and grants kept) for a real recovery.
echo "INFO: dumping ${DB_NAME} to ${dump_file}"
# shellcheck disable=SC2024 # the root-side redirect is intended
sudo -u postgres pg_dump -Fc "$DB_NAME" >"$partial"
mv -- "$partial" "$dump_file"
(cd "$BACKUP_DIR" && sha256sum -- "$dump_name" >"${dump_name}.sha256" && sha256sum -c -- "${dump_name}.sha256")

# The throwaway copy lands in the live cluster: keep the floor free after it is restored.
data_dir=$(sql postgres "SHOW data_directory")
db_gib=$(sql postgres "SELECT ceil(pg_database_size('${DB_NAME}') / 1073741824.0)::bigint")
data_free=$(free_gib "$data_dir")
((data_free >= MIN_FREE_GIB + db_gib)) ||
	fail "refusing restore check: ${data_free} GiB free for PostgreSQL, need ${MIN_FREE_GIB} + ${db_gib} GiB"

echo "INFO: restoring into throwaway database ${VERIFY_DB}"
sudo -u postgres dropdb --if-exists "$VERIFY_DB"
sudo -u postgres createdb "$VERIFY_DB"
# shellcheck disable=SC2024 # root opens the 0600 dump and hands postgres only the descriptor
sudo -u postgres pg_restore --exit-on-error --no-owner --no-privileges -d "$VERIFY_DB" <"$dump_file"

[[ "$(sql "$VERIFY_DB" "SELECT to_regnamespace('tbg_origins') IS NOT NULL")" == t ]] ||
	fail "restored backup has no tbg_origins schema"
has_table schema_migrations || fail "restored backup has no tbg_origins.schema_migrations"
versions=$(sql "$VERIFY_DB" "SELECT string_agg(version::text, ',' ORDER BY version) FROM tbg_origins.schema_migrations")
[[ -n "$versions" ]] || fail "restored backup has an empty tbg_origins.schema_migrations"
echo "INFO: foundation migrations: ${versions}"

if has_table backend_schema_migrations; then
	versions=$(sql "$VERIFY_DB" "SELECT string_agg(version::text, ',' ORDER BY version) FROM tbg_origins.backend_schema_migrations")
	[[ -n "$versions" ]] || fail "restored backup has backend tables but an empty backend_schema_migrations"
	echo "INFO: backend migrations: ${versions}"
elif has_table wallet_accounts || has_table wallet_entries; then
	fail "restored backup has wallet tables but no backend_schema_migrations"
else
	echo "INFO: no backend tables in this backup; backend checks skipped"
fi

if has_table character_balances; then
	expect_zero "negative character_balances rows" \
		"SELECT count(*) FROM tbg_origins.character_balances WHERE balance < 0"
fi
if has_table wallet_accounts; then
	expect_zero "negative wallet_accounts rows" \
		"SELECT count(*) FROM tbg_origins.wallet_accounts WHERE available < 0 OR reserved < 0"
fi
if has_table wallet_entries; then
	expect_zero "wallet transactions whose entries do not sum to zero" \
		"SELECT count(*) FROM (SELECT tx_id FROM tbg_origins.wallet_entries GROUP BY tx_id HAVING sum(delta_amount) <> 0) AS unbalanced"
fi

echo "INFO: restored row counts:"
sql "$VERIFY_DB" "SELECT format('  %s %s', c.relname,
	(xpath('/row/n/text()', query_to_xml(format('SELECT count(*) AS n FROM %I.%I', n.nspname, c.relname), false, true, '')))[1]::text)
	FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
	WHERE n.nspname = 'tbg_origins' AND c.relkind IN ('r', 'p') ORDER BY c.relname"

echo "INFO: restore check passed; pruning this script's dumps older than ${RETENTION_DAYS} days"
# Only this script's own names: install-release.sh dumps in the same directory are kept.
find "$BACKUP_DIR" -maxdepth 1 -type f \( \
	-name "${DB_NAME}_????????T??????Z.dump" -o \
	-name "${DB_NAME}_????????T??????Z.dump.sha256" -o \
	-name "${DB_NAME}_????????T??????Z.dump.partial" \) \
	-mtime +"$RETENTION_DAYS" -print -delete
echo "INFO: backup verified: ${dump_file}"
