#!/usr/bin/env bash
# Run one command against a disposable, loopback-only Origins PostgreSQL fixture.
#
#   scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server --test p07_server_contract
#
# The fixture exports TBG_ORIGINS_TEST_MIGRATOR_URL and TBG_ORIGINS_TEST_RUNTIME_URL,
# uses generated one-time passwords and removes its volume on exit.
set -eu

if [ "$#" -eq 0 ]; then
  echo "usage: $0 <command> [arguments...]" >&2
  exit 2
fi

root="$(cd "$(dirname "$0")/.." && pwd)"
fixture="$(mktemp -d)"
project="tbg-origins-fixture-$(openssl rand -hex 6)"
migrator="$(openssl rand -hex 24)"
runtime="$(openssl rand -hex 24)"
umask 077
cat >"$fixture/postgres.env" <<ENV
TBG_ORIGINS_DB_NAME=tbg_origins_test
TBG_ORIGINS_PG_PORT=0
TBG_ORIGINS_PG_ADMIN_PASSWORD=$(openssl rand -hex 24)
TBG_ORIGINS_PG_MIGRATOR_PASSWORD=$migrator
TBG_ORIGINS_PG_RUNTIME_PASSWORD=$runtime
ENV

compose_fixture() {
  docker compose --env-file "$fixture/postgres.env" \
    -f "$root/compose.origins.yaml" -p "$project" "$@"
}

cleanup() {
  compose_fixture down --volumes >/dev/null 2>&1 || true
  rm -f "$fixture/postgres.env"
  rmdir "$fixture" 2>/dev/null || true
}
trap cleanup EXIT

compose_fixture up -d --wait >/dev/null
endpoint="$(compose_fixture port postgres 5432)"
export TBG_ORIGINS_TEST_MIGRATOR_URL="postgresql://tbg_origins_migrator:$migrator@$endpoint/tbg_origins_test"
export TBG_ORIGINS_TEST_RUNTIME_URL="postgresql://tbg_origins_runtime:$runtime@$endpoint/tbg_origins_test"
export TBG_ORIGINS_TEST_POSTGRES_CONTAINER="$(compose_fixture ps -q postgres)"
"$@"
