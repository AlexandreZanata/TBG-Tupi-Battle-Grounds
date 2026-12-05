# Living Identity — Stage 2/2: Human equipment, armor and visual progression

**Status** — Queued by the owner on 2026-12-04. Start immediately after stage 1 (the Character
Creator and human customization, ADR-0047) is complete, without asking the owner again. English
translation of the owner's brief; the owner's wording governs where they differ.

**Role** — Senior MMORPG engineer: Rust, Bevy, Blender, equipment modeling, virtual economy,
inventory, crafting and multiplayer architecture. Continue from stage 1. First check the repository
state and confirm human customization works before implementing equipment.

## 1. Audit

Read:

- `docs/economy/EQUIPMENT.md`, `docs/gameplay/LIFE-AND-DEATH.md`, `docs/economy/CRAFTING.md` and
  `docs/economy/TUPI-COINS.md`.
- `content/backend/items/items.json` and the `item_instances` system.
- The systems for inventory, bank, individual weapons and mount equipment.
- The protocol, the Asset Factory and the stage 1 Character Creator.

The catalog already holds `frontier_armor`, `bone_amulet`, treated leather, reinforced leather,
bone plates and metal components. Reuse these foundations. Do not create a second inventory or an
independent economy.

## 2. Universal human equipment

**Slots** (configurable):

- Head, chest, shoulders, arms, hands, legs, feet.
- Waist, back, backpack.
- Amulet, left ring, right ring.
- Utilities.

Preserve the existing weapon slots. Items may occupy several slots when needed.

**Fields of every equipment instance:**

- Individual id and owner.
- Model, category and slot.
- Durability and max durability.
- Upgrade level, and rarity when applicable.
- Maker and provenance.
- Attributes and compatibility.
- Equipped state and economic value.

Use `item_instances`. Every object has exactly one valid location: inventory, bank, equipped, or
reserved for trade.

## 3. Starting sets

Each set is complete, original and visually distinct.

- **Explorer:** tunic, cloth trousers, leather boots, simple gloves, handmade belt, exploration
  backpack.
- **Hunter:** treated-leather chest piece, hood, reinforced trousers, hunting gloves, sturdy boots,
  utility pouch.
- **Ancestral Bone Armor:** bone helmet, chest piece, pauldrons, forearm guards, leg guards,
  reinforced boots.
- **Colossus Armor:** osteoderm plates, dinosaur leather, heavy helmet, reinforced chest piece,
  bracers, greaves.
- **War Armor:** metal helmet, iron chest piece, metal pauldrons, gauntlets, greaves, reinforced
  boots.
- **Herbalist Garb:** professional clothing, medicinal pouches, container belt, herb backpack,
  handmade accessories.
- **Ancestral Guardian Garb:** ceremonial clothing, bone adornments, bronze details, original
  cultural symbols.

War Armor and metal pieces must respect the real availability of mining and metallurgy. Never offer
recipes that cannot be completed.

## 4. Accessories and utility equipment

Build an extensible architecture covering:

- Backpacks, belts and quivers.
- Amulets, necklaces, rings and cloaks.
- Lanterns and canteens.
- Medicine pouches and gathering tools.
- Handmade binoculars and camping kits.

Integrate existing features where possible. Equipment tied to systems that do not exist yet
(thirst, hunger, ammunition) may stay a future definition or a cosmetic. Never show fictitious
benefits in the UI.

## 5. Modular clothing and armor modeling

**Tools and compatibility:** use Blender and the Asset Factory for original models. Everything must
fit the stage 1 custom bodies. Never build a full character model per armor set.

**Techniques:**

- Modular pieces and skinned meshes on the shared human skeleton.
- Weight transfer, and compatible morph targets where needed.
- Anatomical sockets and parametric fitting per body profile.
- Body masks, with selective hiding of covered body parts.
- Shared materials and LODs.

**Separate painted clothes:** clothes currently painted onto the body mesh are progressively
separated into real equippable pieces.

**Fit rules:**

- Keep basic safety clothing when no armor is worn.
- Rigid armor must not deform like cloth.
- No intersections between belly, chest, arms, legs, clothes and armor.

## 6. Animation compatibility

**Bodies:** validate on thin, fat, muscular, tall and short bodies, and on different body
structures.

**Motions:** test walk, run, rest, aim, shoot, reload, mount and dismount.

**Clearance:**

- Cloaks, backpacks, pauldrons and helmets must not pass through weapons, saddles or dinosaurs.
- Add economical secondary motion where needed.
- In first person, helmets, hair and pauldrons must not block the camera.

## 7. Equipment attributes

