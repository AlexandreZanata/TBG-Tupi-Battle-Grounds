# Individual Equipment and the Weaponsmith Workshop (ECO04)

Every weapon a player owns is one individual item: an `item_instances` row with its own id, owner, single location, durability, upgrade level and provenance. Two bows of the same model are two different items. Weapons are crafted at the Weaponsmith Workshop, carried on the two-slot belt, fired in combat, worn by their shots, upgraded, repaired, stored in the bank and, later, traded between players.

The same engineering is meant for saddles, armor and accessories (see *Reusing it*).

Each section is marked **implemented** (the code exists), **integrated** (the live game uses it) or **planned**.

Related documents:

- Decision: [ADR-0039](../decisions/ADR-0039-individual-weapons.md).
- The crafting core it extends: [Universal Crafting Core](CRAFTING.md) (ECO03).
- Money: [Tupi Coins](TUPI-COINS.md). Trade: [NPC Commerce](NPC-COMMERCE.md).
- Counter: [Weaponsmith Workshop service](../city/services/crafting.md).

## The chain

```text
hunting, exploration → raw materials → Resource Market ⇄ Frontier Forge → refined materials
                                                                        ↓
                                         Weaponsmith Workshop → individual weapons
                                                                        ↓
                                use (wear) · upgrades · repairs · bank · (planned) player market
```

Nobody has to craft their own weapons. A crafted weapon is signed by its maker and, when its bind policy allows, can later be sold to other players.

## Identity and ownership (implemented, integrated)

| Concept | Where it lives |
| --- | --- |
| The weapon **model** (Besta Tupi, Arco Longo de Ipê…) | The catalog: `content/backend/items/items.json` and the world arsenal (`content/mounts/starter-mount.json`), cross-validated to identical stats |
| The **object** a player owns | One `item_instances` row: `instance_id`, `item_id`, `owner_character_id`, `location_kind`/`location_ref`, `durability`, `max_durability`, `upgrade_level`, `bound`, `origin`, `crafted_by`, `crafted_by_name`, `maintenance`, `created_at` |
| Its **place** | Exactly one slot row: `inventory_slots` (the bag), `storage_slots` or `outpost_vault_overflow` (the bank), or a future escrow |

- The compact catalog ordinal (0 Besta Tupi … 6 Arco do explorador) still drives visuals, animation and the public snapshot's `weapon_id`. It never grants ownership.
- The `outpost_vaults.carried`/`entitled` masks are retired: new rows default to 0, and the conversion below empties every existing one.
- **The belt** is the unreserved weapon instances in the bag, at most two (`united_weapon_bag` still guards it). A weapon reserved for a future trade stays in the bag but can't be armed.
- **Origins**: `legacy` (a converted entitlement), `starter` (onboarding), `crafted` (with maker), `loot` (ground pickup), `reward`. The server writes the maker's id and the name it had at the time; the client never names it.

## Converting historical entitlements (implemented)

`crates/tbg-world-server/src/persistence/armory/legacy.sql` runs with the migrator after the catalog and weapon ordinals are seeded (`prepare_hunting`).

- It defines `tbg_origins.convert_weapon_entitlements(world, character)` and calls it for every vault row that still carries a mask.
- A character without a vault row and without onboarding gets the identity default it was always served (two carried, all owned) before conversion.
- For each catalog weapon in `entitled`:
  - **Skipped** when the character already owns an instance of that model anywhere (no duplicates).
  - Otherwise minted bound, at full durability: into the bag when it was carried and the belt has room, else into the vault, else into the migration overflow.
  - The onboarding's starter weapon gets origin `starter`; the rest get `legacy`.
- The masks are then zeroed. A rerun converts nothing; a row an older binary writes later is converted at the next start.
- A new explorer's onboarding mints its starter bow directly (bound, origin `starter`) and grants nothing else.
- Development credentials (`serve --dev`, tests) receive the historical default through the same function.

Nothing runs in production until an operator applies a release; the migration has not been deployed.

