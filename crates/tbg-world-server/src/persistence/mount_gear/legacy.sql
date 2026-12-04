-- ECO05: install mount gear as individual instances, and convert the virtual saddles of
-- ADR-0035 (`mount_instances.saddle_item_id`) into installed, bound saddle instances. Run by
-- the migrator after the catalog is seeded. Idempotent by state: a converted mount holds no
-- `saddle_item_id`, so a rerun (or a row an older binary wrote) converts only what remains,
-- and a saddle is never both a right on the animal and an item.
CREATE OR REPLACE FUNCTION tbg_origins.install_mount_gear(
    p_world bigint, p_mount bigint, p_item text, p_slot text, p_origin text, p_bound boolean)
RETURNS uuid LANGUAGE plpgsql AS $gear$
DECLARE
    owner bigint;
    made uuid := gen_random_uuid();
    full_durability integer;
BEGIN
    SELECT owner_character_id INTO owner FROM tbg_origins.mount_instances
    WHERE world_id = p_world AND instance_id = p_mount FOR UPDATE;
    SELECT max_durability INTO full_durability FROM tbg_origins.item_definitions
    WHERE item_id = p_item AND category = 'MountGear';
    IF owner IS NULL OR full_durability IS NULL THEN
        RETURN NULL;
    END IF;
    IF EXISTS (SELECT 1 FROM tbg_origins.mount_equipment
               WHERE mount_instance_id = p_mount AND slot = p_slot) THEN
        RETURN NULL;
    END IF;
    INSERT INTO tbg_origins.item_instances (instance_id, world_id, item_id, owner_character_id,
        location_kind, location_ref, durability, max_durability, bound, origin)
    VALUES (made, p_world, p_item, owner, 'Equipment', 'mount:' || p_mount || ':' || p_slot,
        full_durability, full_durability, p_bound, p_origin);
    INSERT INTO tbg_origins.mount_equipment (world_id, mount_instance_id, slot, instance_id)
    VALUES (p_world, p_mount, p_slot, made);
    RETURN made;
END
$gear$;

DO $convert$
DECLARE
    m record;
BEGIN
    FOR m IN
        SELECT world_id, instance_id, saddle_item_id, origin FROM tbg_origins.mount_instances
        WHERE saddle_item_id IS NOT NULL AND owner_character_id IS NOT NULL
        ORDER BY instance_id
        FOR UPDATE
    LOOP
        -- A dinosaur that already wears a saddle instance keeps it; the right is dropped.
        PERFORM tbg_origins.install_mount_gear(m.world_id, m.instance_id, m.saddle_item_id,
            'saddle', CASE m.origin WHEN 'starter' THEN 'starter' ELSE 'legacy' END, true);
        UPDATE tbg_origins.mount_instances SET saddle_item_id = NULL
        WHERE instance_id = m.instance_id;
    END LOOP;
END
$convert$;
