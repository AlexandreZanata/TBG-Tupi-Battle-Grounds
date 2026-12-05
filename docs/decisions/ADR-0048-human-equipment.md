# ADR-0048: Living Identity stage 2 — human equipment, armour and visual progression

- **Status:** Proposed. Requested by the owner on 2026-12-04 ("TBG Origins — Living Identity, Etapa 2/2").
  Nothing is deployed.
- **Date:** 2026-12-05
- **Extends:** ADR-0047 (parametric human), ADR-0036 (Tupi Coins), ADR-0038 (crafting core),
  ADR-0039 (individual weapons), ADR-0040 (mount gear), ADR-0041 (independent life), ART-008
  (modular equipment). Wire 1.20 → 1.21, backend migration 1013, content catalog revision 18.
- **Guides:** [`HUMAN-EQUIPMENT.md`](../economy/HUMAN-EQUIPMENT.md),
  [ART-017](../assets/contracts/ART-017-human-wear.md).

## Context

Weapons (ECO04) and mount gear (ECO05) are individual `item_instances` with durability, upgrades,
repairs, a maker and one location, crafted through one atomic workshop transaction that charges Tupi
Coins. The explorer has none of that. `frontier_armor`, `hunter_cloak` and `bone_amulet` exist in
the catalog, and players already loot `frontier_armor` in the field. None of these can be worn. The
explorer's defense is zero on foot, and every human wears the clothes painted onto its body mesh.

The owner asked for:

- 14 human slots and seven complete sets, plus accessories;
- modular skinned clothing that fits every stage 1 body;
- light, medium and heavy armour;
- strict separation from mount life;
- authoritative durability, repair and upgrades;
- a crafting chain on the existing ledger;
- an equipment screen and dyes;
- replication outside movement snapshots.

## Decision

1. **One more location, not a second inventory.**
   - A worn piece is an `item_instances` row with `location_kind = 'Equipment'` and
     `location_ref = 'char:<id>:wear:<slot>'`.
   - It has one row in the new `explorer_outfit` table, keyed by character and slot.
   - Wearing a piece removes its bag slot. Removing a piece needs a free bag slot.
   - Trade reservation (`reserved_qty`) blocks wearing.
   - Bank, trade and market escrow keep their current meaning. A worn piece is never in two places.
2. **Fourteen slots.**
   - The slots are head, chest, shoulders, arms, hands, legs, feet, waist, back, backpack, amulet,
     left ring, right ring and utility (`WearSlot`, ordinals 0–13).
   - An item names one slot kind. `ring` fits either ring slot.
   - An item may also list `covers`: extra slots it occupies, such as a long robe on chest and legs.
     Wearing it removes every piece whose slots overlap.
   - Weapon slots (the two-weapon belt) are unchanged.
3. **Attributes start small and real.** Pieces give:
   - human **defense**, through the existing mitigation `damage × 100 / (100 + defense)`;
   - extra **maximum life**;
   - **mobility**, in basis points on the explorer's walking step;
   - **backpack storage** (`bag`), as extra bag slots.

   Wear resistance is the piece's maximum durability. Every item has a weight class: light, medium
   or heavy. Light pieces cost no mobility; heavy pieces cost the most and protect the most.
   - **Totals are clamped:** defense 0–60, maximum life +0–60, mobility −1 500…+500 bps.
   - **Upgrades:** each level adds +10 % to every positive bonus, rounded up, as for weapons and gear.
   - **Inactive:** a broken piece gives nothing, and neither does `attack_bonus` on worn items.
   - **Not shown:** utility items tied to systems that do not exist yet (lanterns, canteens, quivers,
     spyglasses, gathering tools) carry no attribute. The interface shows none.
4. **Explorer and mount stay separate.**
   - **On foot.** Human gear sets the explorer's defense, maximum life and walking step.
   - **Mounted.** Every blow still lands on the dinosaur (ECO06), whose defense comes only from
     its genes and mount gear. Human gear changes nothing while mounted, and no modifier applies twice.
   - **Life changes.** Wearing or removing a life piece changes the maximum, never the current life.
     Removing one only clamps the current life to the new maximum.
   - **Login.** Gear is installed before life, so stored health above 120 survives.
5. **Durability.** It extends ECO04/ECO05 and never destroys a piece.
   - **Hits.** Every hit that costs the explorer health on foot wears each worn piece by 1 point.
   - **Defeat.** It costs each worn piece 5 % (wild) or 10 % (another explorer) of its maximum
     durability, the weapon rule.
   - **Broken.** A broken piece stays worn and visible but gives no bonus.
   - **Repair and upgrade.** Done at the workshop, with the repair generation (`maintenance`)
     guarding live wear writes. Removing and wearing a piece again never restores durability.
6. **One atomic workshop.**
   - Two new counters stand on free plots of the capital: the **Ateliê do Explorador**
     (`explorer_outfitter`, station `capital_outfitter`: cloth, leather, packs and trinkets) and
     the **Armaria Ancestral** (`ancestral_armory`, station `capital_ancestral_armory`: ceremonial,
     bone, osteoderm and metal). Each offers craft, upgrade and repair through the ECO03
     transaction, plus a read-only fitting tab:
     - progression lock;
     - wear flush;
     - revision;
     - savepoint;
     - inputs, mint, Tupi Coins fee, receipt and outbox.
   - Recipes are declarative. Their categories are the specializations: tailoring, tannery,
     armoury, accessories and packs.
   - Pieces that need metal (the War set, bronze details) are `awaiting_source` until mining
     exists. The interface never offers a recipe that cannot be completed.
