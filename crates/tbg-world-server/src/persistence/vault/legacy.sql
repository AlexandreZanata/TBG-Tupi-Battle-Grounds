-- Called once by the migrator after the economy catalog has been seeded.
DO $migration$
DECLARE
    item record;
    destination smallint;
BEGIN
    IF EXISTS (SELECT 1 FROM tbg_origins.outpost_vault_import WHERE singleton) THEN RETURN; END IF;
    -- Freeze slot writes while reallocating existing instances and enabling the guard.
    LOCK TABLE tbg_origins.inventory_slots, tbg_origins.storage_slots IN SHARE ROW EXCLUSIVE MODE;
    FOR item IN
        SELECT s.*, COALESCE(p.storage_capacity,60) AS capacity
        FROM tbg_origins.inventory_slots s
        JOIN tbg_origins.item_definitions d USING(item_id)
        LEFT JOIN tbg_origins.character_progression p USING(world_id,character_id)
        WHERE d.category = 'Weapon' AND s.reserved_qty=0
        ORDER BY s.world_id,s.character_id,s.slot_index
    LOOP
        SELECT min(n)::smallint INTO destination FROM generate_series(0,item.capacity-1) n
        WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.storage_slots s
            WHERE (s.world_id,s.character_id,s.slot_index)=(item.world_id,item.character_id,n));
        DELETE FROM tbg_origins.inventory_slots WHERE (world_id,character_id,slot_index)=(item.world_id,item.character_id,item.slot_index);
        IF destination IS NULL THEN
            INSERT INTO tbg_origins.outpost_vault_overflow VALUES(item.world_id,item.character_id,(120+item.slot_index)::smallint,item.item_id,item.quantity,item.instance_id);
        ELSE
            INSERT INTO tbg_origins.storage_slots(world_id,character_id,slot_index,item_id,quantity,instance_id)
            VALUES(item.world_id,item.character_id,destination,item.item_id,item.quantity,item.instance_id);
        END IF;
        UPDATE tbg_origins.item_instances SET location_kind='Storage',
            location_ref='char:'||item.character_id||':slot:'||COALESCE(destination,120+item.slot_index),
            updated_at=clock_timestamp() WHERE instance_id=item.instance_id;
    END LOOP;
    INSERT INTO tbg_origins.outpost_vault_import VALUES(true);
END
$migration$;

CREATE OR REPLACE FUNCTION tbg_origins.sync_carried_weapon_count()
RETURNS trigger LANGUAGE plpgsql AS $guard$
DECLARE
    who bigint;
    world bigint;
    id text;
    physical_mask integer;
    occupied integer;
BEGIN
    IF TG_OP = 'DELETE' THEN who:=OLD.character_id; world:=OLD.world_id; id:=OLD.item_id;
    ELSE who:=NEW.character_id; world:=NEW.world_id; id:=NEW.item_id; END IF;
    IF TG_OP='UPDATE' AND (OLD.world_id,OLD.character_id)<>(NEW.world_id,NEW.character_id) THEN
        RAISE EXCEPTION 'use separate slot removals and insertions to change owner';
    END IF;
    IF NOT EXISTS(SELECT 1 FROM tbg_origins.item_definitions WHERE item_id=id AND category='Weapon')
       AND (TG_OP<>'UPDATE' OR NOT EXISTS(SELECT 1 FROM tbg_origins.item_definitions WHERE item_id=OLD.item_id AND category='Weapon'))
       THEN RETURN NULL; END IF;
    INSERT INTO tbg_origins.outpost_vaults(world_id,character_id) VALUES(world,who) ON CONFLICT DO NOTHING;
    PERFORM 1 FROM tbg_origins.outpost_vaults WHERE world_id=world AND character_id=who FOR UPDATE;
    SELECT COALESCE(bit_or(1::integer << o.ordinal),0), COALESCE(sum(s.quantity),0)
    INTO physical_mask,occupied
    FROM tbg_origins.inventory_slots s JOIN tbg_origins.item_definitions d USING(item_id)
    LEFT JOIN tbg_origins.outpost_weapon_ordinals o USING(item_id)
    WHERE s.world_id=world AND s.character_id=who AND d.category='Weapon' AND s.reserved_qty=0;
    UPDATE tbg_origins.outpost_vaults SET physical=physical_mask,physical_count=occupied,revision=revision+1
    WHERE world_id=world AND character_id=who;
    RETURN NULL;
END
$guard$;
CREATE OR REPLACE TRIGGER tbg_outpost_weapon_limit
AFTER INSERT OR UPDATE OR DELETE ON tbg_origins.inventory_slots
FOR EACH ROW EXECUTE FUNCTION tbg_origins.sync_carried_weapon_count();
