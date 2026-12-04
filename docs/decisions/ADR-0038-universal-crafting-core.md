# ADR-0038: Universal Crafting Core and the Frontier Forge

- **Status:** Proposed. Requested by the owner on 2026-12-03 (ECO03). Only targeted PostgreSQL checks have run, and nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** ADR-0036 (Tupi Coins), ADR-0037 (NPC commerce), BE011/BE013 (crafting domain). Wire 1.15 → 1.16, backend migration 1009.
- **Guide:** [`docs/economy/CRAFTING.md`](../economy/CRAFTING.md)

## Context

The backend crate had an in-memory crafting engine with recipes at a historical `capital_workbench` position. The Explorer City's forge counter was a preview. The owner asked for the first production chain: raw materials obtained in the world, refined at the forge into tradable components, and a crafting foundation that later workshops reuse.

## Decision

1. **One crafting path for every workshop counter.**
   - The `refine`, `components` and `recipes` capabilities of any counter are served by `persistence/workshop`.
   - The station is resolved from the counter the character reaches. A bound station's only position is that counter.
   - Startup refuses an open crafting counter with no bound station.
2. **The existing catalog, extended.**
   - Stations gain `service_id`, `max_batch` and `fee_sink`.
   - Recipes gain `category` and `status` (`available`, `awaiting_source`, `disabled`).
   - Items gain localized names and descriptions, a production stage, an origin and a rarity.
   - Bound stations serve stackable refinement and component recipes only, and loading validates every reference and bound.
3. **Ten items and nine forge recipes.**
   - Five refined materials and one component use goods that exist today.
   - Iron ore and the three metal recipes are defined but `awaiting_source`: no authoritative ore source exists, and animals must not drop ore.
4. **Atomic, instant settlement.**
   - A craft of 1–20 repetitions runs in one savepoint: inputs out of the canonical bag (unreserved only), outputs in (slots freed by the inputs count), any cost through the monetary core, then the receipt and the outbox event.
   - The character's crafting revision is the operation identity. A replay returns the receipt, and other terms conflict.
   - Receipts and history are readable anywhere.
   - There are no queues, fuel, randomness or failure chance.
5. **No value from nothing (ECO03-A2).**
   - A recipe whose output any system merchant trades may not create `base_value`.
   - Davi buys four refined materials, at prices that pay a margin over raw goods but never over goods bought from him.
6. **Costs.** Costs are optional and go to `SystemFeeSink` or `SystemBurn` per station. A future owner is paid by transfer. Every starting recipe is free.
7. **Events.** `crafting.completed` is written to the transactional outbox with the receipt, for quests, achievements and professions.
8. **Wire 1.16.**
   - Intent `0x0e` (`Craft`: inspect, craft, history, receipt), and a private `0x8e` `CraftView`.
   - The view carries an empty station away from counters.

## Consequences

**Benefits**

- A new refinement or component station is catalog data plus a counter.
- Equipment, repairs and professions extend this core instead of replacing it.
- Crafting cannot change the money supply or duplicate goods. The contract proves replays, races and full bags.

**Costs and risks**

- Metallurgy stays unavailable until mining exists.
- The anvil cue is synthesized (a prototype) until a recorded take is pinned in the Audio Factory.
- Clients need wire 1.16.

## Reopen when

- Mining, equipment crafting, repairs, professions or player-owned workshops are scheduled.
- A recipe needs randomness, quality or time.
