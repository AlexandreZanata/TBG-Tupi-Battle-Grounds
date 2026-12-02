#!/usr/bin/env bash
# Offer the existing Origins fixture contract from a fresh user-owned PostgreSQL 19 instance.
set -euo pipefail
umask 077
[[ $# -gt 0 ]] || exit 2
scripts=$(cd "$(dirname "$0")" && pwd)
pgbin=${TBG_TEST_PG_BIN:-/usr/lib/postgresql/19/bin}
[[ -x $pgbin/initdb && -x $pgbin/pg_ctl ]] || { echo 'PostgreSQL 19 server tools unavailable' >&2;exit 2; }
root=$(mktemp -d /tmp/tbg-pg-frontier.XXXXXXXX)
chmod 700 "$root"
cleanup(){
    if [[ -f $root/data/postmaster.pid ]];then "$pgbin/pg_ctl" -D "$root/data" -m fast -w stop >/dev/null || true;fi
    rm -rf -- "$root"
}
trap cleanup EXIT
trap 'exit 130' INT TERM
mkdir "$root/socket"
port=$(python3 - <<'PY'
import socket
with socket.socket() as s:
    s.bind(("127.0.0.1",0));print(s.getsockname()[1])
PY
)
export PATH="$pgbin:$PATH" POSTGRES_USER=tbg_origins_bootstrap TBG_ORIGINS_DB_NAME=tbg_origins_test
export TBG_ORIGINS_PG_MIGRATOR_PASSWORD TBG_ORIGINS_PG_RUNTIME_PASSWORD
TBG_ORIGINS_PG_MIGRATOR_PASSWORD=$(openssl rand -hex 24)
TBG_ORIGINS_PG_RUNTIME_PASSWORD=$(openssl rand -hex 24)
openssl rand -hex 24 >"$root/admin"
"$pgbin/initdb" -D "$root/data" -U "$POSTGRES_USER" --pwfile="$root/admin" --auth-local=scram-sha-256 --auth-host=scram-sha-256 --no-locale >/dev/null
"$pgbin/pg_ctl" -D "$root/data" -l "$root/pg.log" -o "-h 127.0.0.1 -p $port -k $root/socket -c shared_buffers=48MB" -w start >/dev/null
export PGHOST="$root/socket" PGPORT="$port" PGPASSWORD
PGPASSWORD=$(cat "$root/admin")
bash "$scripts/origins-postgres-init.sh"
unset PGPASSWORD
export TBG_ORIGINS_TEST_MIGRATOR_URL="postgresql://tbg_origins_migrator:$TBG_ORIGINS_PG_MIGRATOR_PASSWORD@127.0.0.1:$port/tbg_origins_test"
export TBG_ORIGINS_TEST_RUNTIME_URL="postgresql://tbg_origins_runtime:$TBG_ORIGINS_PG_RUNTIME_PASSWORD@127.0.0.1:$port/tbg_origins_test"
TBG_FRONTIER_IN_FIXTURE=yes "$@"
