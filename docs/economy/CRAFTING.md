# Universal Crafting Core (ECO03)

One crafting infrastructure serves every workshop counter: refinement, components and, later, equipment, consumables, upgrades and repairs. The Frontier Forge (`frontier_forge`, station `capital_forge`, Maíra) is the first counter that uses it.

Each section is marked **implemented** (the code exists), **integrated** (the live game uses it) or **planned**.

Related documents:

- Decision: [ADR-0038](../decisions/ADR-0038-universal-crafting-core.md).
- Money: [Tupi Coins](TUPI-COINS.md).
- Trade: [NPC Commerce](NPC-COMMERCE.md).
- Counter: [service contract](../city/services/forge.md).

## The production chain

```text
hunting, gathering, trade → raw materials → Frontier Forge → refined materials and components
                                                          ↓
                         (planned) weapons, armor, saddles, tools ← other workshops
                                                          ↓
                                              storage, trade between players
```

Refining adds value relative to selling raw goods. A bone plate sells to Davi for 12 TC, while its three bones sell for 9 TC. The work itself creates no coins: crafting creates goods, and only merchants and players pay for them.

## How a craft flows (implemented, integrated)

1. **Inspect.** The player opens the forge counter (G or a click), and the client sends `Craft { revision: 0, catalog: 0, action: Inspect }`.
2. **Reach.** The authority checks that the living, unfenced character reaches the counter (`RegionState::counter_in_reach`) and resolves the station bound to it (`service_id`) and which tabs are open (`refine`, `components`, `recipes`). The request names none of these.
3. **The view.** A persistence worker answers with the private `CraftView`:
   - the station's recipes, with inputs, output, cost and availability;
   - the player's unreserved quantities of every item those recipes use or make;
   - the wallet and free bag slots;
   - the batch limit;
   - the next operation **revision**.

   This view is the quote: the panel shows needed, held and missing ingredients, the result and the cost from it.
4. **The craft.** `Craft { recipe, batch }` names that revision and the catalog revision. The authority re-checks reach and recomputes every term from the catalog: the inputs × batch, the output × batch and the cost × batch. Nothing sent by the client is trusted. The craft settles inside one savepoint, so any refusal leaves nothing consumed.
5. **Retries.** The same revision with the same terms returns the original receipt, so nothing is consumed or produced twice. The same revision with other terms returns `Conflict`. `Receipt { revision }` and `History { page }` work anywhere, even away from the forge, so a player who lost a reply can read what happened.

Snapshots never carry recipes, bags or receipts. Crafting runs on the identity worker lanes, never in the 20 Hz tick.

### Settlement order (shared with commerce, the bank and loot)

1. The character's `character_progression` row: it serializes every bag, commerce and crafting change of this player.
2. The character's `inventory_slots`. Inputs are taken first (unreserved units only), then outputs fill existing stacks and free slots. A slot emptied by the inputs can take the product.
3. The character's wallet, only when the recipe costs coins (through the monetary core).
4. The receipt in `crafting_receipts`, and the `crafting.completed` event in `outbox_events`.

Two crafts from one player run one after the other. Of two crafts that each need four of six fibers, exactly one succeeds. No region or world lock exists.

## Catalog (implemented)

The catalog lives in `content/backend/crafting_recipes/recipes.json` and `content/backend/items/items.json`. They are the existing files, extended with optional fields.

### Stations

```json
{ "id": "capital_forge", "name": "Frontier Forge", "region_id": "capital",
  "service_id": "frontier_forge", "max_batch": 20, "fee_sink": "system_fee" }
```

- **`service_id`:** binds the station to a `SettlementService`. Its counter marker is the station's only position; a bound station has no coordinates.
- **`max_batch`:** the most repetitions one operation may settle, from 1 to 50 (default 20).
- **`fee_sink`:** where a recipe's coin cost goes at a system-operated station: `system_fee` (the `SystemFeeSink` account) or `burn` (`SystemBurn`).
- **Legacy `capital_workbench`:** keeps its historical position and serves only the worker-engine prototype.

### Recipes

