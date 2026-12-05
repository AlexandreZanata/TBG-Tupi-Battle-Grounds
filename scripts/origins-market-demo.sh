#!/usr/bin/env bash
# Stage a city-counter demo on a disposable loopback world: two explorers at the Resource
# Market (ECO02, default), the Frontier Forge (ECO03) or an ECO07 establishment (tannery,
# sawmill, quarry, mine) or the Grand Frontier Ranch promenade (ADR-0051), the first carrying
# what a hunt or an order needs, and a dev authority.
# Usage: scripts/origins-market-demo.sh SERVER CONTENT STAGE_DIR [market|forge|tannery|sawmill|quarry|mine|ranch]
# STAGE_DIR receives a.key, b.key, endpoint and ready; touch STAGE_DIR/stop to end the world.
set -euo pipefail
umask 077
script_dir=$(cd "$(dirname "$0")" && pwd)
if [[ ${TBG_MARKET_IN_FIXTURE:-} != yes ]]; then
    exec "$script_dir/origins-db-fixture.sh" env TBG_MARKET_IN_FIXTURE=yes "$0" "$@"
fi
server=$(realpath "$1")
content=$(realpath "$2")
mkdir -p "$3"
stage=$(realpath "$3")
scene=${4:-market}
region=capital
case $scene in
    # Slots from 10: since ECO04 a development explorer carries two weapon instances in 0 and 1.
    market) at_x=-3445 at_z=-300 bag="(10, 'wood', 12), (11, 'capybara_pelt', 3), (12, 'megatherium_hide', 4)" ;;
    forge) at_x=-650 at_z=-3765 bag="(10, 'animal_bone', 22), (11, 'plant_fiber', 9), (12, 'capybara_pelt', 6), (13, 'toxodon_hide', 4)" ;;
    tannery) at_x=-3550 at_z=-3765 bag="(10, 'limestone', 18), (11, 'basalt_block', 8), (12, 'plant_resin', 8), (13, 'capybara_pelt', 6)" ;;
    sawmill) region=outer-forest at_x=-3400 at_z=1700 bag="(10, 'metal_fittings', 4), (11, 'cut_stone', 12), (12, 'capybara_pelt', 4)" ;;
    quarry) region=river-basin at_x=-2250 at_z=200 bag="(10, 'wood', 12), (11, 'fiber_rope', 4), (12, 'charcoal', 8)" ;;
    mine) region=ancient-highlands at_x=-3150 at_z=1900 bag="(10, 'treated_wood', 8), (11, 'plant_resin', 6), (12, 'fiber_rope', 4), (13, 'dinosaur_hide', 2)" ;;
    # Between the raptor and ankylosaurus pens, facing the counter down the promenade.
    ranch) at_x=0 at_z=-6300 bag="(10, 'wood', 100), (11, 'wood', 60), (12, 'capybara_pelt', 50), (13, 'capybara_pelt', 50), (14, 'animal_bone', 100)" ;;
    *) echo "unknown scene $scene" >&2; exit 2 ;;
esac
# TBG_DEMO_AT="X Z" moves both explorers elsewhere in the scene's region (capture viewpoints).
if [[ -n ${TBG_DEMO_AT:-} ]]; then
    read -r at_x at_z <<<"$TBG_DEMO_AT"
    [[ $at_x =~ ^-?[0-9]+$ && $at_z =~ ^-?[0-9]+$ ]] || { echo "bad TBG_DEMO_AT" >&2; exit 2; }
fi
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
# The first explorer stands at the counter with what a hunt left in the bag; the second waits
# beside it. Positions are the authored counter marker of `resource_market`.
# The host may lack a PostgreSQL client: use the fixture container's own, found by its port.
read -r db_user db_pass db_port db_name < <(python3 - "$TBG_ORIGINS_MIGRATOR_URL" <<'PY'
import sys, urllib.parse
u = urllib.parse.urlparse(sys.argv[1])
print(urllib.parse.unquote(u.username), urllib.parse.unquote(u.password), u.port, u.path.lstrip("/"))
PY
)
container=$(docker ps --filter "publish=$db_port" --format '{{.Names}}' | grep '^tbg-origins-fixture-' | head -n1)
[[ -n $container ]] || { echo "fixture container not found" >&2; exit 1; }
docker exec -i -e PGPASSWORD="$db_pass" "$container" \
    psql -h 127.0.0.1 -U "$db_user" -d "$db_name" -v ON_ERROR_STOP=1 -q <<SQL
WITH explorers AS (
    SELECT character_id, row_number() OVER (ORDER BY character_id) AS n
    FROM tbg_origins.characters WHERE world_id = 1)
UPDATE tbg_origins.character_locations l
SET region_id = (SELECT region_id FROM tbg_origins.regions
                 WHERE world_id = 1 AND region_content_id = '$region'),
    x_cm = $at_x,
    z_cm = CASE WHEN e.n = 1 THEN $at_z ELSE $at_z + 180 END
FROM explorers e WHERE l.world_id = 1 AND l.character_id = e.character_id;
INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index, item_id, quantity)
SELECT 1, c.character_id, s.slot, s.item, s.quantity
FROM (SELECT min(character_id) AS character_id FROM tbg_origins.characters WHERE world_id = 1) c,
     (VALUES $bag) AS s(slot, item, quantity);
SQL
"$server" serve --dev >"$stage/server.log" 2>&1 &
authority=$!
trap 'kill "$authority" 2>/dev/null || true; wait "$authority" 2>/dev/null || true' EXIT
for _ in {1..100}; do
    curl -fsS "http://127.0.0.1:$ops/health" >/dev/null 2>&1 && break
    sleep 0.12
done
echo "ws://127.0.0.1:$game/ws" >"$stage/endpoint"
echo "$TBG_ORIGINS_MIGRATOR_URL" >"$stage/migrator"
touch "$stage/ready"
for _ in {1..5400}; do
    [[ -f $stage/stop ]] && break
    sleep 1
done
"$server" merchants all >"$stage/merchants.json" 2>"$stage/merchants.log" || true
"$server" economy all >"$stage/economy.json" 2>"$stage/economy.log" || true
rm -f "$stage/migrator"
