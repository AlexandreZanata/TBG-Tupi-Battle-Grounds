-- ADR-0049: weapons last ten times longer. Every existing weapon instance keeps its wear
-- ratio: its durability and its ceiling both scale by ten, once. Repair receipts keep the
-- values they recorded; new instances take the catalog's new ceiling.

UPDATE tbg_origins.item_instances i
SET durability = i.durability * 10,
    max_durability = i.max_durability * 10
FROM tbg_origins.item_definitions d
WHERE d.item_id = i.item_id
  AND d.category = 'Weapon'
  AND i.max_durability > 0;
