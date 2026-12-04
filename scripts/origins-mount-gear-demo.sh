#!/usr/bin/env bash
# Stage the ECO05 mount gear demo on a disposable loopback world: explorer A with a bone plate
# to sell for coins and the Mount Artisan's materials, explorer B waiting at Casa da Montaria
# to watch, and a dev authority that moves A between scenes.
# Usage: scripts/origins-mount-gear-demo.sh SERVER CONTENT STAGE_DIR
# STAGE_DIR receives a.key, b.key, endpoint and ready. Write "REGION X Z" to STAGE_DIR/next (after
# closing the client) to restart the authority with the explorer there; ready reappears.
# Touch STAGE_DIR/stop to end the world.
set -euo pipefail
umask 077
script_dir=$(cd "$(dirname "$0")" && pwd)
if [[ ${TBG_GEAR_IN_FIXTURE:-} != yes ]]; then
    exec "$script_dir/origins-db-fixture.sh" env TBG_GEAR_IN_FIXTURE=yes "$0" "$@"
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
"$server" issue --dev "$stage/a.key" >/dev/null 2>&1
"$server" issue --dev "$stage/b.key" >/dev/null 2>&1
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
# Explorer A (the first character) brings what the hunt and the forge left: a bone plate to
# sell for the barding's fee and the artisan's leather, plates, rope and wood.
sql <<'SQL'
CREATE TEMP TABLE me AS
SELECT min(character_id) AS id FROM tbg_origins.characters WHERE world_id = 1;
INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
SELECT 1, me.id, s.slot, s.item, s.quantity FROM me,
    (VALUES (10, 'bone_plate', 2), (11, 'treated_leather', 2), (12, 'fiber_rope', 4),
            (13, 'treated_wood', 2), (14, 'reinforced_leather', 2),
            (15, 'reinforced_bone_plate', 2)) AS s(slot, item, quantity);
SQL
# place WHO REGION X Z, WHO being min (explorer A) or max (explorer B).
place() {
    sql <<SQL
UPDATE tbg_origins.character_locations
SET region_id = (SELECT region_id FROM tbg_origins.regions WHERE world_id = 1 AND region_content_id = '$2'),
    x_cm = $3, z_cm = $4
WHERE world_id = 1 AND character_id = (SELECT $1(character_id) FROM tbg_origins.characters WHERE world_id = 1);
SQL
}
place min capital -3445 -300
place max capital 1830 -1000
echo "ws://127.0.0.1:$game/ws" >"$stage/endpoint"
echo "$TBG_ORIGINS_MIGRATOR_URL" >"$stage/migrator"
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
    # A clean drain writes positions and weapon wear before the next scene.
    kill -INT "$authority"
    wait "$authority" || true
    authority=
    [[ -f $stage/stop ]] && break
    read -r region x z <"$stage/next"
    rm -f "$stage/next"
    place min "$region" "$x" "$z"
done
"$server" economy all >"$stage/economy.json" 2>"$stage/economy.log" || true
sql >"$stage/gear.txt" <<'SQL'
SELECT i.item_id, i.origin, i.upgrade_level, i.durability, i.max_durability, i.location_kind,
       i.location_ref, i.bound, i.crafted_by_name
FROM tbg_origins.item_instances i JOIN tbg_origins.item_definitions d USING (item_id)
WHERE d.category = 'MountGear' ORDER BY i.created_at;
SELECT * FROM tbg_origins.mount_gear_receipts ORDER BY revision;
SQL
rm -f "$stage/migrator"
