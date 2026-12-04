# Frontier Forge

`frontier_forge` serves the crafts district. Maíra refines hides, bones, timber and fiber into tradable materials and components, using the [Universal Crafting Core](../../economy/CRAFTING.md) ([ADR-0038](../../decisions/ADR-0038-universal-crafting-core.md)). The station is `capital_forge`. The counter's tabs are **Refinar**, **Componentes** and **Receitas**.

## Command and response

The client sends wire 1.16 intent `Craft` with one of these actions:

- `Inspect`;
- `Craft`, with a recipe position and a batch of 1–20;
- `History`, with a page;
- `Receipt`, with a revision.

A craft names the character's crafting revision and the catalog revision it was shown. The private `CraftView` returns:

- the station's recipes with inputs, output, cost and availability;
- the player's quantities;
- the wallet, free slots and batch limit;
- the next revision;
- the result, the receipt and the history page.

## Authority and permissions

The server derives the following from authoritative state; the request never supplies them:

- the counter the living character reaches, the bound station and the open tabs;
- the recipe, its category and status, and the batch limit;
- every quantity, the unreserved materials in the bag (never the bank), bag capacity after the inputs leave, and any coin cost.

An open panel grants nothing: every craft is checked again. Receipts and history are readable away from the forge.

## Persistence and acceptance

**Persistence.** Each craft runs in one transaction and savepoint: bag, wallet (only when there is a cost), receipt (`crafting_receipts`) and outbox event, or nothing.

**Acceptance** comes from `tests/frontier_forge_pg.rs`, which runs the real authority with two wire clients on disposable PostgreSQL:

- refining five plates in one operation;
- a replay and a conflict;
- missing goods, an oversized batch, a recipe awaiting a source and a changed recipe list;
- two crafts racing for one stack;
- a full bag, and a slot freed by the inputs;
- a refusal away from the forge, with the receipt and history still readable;
- the product deposited in the bank, withdrawn and sold at the market;
- an unchanged money supply, with one event per committed craft.

Iron ingots, fittings and plates wait for an authoritative ore source (planned mining in Ancient Highlands).

The implementation satisfies the [shared transaction and replay contract](../INTERACTION-ARCHITECTURE.md). Sources:

- [recipes.json](../../../content/backend/crafting_recipes/recipes.json)
- [workshop persistence](../../../crates/tbg-world-server/src/persistence/workshop)
- [workshop wire](../../../crates/tbg-world-protocol/src/workshop.rs)
- [forge panel](../../../crates/tbg-world-client/src/game/workshop)
