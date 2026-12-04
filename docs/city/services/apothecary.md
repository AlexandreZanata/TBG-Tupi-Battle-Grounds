# Frontier Apothecary (Botica)

`frontier_apothecary` (Alda) serves the crafts district. Integrated in ECO06 ([ADR-0041](../../decisions/ADR-0041-life-and-justice.md)); it serves every reputation, Bandits included.

| Tab | Capability | Engine | What it does |
|-----|------------|--------|--------------|
| Comprar | `buy` | ECO02 system merchant `apothecary_trader` ([shop](../../../content/backend/shops/frontier_apothecary.json)) | Healing herb 15, Tônico Restaurador 32, mount balm 40, mount tonic 95 Tupi Coins. The merchant also buys them back below value |
| Preparar | `recipes` | ECO03 station `capital_apothecary` ([recipes](../../../content/backend/crafting_recipes/recipes.json)) | Tônico Restaurador = 2 herbs + 2 fiber; mount balm = 3 herbs + 2 fiber; mount tonic = 2 balms + 2 herbs. Up to 10 per batch, no coin cost |
| Recuperação | `recovery` | ECO06 life request | Both bodies' health and cooldowns; use healing items on the explorer or a standing dinosaur |

## Command and response

- *Comprar* and *Preparar* use the market and crafting requests unchanged.
- *Recuperação* sends `IntentKind::Life { revision, action }` with `Consume { slot, mount }`. The answer is the private `LifeView` with the result, the new revision and the cooldowns.

## Authority and permissions

The server checks, inside one transaction:

- the bag slot holds a consumable;
- the item heals that kind of body;
- the target is owned and standing;
- the explorer is out of combat and the group is not cooling down;
- the body is not already whole.

The heal is derived from the catalog and capped at the authoritative maximum. Fallen dinosaurs are recovered at Casa da Montaria, not here.

## Persistence and acceptance

- One unit, the 30 s cooldown deadline, the life revision and an immutable receipt commit together.
- A replay of the revision returns *applied* without healing again.
- A reconnect neither resets the cooldown nor heals.

Contract: [`life_justice_pg.rs`](../../../crates/tbg-world-server/tests/life_justice_pg.rs). Guides: [CONSUMABLES](../../gameplay/CONSUMABLES.md), [LIFE-AND-DEATH](../../gameplay/LIFE-AND-DEATH.md). The implementation satisfies the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md).