```json
{ "id": "refine_bone_plate", "name": "Press Bone Plate", "category": "refinement",
  "status": "available", "required_level": 1, "station_id": "capital_forge",
  "inputs": [{ "item_id": "animal_bone", "qty": 3 }], "cost_tokens": 0,
  "output_item_id": "bone_plate", "output_qty": 1, "upgrade_target_item_id": null }
```

**`category`** is one of `refinement`, `components`, `weapons`, `armor`, `saddles`, `accessories`, `consumables`, `upgrade` or `repair`. Counter-bound stations serve `refinement` and `components` (the forge), `weapons` (the armoury, ECO04) and `saddles` and `armor` (the mount artisan, ECO05), with `upgrade` and `repair` services on owned instances.

**`status`** is one of:

- `available`;
- `awaiting_source`: defined, but an input has no authoritative source yet (shown with that reason);
- `disabled`.

**Validation at load** (the server refuses to start otherwise):

- Every input and the output is an existing stackable item; there are 1–4 distinct inputs, and the output is not also an input.
- Quantities run from 1 to 99, the cost from 0 to 10,000 TC, and `required_level` is 1.
- At most 24 recipes per bound station.
- Every available `refine`, `components` or `recipes` counter capability has a bound station.

**`required_level` is 1** because the human explorer has no crafting level yet. A dinosaur's level is never used as a human skill.

### Items

Refined materials and components are ordinary stackable `Resource` items, so the bag, the bank, loot, the market and the farmers all recognize them. They carry:

- `name_pt`, `description_en` and `description_pt`;
- `stage`: `raw`, `refined`, `component` or `product`;
- `origin`: `hunting`, `gathering`, `farming`, `forge` or `mining`;
- `rarity`: 0–3.

They have no individual instances. `bind_policy: None` keeps them tradable.

| Item | Stage | Recipe (Frontier Forge) | Status |
| --- | --- | --- | --- |
| `treated_wood` | refined | 2 `wood` → 1 | available |
| `treated_leather` | refined | 3 `capybara_pelt` → 1 | available |
| `reinforced_leather` | refined | 2 `toxodon_hide` → 1 | available |
| `bone_plate` | refined | 3 `animal_bone` → 1 | available |
| `fiber_rope` | refined | 4 `plant_fiber` → 1 | available |
| `reinforced_bone_plate` | component | 2 `bone_plate` + 1 `fiber_rope` → 1 | available |
| `iron_ore` | raw (mining) | the Highland Mine (ECO07) | — |
| `iron_ingot` | refined | 3 `iron_ore` → 1 | available |
| `metal_fittings` | component | 1 `iron_ingot` → 2, or 3 `copper_ore` → 2 | available |
| `metal_plate` | component | 2 `iron_ingot` → 1 | available |