## Crafting a weapon (implemented, integrated)

The `weapon_workshop` counter (Gael, crafts district) is bound to station `capital_armory` (`max_batch: 1`, `max_upgrade: 3`, `fee_sink: system_fee`). Its tabs are **Fabricar**, **Aprimorar** and **Reparar**.

A craft uses the ECO03 core: reach is checked by the authority, the request names the crafting revision and catalog revision, and the settlement runs in one savepoint:

1. Record the live wear of the carried weapons (see *Wear*).
2. Check the recipe (available, on an open tab), one weapon per operation, the inputs and the funds.
3. Take the inputs out of the bag.
4. Choose the destination: the bag if fewer than two weapons are carried and a slot is free (a slot the inputs freed counts), otherwise the bank vault. If neither has room, nothing happens (`InventoryFull`).
5. Mint the instance: full durability, upgrade 0, origin `crafted`, signed by the maker, `bound` only for `BindOnPickup` models.
6. Charge the cost through the monetary core.
7. Write the receipt (with the instance) and the outbox event.

A retry with the same revision returns the same receipt and the same weapon. Other terms conflict.

| Weapon | Recipe | Cost | Status |
| --- | --- | --- | --- |
| Besta Tupi | 3 madeira trabalhada, 2 corda, 2 placas de osso | 0 TC | available |
| Arco Longo de Ipê | 4 madeira trabalhada, 2 corda, 3 penas de ave-do-terror | 10 TC | available |
| Bacamarte de Sílex | 3 madeira trabalhada, 2 couro tratado, 2 ferragens | 15 TC | awaits an ore source |
| Pistola de Sílex Dupla | 2 madeira trabalhada, 2 ferragens, 1 couro tratado | 15 TC | awaits an ore source |
| Carabina do Explorador | 3 madeira trabalhada, 2 placas metálicas, 1 placa de osso reforçada | 20 TC | awaits an ore source |
| Mosquete Caçador Alfa | 2 placas de osso reforçadas, 2 couros reforçados, 2 placas metálicas, 1 fóssil raro | 30 TC | awaits an ore source |

- **Not craftable:** the starter Arco do explorador.
- **Firearms:** they wait for mining in Ancient Highlands, like the metallurgy recipes (animals never drop ore). Players who already own them keep, use, upgrade and repair them.
- **Old prototype recipes:** the `capital_workbench` weapon recipes stay untouched for the worker prototype until the owner approves replacing them.

## Effective stats (implemented, integrated)

There is one profile source:

- The world arsenal gives a model's damage, range, cadence (cooldown) and reload. The backend items repeat them, and content validation refuses any divergence.
- `tbg_world_core::upgraded_damage(base, level)` = base + ⌈base × level × 10%⌉. The same function feeds combat, the server's views and the client's numbers. It is the BE006 rule, applied once.
- Upgrades change damage only. Range, cadence, reload and durability are unchanged.
- The legacy backend `attack_bonus` is never added on top in live combat.
- The mount's genetics stay with the mount's natural attack, and a weapon gains nothing from them. The target's armor (genetic defense) is applied once, after the weapon's damage.

| Weapon | +0 | +1 | +2 | +3 |
| --- | --- | --- | --- | --- |
| Arco do explorador / Besta Tupi (8) | 8 | 9 | 10 | 11 |
| Arco Longo de Ipê (10) | 10 | 11 | 12 | 13 |
| Mosquete Caçador Alfa (21) | 21 | 24 | 26 | 28 |

## Combat (implemented, integrated)

- **The live belt.** The authority keeps each resident's belt in memory: instance, model, upgrade, durability, max durability and repair generation. The armed position is selected with intent `ArmWeapon { slot }` (keys 1 and 2), which tells two weapons of one model apart. `SelectWeapon` by model still works and arms the first instance of that model.
- **Every shot uses the armed instance's effective profile:** mounted or on foot, PvE or PvP. Animations, sounds and effects follow the model ordinal as before.
- **Refreshing the belt never queries PostgreSQL per shot.** It is reloaded:
  - at login;
  - after a bank operation;
  - after a craft, upgrade or repair;
  - after a pickup changed the bag's weapons.

  A reload keeps live wear for the same instance and repair generation, so it never restores durability.