7. **Modular skinned clothing on the parametric body.** Each visual is an ART-017 wear module:
   - It is skinned to `humanoid_v2` by joint name, built on the canonical `identity_human`, and
     published with LOD 0 and LOD 1.
   - Its anchors go in the identity sidecar, so it follows every body and face slider through the
     stage 1 module bake.
   - Cloth follows the body vertex by vertex.
   - A rigid plate shares one anchor and one bone, so it moves with the body without stretching.
   - Each module declares the body regions it hides and whether it hides hair. The client drops the
     covered body triangles once per look and coverage. This removes intersections and saves
     triangles.
   - An explorer who wears anything visible renders on the parametric body: their recipe, or the
     preset of their legacy look. Nobody gets a model per set.
8. **Cosmetics are a separate layer.**
   - Every worn piece stores a dye (0 = natural) from the shared dye table in the appearance
     catalog.
   - A module has one primitive. Its dye mask is the `metallicRoughness` texture's R channel
     (ART-017): masked texels take the dye over their painted detail, the rest keeps its texture.
   - A new piece worn in a slot keeps the dye that slot showed when the piece takes dyes.
   - Dyes are free, change nothing in play, and go with the piece's slot.
   - A pattern byte is reserved on the wire for later.
9. **Replication outside snapshots (wire 1.21).**
   - `IntentKind::Outfit` (0x12) inspects, wears, removes and dyes.
   - `ServerMsg::Outfit` (0x94) is the owner's private view: every worn and wearable card, totals,
     the result and the revision.
   - `ServerMsg::Attire` (0x95) is the public notice. It carries the entity, the generation, the
     attire revision, and up to 14 `(slot, visual, dye, pattern)` entries.
   - Attire notices use the Appearance notice rules: once per view entry and revision, at most 8
     per tick, forgotten at every RegionBegin, coalesced by the client inbox.
   - Inventory, receipts and values never leave the owner.
   - **Limits (1.21).** A server frame may carry 32 KiB (`MAX_SERVER_FRAME`, was 20 KiB): a station
     lists up to 32 recipes (`MAX_WORKSHOP_RECIPES`) and the outfitter quotes up to 20 wearables
     (`MAX_WEAR_OFFERS`, worn first). The bag holds at most 72 slots on the wire and in storage
     (`MAX_BAG_SLOTS`, 60 base plus the 12 worn pieces may add); a wear that would pass it is
     refused as incompatible.
   - **Workshop.** Wear recipes are category 7 and carry the piece's bonuses as made
     (`CraftRecipe::wear`). The outfitter view lists the worn and bagged wearables with their
     upgrade and repair quotes (`CraftView::wear_services`); a receipt carries the serviced or made
     piece (`CraftReceipt::wear`). Services find their recipe by the piece's family.
   - **Identity.** The outfit revision is both the operation identity of a wear, removal or dye
     (one immutable receipt each; a retry of the same change replays it, other terms conflict)
     and the public attire revision. Revision 0 (nothing ever worn) sends no notice.
10. **Where and when.**
    - Wearing, removing and dyeing need the explorer alive, on foot, not climbing and not flagged
      for combat. No counter is needed.
    - Crafting, repair and upgrade need the counter that services the piece's family.

## Consequences

- **Crowd cost:** each visible piece is one more skinned draw.
  - Small accessories (rings) have no mesh.
  - Pieces switch to LOD 1 with the body; amulets and utility pieces are not drawn on a far
    body.
  - Covered body triangles are not drawn.
- **Legacy looks:** an explorer who has never customized looks like their legacy preset as soon
  as they wear a visible piece.
- **Fit:** clothing fits the factory's extreme bodies within the tolerance recorded in ART-017.
  Combined extremes inherit ART-016-I02.
- **Placeholders:** `frontier_armor`, `hunter_cloak` and `bone_amulet` become wearable with stats on
  the new scale (Proposed). Their old placeholder numbers never affected the world.
- **Backpacks:** a backpack raises `inventory_capacity` while worn. It can be removed only while the
  extra slots are empty. A broken backpack keeps its slots: durability never moves items.
- **Mobility granularity:** the walking step is an integer number of centimetres per tick,
  `round(base × (10 000 + bps) / 10 000)`, clamped to 2–100. At the explorer's 11 cm a light or
  medium outfit (up to −454 bps) keeps 11; a full heavy set reaches 10 and the clamp 9. The owner's
  view shows the step the authority uses, never a percentage it does not apply.
- **Asset registry size (Proposed):** about fifty wear modules outgrow the 256 KiB registry. The
  limit rises to 384 KiB in the factory (`registry_bytes`), the client (`MAX_REGISTRY_BYTES`) and
  ART-011; the 1,024-asset limit is unchanged.

## Rejected

- **A full character model per set:** it multiplies GLBs, breaks every body slider and cannot mix
  pieces.
- **A shader discard for covered skin:** the depth prepass and shadows would still draw the body, so
  a poking belly would cut a hole through the cloth. Dropping triangles on the CPU is exact.
- **Equipment inside movement snapshots:** rows are fixed at 64 bytes, and equipment changes rarely.
- **A percentage attribute system before combat is validated:** it is too early, so the attribute
  set stays at defense, life, mobility and storage.
