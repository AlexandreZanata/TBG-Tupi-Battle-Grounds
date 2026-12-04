#!/usr/bin/env bash
# Stage the Prehistoric Wildlife (ADR-0042) captures on a disposable loopback world: two explorers
# beside one habitat, and a dev authority that restarts with both moved to the next habitat.
# Usage: scripts/origins-wildlife-demo.sh SERVER CONTENT STAGE_DIR REGION X Z
# STAGE_DIR receives 0.key and 1.key (explorers A and B), game_port and ready. Write "REGION X Z"
# to STAGE_DIR/next (after closing the clients) to restart the authority with explorer A at
# (X, Z) cm and B 2.5 m east of it; ready reappears. Touch STAGE_DIR/stop to end the world.
set -euo pipefail
umask 077
script_dir=$(cd "$(dirname "$0")" && pwd)
if [[ ${TBG_WILDLIFE_IN_FIXTURE:-} != yes ]]; then
    exec "$script_dir/origins-db-fixture.sh" env TBG_WILDLIFE_IN_FIXTURE=yes "$0" "$@"
fi
server=$(realpath "$1")
content=$(realpath "$2")
mkdir -p "$3"
stage=$(realpath "$3")
read -r game ops < <(python3 - <<'PY'
import socket
with socket.socket() as a, socket.socket() as b:
    a.bind(("127.0.0.1", 0)); b.bind(("127.0.0.1", 0))
    print(a.getsockname()[1], b.getsockname()[1])
PY
)
export TBG_ORIGINS_GAME_BIND="127.0.0.1:$game" TBG_ORIGINS_OPS_BIND="127.0.0.1:$ops"
export TBG_ORIGINS_CONTENT_DIR="$content" TBG_ORIGINS_DB_URL="$TBG_ORIGINS_TEST_RUNTIME_URL"
export TBG_ORIGINS_MIGRATOR_URL="$TBG_ORIGINS_TEST_MIGRATOR_URL"
"$server" migrate >"$stage/migrate.log" 2>&1
"$server" issue --dev "$stage/0.key" >/dev/null 2>&1
"$server" issue --dev "$stage/1.key" >/dev/null 2>&1
# The host may lack a PostgreSQL client: use the fixture container's own, found by its port.
read -r db_user db_pass db_port db_name < <(python3 - "$TBG_ORIGINS_MIGRATOR_URL" <<'PY'
import sys, urllib.parse
u = urllib.parse.urlparse(sys.argv[1])
print(urllib.parse.unquote(u.username), urllib.parse.unquote(u.password), u.port, u.path.lstrip("/"))
PY
)
container=$(docker ps --filter "publish=$db_port" --format '{{.Names}}' | grep '^tbg-origins-fixture-' | head -n1)
[[ -n $container ]] || { echo "fixture container not found" >&2; exit 1; }
sql() {
    docker exec -i -e PGPASSWORD="$db_pass" "$container" \
        psql -h 127.0.0.1 -U "$db_user" -d "$db_name" -v ON_ERROR_STOP=1 -q
}
# place WHO REGION X Z, WHO being min (explorer A) or max (explorer B).
place() {
    sql <<SQL
UPDATE tbg_origins.character_locations
SET region_id = (SELECT region_id FROM tbg_origins.regions WHERE world_id = 1 AND region_content_id = '$2'),
    x_cm = $3, z_cm = $4
WHERE world_id = 1 AND character_id = (SELECT $1(character_id) FROM tbg_origins.characters WHERE world_id = 1);
SQL
}
both() {
    place min "$1" "$2" "$3"
    place max "$1" $(($2 + 250)) "$3"
}
both "$4" "$5" "$6"
echo "$game" >"$stage/game_port"
authority=
trap '[[ -n $authority ]] && { kill -INT "$authority" 2>/dev/null || true; wait "$authority" 2>/dev/null || true; }' EXIT
scene=0
while true; do
    scene=$((scene + 1))
    "$server" serve --dev >"$stage/server-$scene.log" 2>&1 &
    authority=$!
    for _ in {1..100}; do
        curl -fsS "http://127.0.0.1:$ops/health" >/dev/null 2>&1 && break
        sleep 0.12
    done
    touch "$stage/ready"
    until [[ -f $stage/next || -f $stage/stop ]]; do sleep 1; done
    rm -f "$stage/ready"
    # A clean drain writes positions before the next scene.
    kill -INT "$authority"
    wait "$authority" || true
    authority=
    [[ -f $stage/stop ]] && break
    read -r region x z <"$stage/next"
    rm -f "$stage/next"
    both "$region" "$x" "$z"
done
