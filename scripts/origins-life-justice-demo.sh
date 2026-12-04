#!/usr/bin/env bash
# Stage the ECO06 life and justice demo on a disposable loopback world: explorer A with healing
# consumables and explorer B with materials, both in the outer forest's capybara meadow, and a
# dev authority that restarts with either explorer moved between scenes.
# Usage: scripts/origins-life-justice-demo.sh SERVER CONTENT STAGE_DIR
# STAGE_DIR receives a.key, b.key, endpoint and ready. Write "WHO REGION X Z" (WHO: min for A,
# max for B) to STAGE_DIR/next (after closing the clients) to restart the authority with that
# explorer there; ready reappears. Touch STAGE_DIR/stop to end the world.
set -euo pipefail
umask 077
script_dir=$(cd "$(dirname "$0")" && pwd)
if [[ ${TBG_LIFE_IN_FIXTURE:-} != yes ]]; then
    exec "$script_dir/origins-db-fixture.sh" env TBG_LIFE_IN_FIXTURE=yes "$0" "$@"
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
# Explorer A (the first character) carries the Botica's consumables; explorer B the materials a
# PvP death can cost (80 eligible units: 8 go into escrow).
sql <<'SQL'
CREATE TEMP TABLE me AS
SELECT min(character_id) AS a, max(character_id) AS b FROM tbg_origins.characters WHERE world_id = 1;
INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
SELECT 1, me.a, s.slot, s.item, s.quantity FROM me,
    (VALUES (10, 'healing_herb', 3), (11, 'stamina_tonic', 2), (12, 'mount_healing_balm', 2),
            (13, 'mount_restorative_tonic', 1)) AS s(slot, item, quantity);
INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
SELECT 1, me.b, s.slot, s.item, s.quantity FROM me,
    (VALUES (10, 'wood', 40), (11, 'plant_fiber', 30), (12, 'capybara_pelt', 10)) AS s(slot, item, quantity);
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
place min outer-forest 1200 -2400
place max outer-forest 700 -2400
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
    read -r who region x z <"$stage/next"
    rm -f "$stage/next"
    place "$who" "$region" "$x" "$z"
done
"$server" economy all >"$stage/economy.json" 2>"$stage/economy.log" || true
sql >"$stage/life.txt" <<'SQL'
SELECT * FROM tbg_origins.character_life ORDER BY character_id;
SELECT * FROM tbg_origins.mount_health ORDER BY mount_instance_id;
SELECT * FROM tbg_origins.criminal_records ORDER BY character_id;
SELECT * FROM tbg_origins.life_receipts ORDER BY character_id, revision;
SELECT l.*, g.item_id, g.quantity FROM tbg_origins.death_loot l
LEFT JOIN tbg_origins.death_loot_goods g USING (loot_id) ORDER BY loot_id;
SQL
rm -f "$stage/migrator"
