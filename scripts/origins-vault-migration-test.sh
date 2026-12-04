#!/usr/bin/env bash
# Run the migration twice against a full personal store, then assert capacity as the runtime role.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ ${1:-} != --fixture ]]; then
    exec scripts/origins-db-fixture.sh scripts/origins-vault-migration-test.sh --fixture
fi
: "${TBG_ORIGINS_TEST_POSTGRES_CONTAINER:?run through the disposable fixture}"
admin() { docker exec -i "$TBG_ORIGINS_TEST_POSTGRES_CONTAINER" sh -c 'PGPASSWORD="$TBG_ORIGINS_PG_MIGRATOR_PASSWORD" psql -h 127.0.0.1 -U tbg_origins_migrator -d "$TBG_ORIGINS_DB_NAME" -Xq -v ON_ERROR_STOP=1'; }
runtime() { docker exec -i "$TBG_ORIGINS_TEST_POSTGRES_CONTAINER" sh -c 'PGPASSWORD="$TBG_ORIGINS_PG_RUNTIME_PASSWORD" psql -h 127.0.0.1 -U tbg_origins_runtime -d "$TBG_ORIGINS_DB_NAME" -Xq -v ON_ERROR_STOP=1'; }
for f in migrations/000[1-9]*.sql migrations/backend/1004*.sql; do admin < "$f"; done
admin <<'SQL'
INSERT INTO tbg_origins.worlds VALUES(1,decode(repeat('00',32),'hex'));
INSERT INTO tbg_origins.regions VALUES(1,1,'capital');
INSERT INTO tbg_origins.characters(world_id,mount_content_id) VALUES(1,'starter-mount');
INSERT INTO tbg_origins.character_locations(world_id,character_id,region_id,x_cm,z_cm,character_revision) VALUES(1,1,1,0,0,1);
INSERT INTO tbg_origins.item_definitions(item_id,category,stackable,max_stack,catalog_revision) VALUES('test_weapon','Weapon',false,1,1),('fiber','Resource',true,100,1);
INSERT INTO tbg_origins.character_progression(world_id,character_id,active_mount_id,respawn_region_content_id,storage_capacity) VALUES(1,1,'starter-mount','capital',120);
INSERT INTO tbg_origins.storage_slots(world_id,character_id,slot_index,item_id,quantity) SELECT 1,1,i,'fiber',20 FROM generate_series(0,119) i;
INSERT INTO tbg_origins.outpost_weapon_ordinals VALUES('test_weapon',5);
INSERT INTO tbg_origins.item_instances(instance_id,world_id,item_id,owner_character_id,location_kind,location_ref,durability,max_durability,upgrade_level,bound) VALUES('d9d18ffa-d72c-4146-bab5-673e6594031b',1,'test_weapon',1,'Inventory','1',40,100,4,true);
INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity,instance_id) VALUES(1,1,2,'test_weapon',1,'d9d18ffa-d72c-4146-bab5-673e6594031b');
SQL
admin < crates/tbg-world-server/src/persistence/vault/legacy.sql
admin < crates/tbg-world-server/src/persistence/vault/legacy.sql
runtime <<'SQL'
DO $check$
DECLARE rec record;
BEGIN
    SELECT i.location_kind,i.location_ref,i.durability,i.upgrade_level,i.bound,s.slot_index INTO STRICT rec
    FROM tbg_origins.outpost_vault_overflow s JOIN tbg_origins.item_instances i USING(instance_id);
    IF (rec.location_kind,rec.location_ref,rec.durability,rec.upgrade_level,rec.bound,rec.slot_index) IS DISTINCT FROM ('Storage'::text,'char:1:slot:122'::text,40,4::smallint,true,122::smallint) THEN RAISE EXCEPTION 'migration lost identity or quality'; END IF;
    BEGIN
      INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity) VALUES(1,1,1,'test_weapon',1);
      RAISE EXCEPTION 'third weapon was admitted';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
    INSERT INTO tbg_origins.outpost_vaults(world_id,character_id,carried) VALUES(1,1,1) ON CONFLICT(world_id,character_id) DO UPDATE SET carried=1;
    INSERT INTO tbg_origins.inventory_slots(world_id,character_id,slot_index,item_id,quantity) VALUES(1,1,1,'test_weapon',1);
    IF (SELECT physical FROM tbg_origins.outpost_vaults WHERE character_id=1) <> 32 THEN RAISE EXCEPTION 'woodland weapon absent'; END IF;
    DELETE FROM tbg_origins.inventory_slots WHERE character_id=1 AND slot_index=1;
    IF (SELECT physical_count FROM tbg_origins.outpost_vaults WHERE character_id=1) <> 0 THEN RAISE EXCEPTION 'weapon removal not tracked'; END IF;
END
$check$;
SELECT 'vault legacy migration, replay, instance, full-storage overflow and 2-weapon guard passed';
SQL
