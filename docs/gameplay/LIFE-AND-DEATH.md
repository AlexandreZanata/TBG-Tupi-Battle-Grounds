# Life and death (ECO06)

Decision: [ADR-0041](../decisions/ADR-0041-life-and-justice.md). All numbers are **Proposed** in [GAME-DESIGN](../GAME-DESIGN.md#proposed--independent-life-and-frontier-justice-eco06).

## Two kinds of body

| Body | Health | Where it lives |
|------|--------|----------------|
| Explorer | 120 HP of their own (`DEFAULT_HUMAN_HP`) | `Character.human`, stored in `character_life.human_hp` |
| Each owned dinosaur | Its genetic, level, Evolution and gear maximum | `Character.mount_health[instance]`, stored in `mount_health` |

The entity in the world shows the body that is there now: the ridden dinosaur's health while mounted, the explorer's own on foot. Each change of body stores the outgoing body's health in its pool and shows the incoming one's.

**Nothing heals for free.** None of these changes health:

- mounting and dismounting;
- swapping dinosaurs at Casa da Montaria;
- installing or removing gear (the maximum moves, health is kept and capped);
- Evolution;
- crossing to another region;
- reconnecting or a server restart;
- respawning (except the explorer's own new life, below).

Only consumables (see [CONSUMABLES](CONSUMABLES.md)) and the stable's basic recovery heal.

## Riding into danger

While mounted, every blow lands on the dinosaur. Its gear wears by one point per landed hit (ECO05).

When the ridden dinosaur reaches zero:

1. It is **incapacitated**. Its body lies defeated where it fell for three seconds, visible to everyone, then goes to the stable.
2. The rider is thrown clear to a free spot alive, with exactly the health they had. The blow's excess never carries over.
3. Every installed gear piece of that dinosaur loses 10 % of its full durability, once.
4. The explorer continues on foot; the fallen dinosaur cannot be ridden, chosen at the stable, or healed.

The authority stores the fall at once, with its time (`mount_health.incapacitated_at`).

## Recovering a fallen dinosaur

At **Casa da Montaria**, tab *Recuperação*, once 120 s have passed since the fall:

- the free basic recovery stands it up at 25 % of its maximum;
- if it was the selected dinosaur and the explorer stands on foot, they ride it again where they stand.

The 120 s survive disconnecting and restarts (they count from the stored fall time). Higher health then comes from mount consumables.

## The explorer's death

When the explorer reaches zero on foot:

- they respawn at the usual pad, PvP casualties in a protected safe zone, with **full health of their own**: a new life, and the life counter grows by one;
- every dinosaur keeps the health it had; a fallen one stays fallen;
- every carried weapon loses 5 % of its full durability (a death in the wild) or 10 % (killed by another explorer), once;
- no experience, Tupi Coins, dinosaurs or items are lost, except the limited [PvP loot](PVP-DEATH-LOOT.md).

The life view shows the last death's summary: which life ended, who won (empty for the wild), and what it cost.

## Persistence

A batched writer stores health, the life counter, fallen dinosaurs and the [criminal record](CRIMINALITY-AND-JUSTICE.md) on the authority's single location lane:

- when something changed, at most every 5 s;
- at once on a fall, a death, leaving, a transfer or a drain.

No SQL runs per attack. A drain waits for the last write. A login installs what was stored without healing.

## Code

- Core: [`region/life.rs`](../../crates/tbg-world-core/src/region/life.rs), contract [`eco06_life_contract.rs`](../../crates/tbg-world-core/tests/eco06_life_contract.rs).
- Server: [`persistence/life`](../../crates/tbg-world-server/src/persistence/life), [`runtime/life_service.rs`](../../crates/tbg-world-server/src/runtime/life_service.rs), contract [`life_justice_pg.rs`](../../crates/tbg-world-server/tests/life_justice_pg.rs).
- Wire 1.19: [`protocol/src/life.rs`](../../crates/tbg-world-protocol/src/life.rs).
