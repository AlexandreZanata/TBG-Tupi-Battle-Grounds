#!/usr/bin/env bash
# Stage the ADR-0056 equipment demo on a disposable loopback world: explorer A in front of the
# Explorer's Outfitter with signed wearables in the bag (a mix of sets, accessories and one worn
# piece) plus outfitter materials, and explorer B beside A to watch the attire change.
# Usage: scripts/origins-outfit-demo.sh SERVER CONTENT STAGE_DIR
# STAGE_DIR receives a.key, b.key, endpoint and ready. Write "REGION X Z" to STAGE_DIR/next (after
# closing the client) to restart the authority with explorer A there; ready reappears.
# Touch STAGE_DIR/stop to end the world.
set -euo pipefail
umask 077
script_dir=$(cd "$(dirname "$0")" && pwd)
if [[ ${TBG_OUTFIT_IN_FIXTURE:-} != yes ]]; then
    exec "$script_dir/origins-db-fixture.sh" env TBG_OUTFIT_IN_FIXTURE=yes "$0" "$@"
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
# Explorer A (the first character) made these pieces earlier: signed, full durability except a
# worn-out pair of boots, all in the bag from slot 10. The materials cover a craft and a repair.
sql <<'SQL'
CREATE TEMP TABLE me AS
SELECT c.character_id AS id,
    COALESCE((SELECT a.display_name FROM tbg_origins.account_characters a
              WHERE a.world_id = 1 AND a.character_id = c.character_id),
             '#' || c.character_id::text) AS name
FROM tbg_origins.characters c WHERE c.world_id = 1 ORDER BY c.character_id LIMIT 1;
CREATE TEMP TABLE pieces AS
SELECT gen_random_uuid() AS made, p.item, p.slot, p.wear
FROM (VALUES ('explorer_tunic', 10, 100), ('explorer_trousers', 11, 100),
             ('explorer_boots', 12, 35), ('explorer_gloves', 13, 100),
             ('explorer_belt', 14, 100), ('explorer_backpack', 15, 100),
             ('hunter_hood', 16, 100), ('hunter_jerkin', 17, 100),
             ('herbalist_coat', 18, 100), ('bone_helmet', 19, 100),
             ('bone_cuirass', 20, 100), ('colossus_cuirass', 21, 100),
             ('hunter_cloak', 22, 100), ('bone_amulet', 23, 100),
             ('fiber_ring', 24, 100), ('trail_lantern', 25, 100)) AS p(item, slot, wear);
INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id, owner_character_id,
    location_kind, location_ref, durability, max_durability, origin, crafted_by, crafted_by_name)
SELECT p.made, 1, p.item, me.id, 'Inventory', 'char:' || me.id || ':slot:' || p.slot,
    d.max_durability * p.wear / 100, d.max_durability, 'crafted', me.id, me.name
FROM pieces p CROSS JOIN me JOIN tbg_origins.item_definitions d ON d.item_id = p.item;
INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity,
    instance_id)
SELECT 1, me.id, p.slot, p.item, 1, p.made FROM pieces p CROSS JOIN me;
INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
SELECT 1, me.id, s.slot, s.item, s.quantity FROM me,
    (VALUES (26, 'woven_cloth', 8), (27, 'fiber_rope', 6), (28, 'treated_leather', 4),
            (29, 'plant_fiber', 4)) AS s(slot, item, quantity);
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
# In front of the Explorer's Outfitter counter (2800, -3765), B a few steps away.
place min capital 2800 -3600
place max capital 2500 -3300
echo "ws://127.0.0.1:$game/ws" >"$stage/endpoint"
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
    # A clean drain writes positions and wear before the next scene.
    kill -INT "$authority"
    wait "$authority" || true
    authority=
    [[ -f $stage/stop ]] && break
    read -r region x z <"$stage/next"
    rm -f "$stage/next"
    place min "$region" "$x" "$z"
done
sql >"$stage/outfit.txt" <<'SQL'
SELECT i.item_id, i.origin, i.upgrade_level, i.durability, i.max_durability, i.location_kind,
       i.location_ref, i.crafted_by_name
FROM tbg_origins.item_instances i JOIN tbg_origins.item_definitions d USING (item_id)
WHERE d.category = 'Equipment' ORDER BY i.location_kind, i.location_ref;
SELECT * FROM tbg_origins.explorer_outfit ORDER BY character_id, slot;
SELECT * FROM tbg_origins.explorer_outfit_receipts ORDER BY revision;
SQL