ECO07 (ADR-0050) adds twenty regional materials sold by the productive establishments. Each is consumed by a recipe, a barter or a supply order (flint and crystal shard by firearms, rare minerals by the Mosquete upgrade, hardwood by the hardwood Ipê Warbow, fine leather and fine cloth by the fine raptor saddle). [Regional production](NPC-COMMERCE.md#regional-production-eco07).

Each item's `base_value` equals the value of its inputs: `bone_plate` 18 = 3 × 6. Icons are rendered by `tools/ui/forge_icons.py` (Blender).

## Anti-arbitrage (implemented)

- **ECO02-A1 (merchants).** A merchant pays at most an item's `base_value` and charges at least it.
- **ECO03-A2 (crafting).** When any system merchant trades a recipe's output, the recipe must not create `base_value`: Σ outputs ≤ Σ inputs + cost.

Together they mean buying inputs from a system merchant, refining them and selling the product back can never be a guaranteed profit, at one merchant or across several. Buying 3 bones costs 27 TC, and the plate sells for 12 TC.

The legitimate margin comes from turning goods you obtained (hunting, gathering) into something merchants pay more for. Stock limits and finite treasuries bound even that. Player-to-player prices are never fixed by these rules.

## Money (implemented)

A recipe may cost `cost_tokens` × batch. The charge goes through the monetary core in the same savepoint:

- **System fee:** `fee()` into `SystemFeeSink`.
- **Burn:** `burn()` into `SystemBurn`.
- **Planned, player-owned workshop:** a `transfer` to the owner, which is never counted as a burn or a system fee.

All starting recipes cost 0 TC, so crafting leaves the money supply unchanged; the contract checks this.

## Receipts, history and events (implemented, integrated)

`crafting_receipts` (from BE013, extended by migration 1009) holds one immutable row per character crafting revision:

- the station, recipe and position, batch and catalog revision;
- the player's item deltas (inputs −, output +);
- the coin cost, where it went and the ledger transaction;
- the operation id.

`History { page }` returns eight rows at a time, newest first, and is never loaded at login.

Each committed craft also writes a `crafting.completed` row to `outbox_events` in the same transaction. It is published only after commit, exactly once per craft (a replay writes nothing), and is ready for quests, achievements, statistics, profession progress and contracts.

## Client (implemented)

The Ferraria counter's tabs are **Refinar**, **Componentes** and **Receitas**:

- **Refinar:** refinement recipes.
- **Componentes:** component recipes.
- **Receitas:** every recipe, with an available/all filter, and the "Aguarda uma fonte de minério" reason on metallurgy.

**The panel shows:**

- the confirmed TC balance and free slots;
- a recipe list with icons, the product, category and rarity, and the inputs (green when held);
- the selected product with its description;
- each ingredient needed × batch, held and missing (in red);
- the result and cost;
- a −5/−1/+1/+5/Max batch selector and the **Fabricar** button.

**After a confirmed craft** the panel shows a card with `+N product` and the consumed inputs, and the synthesized anvil cue `sfx_ui_craft_0N` plays. Both are driven by the receipt, so nothing plays before the commit.

Refusals show their reason, and a lost reply shows a safe-retry note. The panel exists in pt-BR and en-US.

## Adding to it

1. **A material:** add a stackable `Resource` item with `name_pt`, descriptions, `stage`, `origin` and `rarity`. Set its `base_value` to the value of its inputs. Add an icon to `tools/ui/forge_icons.py`, or a painted icon, and its path in `hunter_bag::catalog::icon`.
2. **A recipe:** add it to `recipes.json` with its station, `category` and `status`. Refresh `content/backend/manifest.json` (bytes, sha256, revision).
3. **A station or establishment:** add a bound station (`service_id`), mark the counter's `refine`, `components` or `recipes` capabilities `available`, and update the region's sha256 in `content/catalog.json`. No Rust is needed for a new refinement or component station.
4. **A cost:** set `cost_tokens`; the station's `fee_sink` decides fee or burn.
5. **At the market:** add a trade for the product to a merchant. Keep A1 and A2.

## Planned (not implemented)

- **Mining (Ancient Highlands).** Authoritative mining nodes give the metallurgy chain its source. Each node:
  - has a stable id and a position in the region catalog;
  - holds a finite quantity and regrows on a server clock;
  - is depleted on the region owner, with the same per-player progression lock and a receipt per extraction;
  - is replicated only as public "depleted/ready".

  Animals never drop ore. Once a source exists, set the three metal recipes to `available`.
- **Weapons: implemented and integrated in ECO04.** See [individual equipment](EQUIPMENT.md): `weapons` recipes mint one instance per operation, and `upgrade` and `repair` recipes serve one carried instance, at the Weaponsmith Workshop. **Saddles and armor: implemented and integrated in ECO05** at the Mount Artisan ([mount gear](EQUIPMENT.md#mount-gear-eco05)): one piece per operation into the bag, services in the bag or on the dinosaur. **Tools** reuse it (planned). The `capital_workbench` prototype recipes stay where they are until their replacement is approved.
- **Professions.** Count crafts per character and recipe category from receipts and outbox events. Experience and specialization would grant `required_level` checks and recipe discovery through a `character_professions` table. They never touch a dinosaur's genes, rarity or experience.
- **Player or clan workshops.** Give the station an owner (as merchants already have) and a fee paid by `transfer` to the owner's treasury, with permissions and business stock. The core and receipts stay as they are; only the operator and the fee recipient change.
- **Queues, fuel, random quality and failure:** deliberately absent.