- **A broken weapon (durability 0)** stays owned, carried and armed, but the authority refuses its shots. A mounted rider's ranged order falls back to the mount's natural strike when it is in reach.
- **The owner sees the belt.** The authority pushes its belt (`ServerMsg::Arsenal`, 0x8f) whenever the armed slot, a level or the durability changes. Other players only see the public model ordinal.

## Wear (implemented, integrated)

- **What wears a weapon.** Each applied shot (`Shoot` or `DualAttack`) costs the armed instance 1 point, whatever the number of projectiles drawn. Selecting, reconnecting, refused shots, local animations and repeated messages cost nothing.
- **Saving it.** Wear is written off the 20 Hz tick on the single checkpoint writer lane, monotonically:
  - **The write.** `durability = $new WHERE maintenance = $generation AND $new < durability`.
  - **When.** A write goes out after 5 points of wear, at once when the weapon breaks, after 10 s idle, and before a resident retires, transfers or the server drains or cuts over. Each is guarded by the drain's "can progress" rule.
  - **Before anything moves.** Every bank and workshop request carries the live wear and applies it first, before anything moves, upgrades or repairs.
- **Nothing restores it.** Reconnecting, changing region, dying, depositing, swapping or restarting doesn't. A report measured before a repair carries the old generation and is ignored.
- **After a crash.** Wear since the last write (at most 5 points per weapon, or 10 s) is lost, in the player's favour. A process failure can't create durability, because writes only lower it.
- **Binding.** A `BindOnEquip` model binds on its first worn shot (in the same write).

## Upgrades (implemented, integrated)

`CraftAction::Upgrade { instance }` raises one carried weapon by a level, up to the station's `max_upgrade` (3).

- **Cost.** Each weapon model has one `upgrade` recipe, and a level costs the recipe's inputs and coins times the level being reached.
- **The instance.** The weapon keeps its id, owner, provenance, wear and repair generation. There is no failure chance and no destruction, and no new item is created.
- **Who can upgrade.** Only the owner's own carried, unreserved instance can be upgraded (`NotOwned` otherwise). A weapon at the limit returns `MaxLevel`.

| Weapon | Per level (× level reached) |
| --- | --- |
| Arco do explorador | 1 placa de osso, 1 corda, 2 TC |
| Besta Tupi | 2 placas de osso, 1 corda, 5 TC |
| Arco Longo de Ipê | 1 placa de osso reforçada, 1 corda, 5 TC |
| Bacamarte, Pistola | 1 placa de osso reforçada, 1 couro tratado, 8 TC |
| Carabina | 1 placa de osso reforçada, 2 madeira trabalhada, 10 TC |
| Mosquete | 2 placas de osso reforçadas, 1 couro reforçado, 12 TC |

## Repairs (implemented, integrated)

`CraftAction::Repair { instance }` restores a carried weapon to full durability.

- **Cost.** One `repair` recipe per model. Materials are fixed. The coin cost is the recipe's rate × `repair_cost_tokens(durability, max)`: one coin per ten missing points (the BE006 function), minimum 1 when damaged.
- **The starter bow repairs for free.** It needs no materials and costs 0 TC, so a new explorer is never left without a usable weapon.
- **What changes.** Durability goes to max, and `maintenance` (the repair generation) goes +1. Level, damage, owner and provenance are untouched, and max durability never drops.
- **Refusals.** A weapon at full durability is refused (`NotDamaged`). Missing funds or materials leave everything as it was.

| Weapon | Materials | Coin rate |
| --- | --- | --- |
| Arco do explorador | — | 0 |
| Besta Tupi, Arco Longo de Ipê | 1 madeira trabalhada, 1 corda | 1 |
| Bacamarte, Pistola | 1 couro tratado, 1 madeira trabalhada | 1 |
| Carabina | 1 placa de osso, 1 madeira trabalhada | 1 |
| Mosquete | 1 couro reforçado, 1 madeira trabalhada | 1 |

