# ADR-0039: Individual weapons and the Weaponsmith Workshop

- **Status:** Proposed. Requested by the owner on 2026-12-03 (ECO04). Only targeted PostgreSQL checks have run, and nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** ADR-0028/0030 (ranged weapons and the Hunter's Bag), ADR-0034 (vault), ADR-0035 (entitlements), ADR-0036 (Tupi Coins), ADR-0038 (Universal Crafting Core). Wire 1.16 → 1.17, backend migration 1010.
- **Guide:** [`docs/economy/EQUIPMENT.md`](../economy/EQUIPMENT.md)

## Context

Weapons were catalog options: per-character bit masks (`carried`, `entitled`) granted models, while a few physical bag rows existed for looted weapons. Two independent sources of ownership coexisted. Combat used one rule per model, and durability, upgrades and provenance existed only in the backend domain. The owner asked for weapons to become individual goods that players craft, use, upgrade, repair, store and later trade.

## Decision

1. **One source of ownership.** A weapon is an `item_instances` row in exactly one slot (bag, vault or overflow, later escrow). Masks no longer grant anything: new rows default to 0, and an idempotent conversion turns every historical entitlement into a bound instance without duplicating models already held as instances.
2. **The belt.** At most two unreserved weapon instances in the bag. The authority arms one by belt position (`ArmWeapon`), so two weapons of one model differ. The model ordinal remains for visuals and the public snapshot.
3. **One profile.** Combat fires with the armed instance's model rules and `upgraded_damage(base, level)` (+10% of base per level, rounded up). Views and the client use the same function, and the backend items are cross-validated to the world arsenal.
4. **Wear in memory, written safely.**
   - **In memory.** An applied shot costs one point on the live actor.
   - **When it is written.** Writes go out off the tick, batched, before any bank or workshop operation, and before retirement, transfer, drain or cutover.
   - **The guard.** Writes are monotonic within a repair generation (`maintenance`), so no reload, replay or stale report can restore durability or undo a repair.
5. **Broken weapons.** A weapon at 0 durability stays owned and armed, but its shots are refused and the mount's natural strike remains. The starter bow's repair is free and needs no materials.
6. **The Weaponsmith Workshop on the ECO03 core.**
   - Station `capital_armory` is bound to `weapon_workshop`.
   - Weapon recipes mint one instance per operation into the bag, or the vault when the belt is full.
   - Upgrade and repair recipes serve one owned, carried instance: an upgrade costs inputs × level reached (up to `max_upgrade` 3), and a repair costs fixed materials plus a coin rate per ten missing points.
   - Receipts, replay, conflicts, savepoints and outbox events are the forge's.
7. **Provenance.**
   - Origin is one of `legacy`, `starter`, `crafted`, `loot` or `reward`.
   - A crafted weapon stores the maker's id and the name it had when it made the weapon.
   - Bind policies are explicit: starter and legacy weapons are bound, `BindOnPickup` binds on creation, `BindOnEquip` binds on its first worn shot, and the rest are tradeable.
8. **Wire 1.17.** Changes:
   - weapon cards with stats, level, wear, repairs and provenance;
   - armoury quotes;
   - `ArmWeapon` (0x0f);
   - the private `Arsenal` frame (0x8f);
   - the bank's weapon cards;
   - service actions and results.

## Consequences

**Benefits**

- Weapons are goods with identity, history and upkeep, ready for a player market with escrow.
- Saddles and armor reuse identity, location, services, receipts and the conversion pattern.
- The money supply is unchanged by crafting and services, and the contract checks it.

**Costs and risks**

- **Firearm crafting** waits for an ore source.
- **Wear after a crash.** Up to five points or ten seconds of wear per weapon can be lost after a crash, in the player's favour.
- **Bank weapon details.** The bank details 16 weapons per view.
- **Clients** need wire 1.17.
- **The conversion** must run once per world with the migrator. It has not been run on any shared database.

## Reopen when

- Mining, the player market, armor or saddle crafting, professions or player-run workshops are scheduled.
- Weapons need random properties, failure chances or durability loss on repair.
