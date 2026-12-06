# ADR-0040: Mount gear, the Mount Artisan and Casa da Montaria's equipment

- **Status:** Proposed. Requested by the owner on 2026-12-03 (ECO05). Targeted PostgreSQL, core, protocol and client checks have run; nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** ADR-0035 (genetic core and mount identity), ADR-0036 (Tupi Coins), ADR-0038 (Universal Crafting Core), ADR-0039 (individual weapons). Wire 1.17 → 1.18, backend migration 1011, content manifest revision 9.
- **Guide:** [`docs/economy/EQUIPMENT.md`](../economy/EQUIPMENT.md#mount-gear-eco05)

## Context

A saddle was a right on the animal (`mount_instances.saddle_item_id`) that changed no stat. The armory of ECO04 made weapons individual goods with provenance, wear and services. The owner asked for saddles and armor to become the same kind of goods, fitted to one owned dinosaur, crafted and serviced by the Mount Artisan, installed at Casa da Montaria, visible to other players, and composed with the genetic stats without touching genes, seed, rarity, experience, identity or species.

## Decision

1. **One source of ownership.** A saddle or armor piece is an `item_instances` row with exactly one location: an unreserved bag slot, or `Equipment` on one dinosaur (`mount_equipment`, one piece per slot). The virtual saddles convert once into installed, bound instances, idempotently by state (a converted dinosaur keeps no `saddle_item_id`). Onboarding installs exactly one starter saddle instance; there is no free fallback saddle.
2. **Slots and anatomy.** Five slots: saddle, head, body, legs, accessory. An item declares its slot, the rigs it fits and a public visual variant. Fit comes from the content map `mount_gear/rigs.json` (coat → rig), never from asset names. The client draws a piece only where the asset registry fits it to the mount's rig. Pieces without a fitted model stay disabled.
3. **Stats once.** Species, genes, level and Evolution give the natural stats; installed, unbroken pieces add their (upgraded) modifiers once; the hard limits apply last, and gear moves speed at most −30 %…+15 %. One core function (`with_gear`) serves the simulation, the owner's views and the client's comparison. The mitigation formula is unchanged. Speed flows into movement, prediction (the stable ledger's step) and animation.
4. **No free heal.** A gear change refreshes stats keeping current HP; an explorer entering the world keeps its share of HP.
5. **Casa da Montaria installs; the artisan crafts and serves.**
   - Equip and unequip are one transaction under the character lock, at a per-character gear revision with one immutable receipt (replay returns `Applied`, other terms `Conflict`), within a savepoint.
   - They require reach of the stable's counter while it offers saddles or armor, a living explorer, no climb on or off, and no combat tag.
   - The ridden dinosaur's gear changes only on foot (`Riding`), so removing its saddle needs a dismount.
   - A replaced piece returns to the bag slot the new one left; `BindOnEquip` pieces bind when installed.
   - The Mount Artisan (`capital_saddlery`, service `mount_artisan`) crafts one piece per operation into a free bag slot, and upgrades (+10 % of each positive bonus per level, up to +3) and repairs pieces in the bag or installed, on the ECO03/ECO04 core: inputs, monetary-core fees, receipts and outbox events.
6. **Wear without per-hit SQL.** Each landed hit on a mounted dinosaur wears every ridden piece by one point on the live actor. Wear is written with the weapons' batched, generation-guarded writes, before any bank, workshop or stable operation, and before retirement, transfer, drain or cutover. A broken piece stays installed and visible but gives no bonus; a broken saddle stays structural.
7. **Public visuals only.** Row flags carry the ridden or parked dinosaur's saddle variant (bits 2–4) and body armor variant (bits 5–7) beside the PvP bits. Nothing else about another player's gear is public.
8. **Wire 1.18.** Changes:
   - `MountGear` intent (0x10) with `Inspect`, `Equip` and `Unequip`;
   - the private `Gear` view (0x90): every dinosaur's natural stats and pieces, and up to 16 bag pieces with their fit;
   - saddle and armor recipes (categories 4, 5) with their piece and the coats they fit;
   - gear offers at the artisan (never on a history page, so every view fits one 20 KiB frame; 32 KiB since wire 1.21, ADR-0056);
   - gear receipts and the row flags' visual bits.

## Consequences

**Benefits**

- Saddles and armor are goods with identity, provenance, upkeep and a marketplace-ready location model.
- Gear progression is real (crafted, upgraded, worn, repaired) and never rewrites the animal's genetics.
- The bank, the player market and more slots reuse the same instances, receipts and fit map.

**Costs and risks**

- **Fitted models.** Only the raptor bone barding and the existing saddles have models; head, leg and accessory pieces stay disabled. Skinned armor is not claimed.
- **Bank.** Gear lives in the bag or on a dinosaur; the bank stores weapons only (the artisan never sends gear to the vault).
- **List bounds.** The stable lists 16 bag pieces and the artisan quotes 8 pieces per view.
- **Wear after a crash.** As for weapons, up to five points or ten seconds of wear can be lost after a crash, in the player's favour.
- **Saddle visuals.** The structural saddle model is drawn on every ridden dinosaur (seating and leg IK need it); the variant bits are carried for future variant models.
- **Conversion.** It must run once per world with the migrator. It has not run on any shared database.

## Reopen when

- Mining unlocks the ankylosaurus saddle, or head, leg or accessory models are fitted.
- The bank, player market or mount trade carry gear.
- Gear needs random properties, set bonuses or skinned armor.