## Money (implemented)

- **Where costs go.** Crafting, upgrade and repair costs go through the monetary core to the station's `fee_sink` (`SystemFeeSink` here). Nothing mints coins.
- **What the contract checks.** Minted supply is unchanged, the ledger is clean, and there is one `crafting.completed` event per operation (with `operation`, `instance`, `upgrade_level`, `durability`).
- **Planned, player-run workshop.** A player-run workshop would receive a `transfer` instead, and no new taxes exist.

## Bank and bag (implemented, integrated)

- **The bank.** Bank rows move weapon instances by slot (`DepositItem`/`WithdrawItem`), preserving instance, level, wear and provenance, and the belt limit is still two. The bank's weapons page lists every instance with level and wear, so two of one model are two rows. `VaultView.weapons` details up to 16 weapons (the belt first, then the vault); more stored weapons show as plain slots (ponytail).
- **The Hunter's Bag.**
  - The quick bar shows the belt instances with their render, level (`+2`), a durability bar and a broken state.
  - The equipment tab lists each carried instance, and its card shows level, damage, range, reload and durability.
  - Keys 1/2 and *Equipar* arm by belt position.
- **Nobody else sees it.** Other players never see the private belt or bank.

## Wire 1.17 (implemented)

| Message | Purpose |
| --- | --- |
| `IntentKind::ArmWeapon { slot }` (0x0f) | Arm a belt position |
| `CraftAction::Upgrade { instance }` / `Repair { instance }` | Services on one carried instance, at the view's revision and catalog |
| `CraftResult::NotOwned`, `MaxLevel`, `NotDamaged` | Service refusals |
| `CraftRecipe.stats`, `.max_durability` | A weapon recipe's profile |
| `CraftView.max_upgrade`, `.services` (`WeaponOffer`: card, upgrade and repair `ServiceQuote`) | The armoury view |
| `CraftReceipt.operation`, `.weapon` | Service receipts and the weapon card |
| `VaultView.weapons` | Owned weapon cards in the bag and the vault |
| `ServerMsg::Arsenal(ArsenalView)` (0x8f) | The live belt, private |

`WeaponCard` holds:

- instance;
- model ordinal and item id;
- place and slot;
- level, durability, max durability and repairs;
- effective stats;
- bound, origin, maker and creation time.

## Future trade between players (planned)

The future player market (`market_listings`, `market_escrow`, `trade_sessions` already exist in the backend schema) works on instances:

- **Listing.** Listing a weapon moves its slot row out and sets `location_kind = 'MarketEscrow'` (or `TradeEscrow`) under the seller's progression lock. Live wear is applied first, as for the bank. An escrowed weapon is neither on the belt nor armable.
- **Sale.** A sale changes `owner_character_id` and inserts the buyer's slot (or a `PendingReward` for offline delivery) in one transaction with the coin `transfer`. Level, durability, repairs, origin and maker travel with the instance.
- **Cancellation.** Cancelling returns the instance to the seller's vault.
- **Tradeable.** Only unbound instances can be traded:
  - **Bound:** starter and legacy weapons are bound, and `BindOnPickup` models bind when created.
  - **`BindOnEquip`:** these bind on their first worn shot.
  - **Free:** crafted models with no policy (Besta Tupi) stay tradeable.

  Bind policies were reviewed, not removed.
- **Price.** No price is imposed: `base_value` is a catalog reference, and players set prices.

## Adding to it

