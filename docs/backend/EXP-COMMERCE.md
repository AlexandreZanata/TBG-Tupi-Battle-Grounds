# Tupi Coins, NPC offers, and crafting

The preview exposes Tupi Coins as `TC` using the existing `reward_token` SQL
wallet and its economy revision. Purchases and fees post balanced sinks.
NPC payouts post balanced mint entries. Wallet, inventory, limited stock,
receipts, and outbox entries commit in one PostgreSQL transaction before
the server reports success.

## Author a vendor or offer

Add a shop to [the shop catalog](../../content/backend/shops/frontier_trader.json).
Use a stable ID, a region key, coordinates in centimeters, and an interaction
radius. The Explorer Outpost has the Frontier Quartermaster, Resource Trader,
Mount Artisan, and Seasonal Trader. Shop interaction uses the character's
server position. The nearest in-range vendor is selected by default.

Add an entry under `exchanges` with an ID, name, revision, and bounded arrays
of typed `inputs` and `outputs`. Use `{"type":"currency","id":"tupi_coin",
"quantity":8}` for eight TC or `{"type":"item","id":"wood","quantity":1}`
for one unit of an item. The Resource Trader demonstrates purchases, sales,
and barter. The Mount Artisan exchanges hide and coins for reinforced leather.
Existing `offers` entries are still loaded as single-item purchases.

Set `initial_stock` for limited stock or omit it for unlimited supply. An
optional `restock_seconds` refills to the configured capacity when due.
Omitting it retains the remaining stock across restarts. Increasing capacity
alone preserves the old balance until a configured refill. The example
one-unit `last_iron_ore` offer can be used to check contention before buying
ore from the separate regular stock. `per_player_limit` is a lifetime
limit per character. `per_day_limit` resets at UTC midnight. Use
`required_level`, `required_event`, `starts_at_unix_seconds`, and
`ends_at_unix_seconds` to constrain availability.

The catalog checks each typed exchange against item appraisals. The appraisal
uses `exchange_value` when defined and otherwise uses the item's positive
base value. Both sides consume real resources, and the output appraisal cannot
exceed the input appraisal. Recipes that can feed trade are checked through
their ingredient chains. Wood, fiber, and herbs use appraisals compatible
with the existing farmer trade ratios. An appraisal is a validation input.
The amount paid always comes from the published offer.

Changing offer terms requires a new offer revision and backend bundle
revision. Recalculate file digests and sizes in
[the backend manifest](../../content/backend/manifest.json) before validating
the content bundle. A quote carries both revisions. A committed replay can
return its original trade result after terms change.

## Author a recipe or mount equipment

Add a recipe to [the crafting catalog](../../content/backend/crafting_recipes/recipes.json).
Give it a stable ID, revision, required level, station ID, ingredients,
`cost_tokens`, and an output with quantity. The Catalog's `cost_tokens`
field spends TC. The Market Workbench includes a reinforced leather recipe
and a timed Raptor Headguard Frame recipe. A positive `duration_seconds`
starts one recoverable job per character. Clients can claim the output once
it is ready and their inventory has space. The recorded output and fee
remain fixed for the job's lifetime. `requires_unlock` uses a durable
recipe entitlement when enabled.

Add resources and equipment in [the item catalog](../../content/backend/items/items.json).
Reuse an existing registered visual asset for a placeholder and set
`placeholder_visual` to `true`. Define mount compatibility with
`mount_equipment.mount_families` and a `slot` such as `MountHeadArmor`.
The headguard is craftable and persists as a bound item instance. Mount
armor sockets and render integration for its modular slots are prepared by
metadata for later artwork and equipment changes.
