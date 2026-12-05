-- ECO04: turn historical weapon entitlements into individual, bound instances. Run by the
-- migrator after the catalog and the weapon ordinals are seeded. Idempotent by state: a vault
-- row is converted once and then holds no masks, so a rerun (or a row an older binary wrote
-- later) converts only what still carries a mask. Nothing is duplicated: a model the
-- character already owns as an instance, wherever it lies, is left as it is.
CREATE OR REPLACE FUNCTION tbg_origins.convert_weapon_entitlements(p_world bigint, p_character bigint)
RETURNS integer LANGUAGE plpgsql AS $armory$
DECLARE
    v record;
    w record;
    held integer;
    slot smallint;
    made uuid;
    place text;
    made_count integer := 0;
BEGIN
    SELECT ov.world_id, ov.character_id, ov.carried, ov.entitled, b.starter_weapon,
           COALESCE(p.inventory_capacity, 30) AS bag, COALESCE(p.storage_capacity, 60) AS vault
    INTO v
    FROM tbg_origins.outpost_vaults ov
    LEFT JOIN tbg_origins.character_progression p USING (world_id, character_id)
    LEFT JOIN tbg_origins.character_onboarding b USING (world_id, character_id)
    WHERE ov.world_id = p_world AND ov.character_id = p_character
      AND (ov.carried <> 0 OR ov.entitled <> 0)
    FOR UPDATE OF ov;
    IF NOT FOUND THEN RETURN 0; END IF;
    -- Masks first, so the two-weapon bag guard counts only instances from here on.
    UPDATE tbg_origins.outpost_vaults SET carried = 0, entitled = 0, revision = revision + 1
    WHERE (world_id, character_id) = (v.world_id, v.character_id);
    FOR w IN
        SELECT o.item_id, d.max_durability, (v.carried & (1 << o.ordinal)) <> 0 AS carried
        FROM tbg_origins.outpost_weapon_ordinals o
        JOIN tbg_origins.item_definitions d USING (item_id)
        -- Historical masks only ever meant the seven ECO04 weapons (ordinals 0-6; the old
        -- default 65535 sets every bit): later models such as the ADR-0049 apprentice weapons
        -- are never a legacy entitlement.
        WHERE (v.entitled & 127 & (1 << o.ordinal)) <> 0
        ORDER BY 3 DESC, o.ordinal
    LOOP
        CONTINUE WHEN EXISTS (
            SELECT 1 FROM tbg_origins.item_instances i
            WHERE i.world_id = v.world_id AND i.owner_character_id = v.character_id
              AND i.item_id = w.item_id AND i.location_kind <> 'Destroyed');
        made := gen_random_uuid();
        slot := NULL;
        IF w.carried THEN
            SELECT count(*) INTO held FROM tbg_origins.inventory_slots s
            JOIN tbg_origins.item_definitions d USING (item_id)
            WHERE (s.world_id, s.character_id) = (v.world_id, v.character_id)
              AND d.category = 'Weapon';
            IF held < 2 THEN
                SELECT min(n)::smallint INTO slot FROM generate_series(0, v.bag - 1) n
                WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.inventory_slots s
                    WHERE (s.world_id, s.character_id, s.slot_index)
                        = (v.world_id, v.character_id, n));
            END IF;
        END IF;
        place := 'bag';
        IF slot IS NULL THEN
            place := 'storage';
            SELECT min(n)::smallint INTO slot FROM generate_series(0, v.vault - 1) n
            WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.storage_slots s
                WHERE (s.world_id, s.character_id, s.slot_index)
                    = (v.world_id, v.character_id, n));
        END IF;
        IF slot IS NULL THEN
            place := 'overflow';
            SELECT min(n)::smallint INTO slot FROM generate_series(120, 179) n
            WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.outpost_vault_overflow s
                WHERE (s.world_id, s.character_id, s.slot_index)
                    = (v.world_id, v.character_id, n));
        END IF;
        CONTINUE WHEN slot IS NULL;
        made_count := made_count + 1;
        INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id,
            owner_character_id, location_kind, location_ref, durability, max_durability,
            bound, origin)
        VALUES (made, v.world_id, w.item_id, v.character_id,
            CASE place WHEN 'bag' THEN 'Inventory' ELSE 'Storage' END,
            'char:' || v.character_id || ':slot:' || slot, w.max_durability,
            w.max_durability, true,
            CASE WHEN replace(v.starter_weapon, '-', '_') = w.item_id
                 THEN 'starter' ELSE 'legacy' END);
        IF place = 'bag' THEN
            INSERT INTO tbg_origins.inventory_slots (world_id, character_id, slot_index,
                item_id, quantity, instance_id)
            VALUES (v.world_id, v.character_id, slot, w.item_id, 1, made);
        ELSIF place = 'storage' THEN
            INSERT INTO tbg_origins.storage_slots (world_id, character_id, slot_index,
                item_id, quantity, instance_id)
            VALUES (v.world_id, v.character_id, slot, w.item_id, 1, made);
        ELSE
            INSERT INTO tbg_origins.outpost_vault_overflow (world_id, character_id,
                slot_index, item_id, quantity, instance_id)
            VALUES (v.world_id, v.character_id, slot, w.item_id, 1, made);
        END IF;
    END LOOP;
    RETURN made_count;
END
$armory$;

DO $convert$
BEGIN
    LOCK TABLE tbg_origins.inventory_slots, tbg_origins.storage_slots,
        tbg_origins.outpost_vault_overflow IN SHARE ROW EXCLUSIVE MODE;
    -- A character without a vault row was served the identity default: the first two catalog
    -- weapons carried and every weapon owned. One that never finished onboarding owns none.
    INSERT INTO tbg_origins.outpost_vaults (world_id, character_id, carried, entitled)
    SELECT c.world_id, c.character_id, 3, 65535 FROM tbg_origins.characters c
    WHERE NOT EXISTS (SELECT 1 FROM tbg_origins.outpost_vaults v
                      WHERE (v.world_id, v.character_id) = (c.world_id, c.character_id))
      AND NOT EXISTS (SELECT 1 FROM tbg_origins.character_onboarding b
                      WHERE (b.world_id, b.character_id) = (c.world_id, c.character_id));
    PERFORM tbg_origins.convert_weapon_entitlements(world_id, character_id)
    FROM tbg_origins.outpost_vaults
    WHERE carried <> 0 OR entitled <> 0
    ORDER BY world_id, character_id;
END
$convert$;