1. **A weapon model:** add the world arsenal entry (ordinal, damage, range, cooldown, reload) and its backend `Weapon` item with identical stats, `max_durability`, `bind_policy`, `name_pt` and descriptions. Validation refuses diverging stats. Add its visual profile (`mount_profile::WEAPONS`).
2. **A recipe:** a `weapons` recipe at a station with `service_id` (one stackable input list, output the weapon, `output_qty: 1`). Add `upgrade` and `repair` recipes with `upgrade_target_item_id` = the weapon. At most one of each per model and station.
3. **Limits:** `max_upgrade` on the station (1–15) and `max_batch: 1`.
4. **A cost:** `cost_tokens`. For upgrades it is multiplied by the level reached, and for repairs it is a rate per ten missing points.
5. Refresh `content/backend/manifest.json`, and `content/catalog.json` if a counter's capabilities change.

## Mount gear (ECO05)

Saddles and armor reuse the weapon path unchanged: `item_instances` identity, origin and maker, one-location slots, the workshop savepoint, receipts and replay, upgrade and repair with `maintenance`, and the conversion pattern ([ADR-0040](../decisions/ADR-0040-mount-gear.md)). What differs:

- **Place (implemented, integrated).** A piece is in an unreserved bag slot or installed on one owned dinosaur: `location_kind = 'Equipment'`, `location_ref = 'mount:<instance>:<slot>'` and one `mount_equipment` row per dinosaur and slot (saddle, head, body, legs, accessory). The bank stores weapons only, so the artisan always delivers gear to a free bag slot.
- **Anatomy (implemented, integrated).** An item names its `mount_slot`, the rigs it fits (`compatible_rigs`) and a public `gear_visual`. The content map [`mount_gear/rigs.json`](../../content/backend/mount_gear/rigs.json) names each coat's rig. The server checks the rig on every equip; the client draws a piece only when the asset registry's `attach.rigs` names the mount's rig. Pieces without a fitted model (head guard, leg wraps) stay disabled.
- **Stats (implemented, integrated).** Natural stats come from species, genes, level and Evolution. Installed, unbroken pieces add their upgraded modifiers once (`with_gear`), then the hard limits apply. Gear moves speed at most −30 %…+15 %. The same core function serves combat, movement, the stable ledger, the gear view and the client's before/after comparison. Mitigation is unchanged.
- **HP (implemented, integrated).** A gear change keeps current HP (no free heal); a login keeps the explorer's share of HP.
- **Casa da Montaria (implemented, integrated).** Its saddle and armor tabs equip and unequip one piece per gear revision, under the character lock, with one immutable receipt (`mount_gear_receipts`). It requires reach of the counter, a living explorer, no climb on or off and no combat tag. The ridden dinosaur's gear changes only on foot. A replaced piece returns to the slot the new one left; `BindOnEquip` binds on install.
- **Mount Artisan (implemented, integrated).** `capital_saddlery` crafts one piece per operation (recipe categories `saddles` and `armor`), upgrades pieces up to +3 (+10 % of each positive bonus per level, rounded up; penalties and speed unchanged) and repairs them (fixed materials plus a coin rate per ten missing points), in the bag or installed. The actor rereads its gear after the artisan works on it.
- **Wear (implemented, integrated).** Each landed hit on a mounted dinosaur wears every ridden piece by one point on the live actor; writes go with the weapons' batched, generation-guarded wear. A broken piece gives no bonus and stays installed and visible; a broken saddle stays structural.
- **Visuals (implemented, integrated).** Row flags carry the saddle variant (bits 2–4) and body armor variant (bits 5–7) of a ridden or parked dinosaur. The raptor bone barding is the first fitted armor model (760 triangles, socket `saddle`, rig `theropod_light_v1`).
- **Conversion (implemented).** [`legacy.sql`](../../crates/tbg-world-server/src/persistence/mount_gear/legacy.sql) installs every `saddle_item_id` as a bound instance (origin `starter` for starter dinosaurs, else `legacy`) and clears the right; a rerun converts only what remains. Onboarding installs exactly one starter saddle.
- **Wire 1.18 (implemented).** `MountGear` (0x10), the private `Gear` view (0x90), gear recipes, offers and receipts in the workshop view, and the row flags' visual bits.

Still planned: gear in the bank and the player market (with the escrow states weapons will use), the ankylosaurus saddle (needs metal), fitted head, leg and accessory models, and saddle variant models.
