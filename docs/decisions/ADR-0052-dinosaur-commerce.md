# ADR-0052: Dinosaur commerce at the Grand Frontier Ranch

- **Status:** Proposed. Requested by the owner on 2026-12-05 (Living Economy, stage 3 of 3). Targeted checks only; nothing is deployed.
- **Date:** 2026-12-05
- **Extends:** ADR-0035 (mount individuals), ADR-0036 (Tupi Coins ledger), ADR-0037 (NPC commerce), ADR-0051 (ranch exhibits). Wire 1.23 → 1.24, backend migration 1015, backend catalog revision 12 → 13.
- **Guides:** [`NPC-COMMERCE.md`](../economy/NPC-COMMERCE.md), [`GAME-DESIGN.md`](../GAME-DESIGN.md#proposed--dinosaur-commerce-adr-0052)

## Context

The owner asked the ranch to sell real, persistent dinosaurs:

- individuals with fixed genes, never items or stacks;
- one ledger and one currency;
- shared limited stock that restocks slowly and survives restarts;
- atomic, idempotent purchases that hand over the very animal on display;
- Casa da Montaria integration with no loss for existing accounts.

ADR-0035 already stored dinosaurs as individuals. But the simulation still selected, levelled and checkpointed them by coat, and a unique index allowed one individual per coat. Raptors share the coat `starter-mount`, so a second raptor was impossible.

## Decision

1. **Individual identity.**
   - The simulation keys experience, selection and checkpoints by MountInstanceId: `MountLedger::Instance`, `LoadoutCommand::SelectIndividual`, `RosterEntry`.
   - A coat-level choice keeps the selected individual of that coat, else the coat's primary, else its lowest.
   - Migration 1015 adds `mount_instance_experience` and backfills it from the coat rows (starter instances also take the starter line's experience).
   - A coat's *primary* is its lowest individual that did not come from the ranch: the animal that held the coat before this decision. The server names it in `RosterEntry.primary`.
     - Its experience is still mirrored to the coat row, so a rollback keeps every value. Login selects the spawn coat's primary, the starter.
     - A bought animal is never a primary. Stock is numbered when bred, often before a new explorer's starter, so "lowest" alone would hand a bought raptor the starter's legacy experience and its place at login.
   - Only then is `mount_instances_one_per_coat` dropped.
   - Health and equipment were already per instance.
2. **Custody.**
   - `mount_instances` gains origin `ranch` and ownership `stocked` (no owner).
   - The runtime may update only `owner_character_id` and `ownership`. Genes, seed and origin stay immutable.
   - `mount_ownership_history` is append-only. Migration 1015 writes the first entry of every existing animal; every stock entry and purchase appends one.
3. **Stock** (`content/backend/ranch/grand_ranch.json`, `ranch_stock`, `ranch_families`).
   - Each open family has a capacity, an initial quantity, a restock interval and a weighted level distribution.
   - The server rolls an individual once, at stock entry, from a fresh private seed. The seed is never sent.
   - A listed animal takes the lowest free exhibit slot of its pen, or waits in the paddock until a slot frees.
   - Restock is lazy. Whenever a family row is read under lock (a view, a purchase or the 60 s off-tick job), each elapsed interval adds one animal until capacity. A full family restarts its clock.
   - Restarts never add stock, and nothing a player does rolls a new animal: no paid draws, no rerolls.
4. **Price.**
   - `price = ceil(base × min(40,000, rarity_bps + 1,000 × (level − 1)) / 10,000)`.
   - Rarity basis points: Common 10,000, Uncommon 14,000, Rare 20,000, Legendary 30,000, Mythic 40,000.
   - Base prices: raptor 300, carnotaurus 550, ankylosaurus 650 TC. Parasaurolophus and triceratops are priced (300 TC) but stay prepared: neither has mount support (RANCH-A1).
   - The price is computed on every read from the policy. A purchase carries the quote, and a different price refuses with `OfferChanged`.
5. **Payment.** One bundle unit is 4 wood + 4 capybara pelts + 2 animal bones, worth 30 TC.
   - Each material is valued at the highest price any merchant pays for it, and catalog load checks this.
   - *Coins:* the price.
   - *Materials:* `ceil(price / 30)` units, so 450 TC = 15 units = 60 wood + 60 pelts + 30 bones.
   - *Mixed:* `floor(units / 2)` units plus the coin remainder.
   - The bundle is never worth less than the price, and the ranch never pays out. So no loop through Davi or the ranch gains coins.
   - Materials are consumed as feed and bedding (burned). Coins go to the `grand_ranch` treasury through `settle_with_merchant`.
6. **Purchase.** The steps run in one transaction.
   1. Lock the buyer's progression row and check the per-character ranch revision. A retry returns its receipt.
   2. Lock the family row (restock), then the stock row `FOR UPDATE`. A sold or missing animal is refused with `Sold`.
   3. Compare the quote and check roster capacity (16 owned).
   4. Take the materials, then settle the coins (ledger operation `TBG-RANCH-PURCHASE:<who>:<revision>`).
   5. Hand the animal over (stocked → owned) and mark it sold, moving a paddock animal into the freed slot.
   6. Append the history entry, write the receipt and bump the stock revision.
   - Afterwards the runtime admits the individual to the live roster unselected, and it appears in Casa da Montaria.
   - Nothing teleports. HP, experience and genes are unchanged.
   - Two buyers serialize on the stock row, and the second gets `Sold`.
7. **Presentation.**
   - The public stock board (opcode 0x95) is sent on joining the capital and broadcast when its revision changes. It holds every listed animal: slot, registry, coat, level, genes, stats, rarity, price and the three payment costs.
   - Exhibit animals wear the listed individual's coat, and an empty slot shows *Aguardando reposição*.
   - G at a plaque opens the bound card.
   - Tainá's *Comércio de montarias* opens the commerce modal: species filter, individuals, a portrait and stats, a pinned comparison, the three payment modes, balance and materials, confirmation and receipt.
   - Private results use opcode 0x96. (0x94 belongs to the delta snapshot, ADR-0048; the ranch frames were renumbered when both stacks were consolidated.)
8. **Buyback (prepared).** The policy file declares it disabled: daily capacity, treasury floor, price share, and equipment returning to the owner. A pure eligibility check refuses mounted, incapacitated, reserved and breeding animals. Living Lineages turns it on.

## Consequences

- Server and client must ship together (wire 1.24). Migration 1015 must run before the new server starts. The cutover image moves to version 5, so a hot handoff from an older image takes the cold path.
- Numbering clashes with any other open change claiming migration 1015, ADR-0052, wire 1.24 or backend revision 13: whichever merges second renumbers.
- Economy at the audit: a forest hunter earns roughly 500 TC/h on capybaras and 1,100 TC/h on toxodons and terror birds (rewards plus loot sold to Davi).
  - A Common raptor is about 35 minutes of starter hunting.
  - A Rare ankylosaurus (1,300 TC) is about 1.2 hours mid-game.
  - Legendary and Mythic animals are long goals, rare by gene odds and never purchasable on demand.

## Reopen if

- Players hoard stock: lower capacity or add a per-character daily purchase limit.
- Live coin income differs from the audit by more than a factor of two.
- Living Lineages lands: enable buyback and breeding stock.
