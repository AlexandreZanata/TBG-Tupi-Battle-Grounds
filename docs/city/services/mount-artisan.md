# Mount Artisan

`mount_artisan` serves the mounts district. Station `capital_saddlery` is bound to it on the [Universal Crafting Core](../../economy/CRAFTING.md) with the [individual equipment](../../economy/EQUIPMENT.md#mount-gear-eco05) path of ECO04 ([ADR-0040](../../decisions/ADR-0040-mount-gear.md)). Its tabs: **Fabricar** (`craft`), **Aprimorar** (`upgrade`), **Reparar** (`repair`) and **Equipamentos** (`gear`).

## Command and response

`Craft` names a saddle or armor recipe at the workshop revision and catalog; `Upgrade` and `Repair` name one owned piece by instance. The private workshop view returns:

- saddle (category 4) and armor (category 5) recipes with the piece's slot, base modifiers, durability and the coats it fits;
- the owner's pieces, installed ones first, with what an upgrade and a repair would take and give (never on a history page);
- receipts carrying the piece as it is now.

## Authority and permissions

The server checks reach of the counter, the catalog revision, inputs, coins, one piece per operation, `max_upgrade` 3 and ownership: a piece in the owner's bag or installed on the owner's dinosaur. Pieces without a fitted model are disabled recipes. Fees go through the monetary core as a system fee. Crafting never touches a dinosaur's genes, seed, rarity, experience or identity.

## Persistence and acceptance

One transaction per request under the character lock: savepoint, inputs, fee, mint into a free bag slot (or the service's guarded update), receipt and outbox event. A retry of a committed revision returns its receipt and mints nothing. After an upgrade or repair of an installed piece the actor rereads its gear, so the bonus counts at once.

Acceptance: [`mount_artisan_pg`](../../../crates/tbg-world-server/tests/mount_artisan_pg.rs) crafts, replays, refuses a batch and a disabled piece, repairs a broken installed barding and upgrades it with the money supply unchanged. [recipes.json](../../../content/backend/crafting_recipes/recipes.json) · [workshop persistence](../../../crates/tbg-world-server/src/persistence/workshop) · [gear persistence](../../../crates/tbg-world-server/src/persistence/mount_gear)
