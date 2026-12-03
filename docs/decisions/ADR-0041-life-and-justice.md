# ADR-0041: Independent life, the Botica, frontier criminality and PvP death loot

- **Status:** Proposed. Requested by the owner on 2026-12-03 (ECO06: LIFE01–06, ECO06-A/B/C, CRIME01–12). Targeted core, protocol, PostgreSQL and client checks; nothing is deployed.
- **Date:** 2026-12-03
- **Extends:** ADR-0027 (riding), ADR-0035 (mount identity), ADR-0037 (NPC commerce), ADR-0038 (crafting core), ADR-0040 (mount gear). Wire 1.18 → 1.19, backend migration 1012.
- **Guides:** [`LIFE-AND-DEATH.md`](../gameplay/LIFE-AND-DEATH.md), [`CONSUMABLES.md`](../gameplay/CONSUMABLES.md), [`CRIMINALITY-AND-JUSTICE.md`](../gameplay/CRIMINALITY-AND-JUSTICE.md), [`PVP-DEATH-LOOT.md`](../gameplay/PVP-DEATH-LOOT.md), [Botica](../city/services/apothecary.md)

## Context

A character had one health value: the entity's. Riding, dismounting, swapping a dinosaur at the stable, gear and Evolution rewrote it, and a login always started full. PvP outside the safe zones had no consequence beyond the fight. The owner asked for the explorer and every dinosaur to live apart, for no action to heal for free, for healing to cost consumables made and sold at the Botica, and for frontier PvP to carry reputation, restricted services, a wanted board and limited loot, without a second combat, inventory, economy or mount-ownership system.

## Decision

1. **Two kinds of body.** The explorer has 120 HP of their own (`DEFAULT_HUMAN_HP`, Proposed). Every owned dinosaur keeps its own health in a pool keyed by its instance. The entity shows the body in the world now: the ridden dinosaur's, or the explorer's on foot. Mounting, dismounting, a stable swap, gear, Evolution, a region passage, a login and a respawn move health between the entity and the pools and never heal.
2. **A ridden dinosaur absorbs the blows.** When it reaches zero it is **incapacitated**: it lies defeated where it fell for three seconds, then goes to the stable; its rider is thrown clear alive with their own health (no overflow); every installed gear piece loses 10 % of its full durability once (Proposed). A fallen dinosaur cannot be ridden, chosen or healed.
3. **Recovery at Casa da Montaria.** The stable stands a fallen dinosaur up, free, at 25 % of its maximum (Proposed), once 120 s have passed since it fell (durable `incapacitated_at`, so a relog does not reset it). Faster recovery comes only from Botica consumables after it stands.
4. **Death is a new life.** A defeated explorer respawns at full health of their own (the life counter grows by one); every dinosaur keeps the health it had, fallen ones stay fallen. Death costs 5 % (PvE) or 10 % (PvP) of the full durability of the explorer's carried weapons (Proposed); no experience, coins, dinosaurs or items are lost except PvP loot (§8).
5. **Consumables, not free heals.** `healing_herb` (45 HP) and `stamina_tonic`, renamed *Tônico Restaurador* (80 HP), heal the explorer; `mount_healing_balm` (100) and `mount_restorative_tonic` (250) heal a standing dinosaur. Use happens out of combat, under a 30 s cooldown per group (`HumanHealing`, `MountHealing`, persisted), and consumes one unit and heals in one transaction at a per-character life revision with an immutable receipt (replay returns the same result; another request at that revision is a conflict). Healing never exceeds the maximum.
6. **The Botica** (`frontier_apothecary`, Alda) has three tabs: *Comprar* (an ECO02 system merchant), *Preparar* (an ECO03 station: tonic = 2 herbs + 2 fiber; balm = 3 herbs + 2 fiber; mount tonic = 2 balms + 2 herbs) and *Recuperação* (use consumables, see both bodies' health and cooldowns).
7. **Criminality.** Every player hit records an aggression its victim may answer in self-defense for 30 s.
   - An unprovoked hit on a citizen makes the attacker an **Outsider** (600 s) and tags them as the initiator for 30 s: they can be struck even in a safe zone, and disconnecting leaves their body in the world (combat logging).
   - An unlawful kill makes a **Bandit**: 1800 s, +900 s per further kill, capped at 7200 s.
   - Notoriety follows the unlawful kills of the current streak: *Procurado* 1, *Perigoso* 2–3, *Criminoso habitual* 4–6, *Fora da lei* 7+.
   - Striking or killing an Outsider or Bandit is lawful; a citizen who brings one down counts a justice kill (justiceiro).
   - Criminal time runs down only while the explorer is online, alive, in the frontier and out of combat. All values Proposed.
   - This replaces the 3 s tag for initiators (`frontier_pvp_contract` now expects an initiator who fled into a safe zone to stay a target for 30 s). A disconnected fighter stays a target while its fight's lock lasts, and the authority keeps its body that long (30 s).
8. **Settlement permissions are declarative.** A settlement capability may name `allowed_reputations`. A Bandit cannot deposit at the bank or use the Resource Market, Ferraria, Armeiro, Artesão de montaria or Player Market. Outsiders and Bandits cannot take quests or expeditions. The stable's recovery, the Botica and the farm serve everyone. The server enforces it; the client shows the reason.
9. **PvP death loot.** A PvP death moves min(10, ⌊10 % of eligible units⌋) units of eligible materials (category `Resource`, unbound) from the victim's bag into escrow.
   - Only the winner may claim them for 30 s; unclaimed goods return to the victim.
   - A victim is protected from further loot for 10 minutes.
   - Kills between characters of the same account, or a repeat kill of the same victim within that protection, drop nothing (no alt-account farming).
   - Weapons, gear, coins and consumables are never looted.
10. **Wanted board.** A paged list of Bandits by notoriety and remaining time, with the region last seen and whether online. Never a position. Read at the explorer lodge.
11. **Persistence without per-hit SQL.** Health, life counter, record, cooldowns and fallen state are written by a batched life writer on the single location-writer lane, when they change and at most every 5 s, at once on a fall, death or leaving. Recovery, consumption and claims are their own transactions with receipts.
12. **Wire 1.19.**
    - A `standing` byte ends every row: bits 0–1 reputation, 2–4 notoriety, 5 initiator tag.
    - The `Life` intent (0x11): `Inspect`, `RecoverMount`, `Consume`, `ClaimLoot`, `Wanted`.
    - The private `Life` view (0x91): both bodies, cooldowns, record, loot offers and the last death's summary.
    - The `Wanted` view (0x92): a page of the board.

## Not done

Hunger, thirst, stamina, poisons, complex temporary effects, dinosaur breeding and permanent mount loss are out of scope, as are private bounties and black markets. Human progression (a growing human maximum) is a later decision.

## Reopen when

Playtests show fights decided by consumable spam (lower the heal or lengthen cooldowns), criminal time that never runs out (shorten timers), or loot farming between friends (tighten the eligibility).