**Start simple and controllable:**

- Human defense.
- Extra max life where appropriate.
- Mobility penalty and wear resistance.
- Backpack storage.
- Specific utility capabilities.

**Prepare extensions:** climate resistance, gathering efficiency, transport, professions and
special resistances.

**Balance:**

- No over-complex attribute system before the existing combat is validated.
- Distinguish light, medium and heavy armor. Light favors mobility. Heavy favors protection with
  balanced trade-offs.
- No arbitrary percentages without analyzing current attributes and economy.

## 8. Explorer and mount separation

- Strictly preserve the current independent-life system.
- Human armor protects the explorer; mount armor protects the dinosaur.
- Human defense never applies to the dinosaur while mounted, and no modifier applies twice.
- If the current rule sends all damage taken while mounted to the dinosaur, preserve it. Human armor
  acts when the explorer actually takes damage.
- Equipping or unequipping max-life items must not change current life gratuitously.

## 9. Durability, upgrades and maintenance

**Integrate the current durability system:**

- Wear with use and wear from damage taken.
- Durability loss on defeat, under a balanced policy.
- Broken equipment, repair and upgrades.
- Provenance and maintenance history.

**Rules:**

- Broken armor loses its functional benefits.
- Never destroy equipment automatically without an explicit, approved rule.
- Unequip/re-equip never restores durability.
- Upgrades consume materials and Tupi Coins authoritatively.

## 10. Economy and crafting

**Chain:** gathering and hunting → Resource Market → Frontier Forge → craft and smithing →
equipment → maintenance.

**Specializations:** reuse the urban services infrastructure for tailor, tannery, armorer,
blacksmith, accessory artisan and backpack maker.

**Materials:** prefer resources already in the game:

- Plant fibers, wood and ropes.
- Treated, reinforced and dinosaur leather.
- Bone plates, shell fragments and osteoderms.
- Metal components when available.

**Recipes and prices:** declarative recipes per item. Analyze income, resource availability and
craft time before setting prices.

**Ledger:** use Tupi Coins and the existing ledger. Preserve atomic transactions, revisions,
receipts, idempotency and ownership validation.

## 11. Equipment UI

Build a professional character and equipment UI in the Ancestral Frontier identity.

**Layout:**

- 3D character or central portrait, with slots around it.
- Inventory and attribute comparison.
- Durability, rarity and maker information.
- Equip/unequip, upgrade and repair.
- Full-set preview.

**Previews and tooltips:**

- Inspect an item's look before crafting or buying it.
- Tooltips cover current attributes, the difference from the equipped item, required materials,
  compatibility, cost and restrictions.

All values come from the server and the real catalog. No non-functional buttons.

## 12. Clothing cosmetics

- **Variations:** dyes, fabric colors, patterns, adornments, symbols, leather variants and ornamental
  details.
- **Implementation:** use material parameters and shared textures, not hundreds of files that only
  change colors.
- **Separation:** cosmetics stay separate from functional attributes. Prepare a cosmetic layer that
  can grow without duplicating functional equipment.

## 13. Multiplayer replication

- **Visibility:** other players see equipped clothes, armor and accessories.
- **Payload:** visual id, slot, variation, configured color and equipment revision.
- **Transport:** on-demand messages or state changes. Never send full equipment in every movement
  snapshot.
- **Privacy:** full inventory, receipts and economic details stay private to the owner.
- **Sync points:** AOI entry, reconnection and region change.

## 14. Performance and scalability

Hundreds of concurrent players.

**Techniques:**

- Shared meshes and materials.
- LODs for armor, hair and accessories, plus animation LOD.
- Hidden covered body geometry.
- Asset cache, streaming, and instancing where applicable.
- Never load every possible combination.

**Measurements:** 10, 25, 50 and 100 equipped characters on Low, Medium, High and Extra-High.
Keep near-range visual quality and the 120 FPS goal.

**Server:** no visual processing or mesh deformation.

## 15. Security and final tests

**Validate:**

- Item ownership, slot compatibility, duplicated equipment and a full inventory.
- Equip, unequip, repair, upgrade, craft and buy.
- Death, reconnection and region transfer.
- Broken equipment and attribute modifiers.
- Human and mount life separation.
- Persistence and body customization.
- All weapons and all mounts.

**Deliverables:**

- Real captures of every set on different body types.
- Benchmarks with recorded results, and documented limitations.
- Updated ADRs, contracts, migrations, catalog and docs.

Never publish releases or deploy without authorization.

**Outcome:** a complete, modular, visually professional and economically integrated human
customization and equipment system, ready to grow over the coming years of TBG Origins.
