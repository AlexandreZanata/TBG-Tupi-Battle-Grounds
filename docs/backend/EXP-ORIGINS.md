# Origins expansion content and operation

The active Preview server uses binary protocol 1.12. Clans, trade,
crafting, seasonal occurrences and World Boss rewards use the same
PostgreSQL instance as character locations and Ground Loot. Tupi Coins
use the existing `reward_token` balances and ledger entries.

## Player controls

- **K** opens Clans. Choose **Create clan** after typing a name, tag and
  optional description separated by `|`. The membership view shows
  roles and Clan XP. Enter a character number to invite, or select a
  member to manage their role. Search, incoming invites, applications and
  clan history have their own views.
- **U** opens the nearest vendor or station at Explorer Outpost. Browse
  offers, change the quantity and confirm an exchange. Use **Browse
  workbench** to switch between the armorer and the co-located legacy
  station. The southern market workbench also has its own position and
  recipes.
- **N** opens the regional calendar. The **World Boss** tab shows
  authoritative health, phase, time remaining, eligible contribution,
  provisional reward estimate and the durable final settlement.
- **Escape** closes the panel. A command with an uncertain result can
  retry using its original operation identifier.

## Seasonal calendar

Add an entry to `content/backend/events/seasons.json`. Annual rules take
an IANA timezone, start month, start day and duration in civil calendar
days. Weekly rules use ISO weekdays (Monday is 1). Monthly rules take a
day of the month. Fixed starts use UTC `YYYY-MM-DDTHH:MM:SSZ`. An
invalid civil date is skipped. The shipped four schedules are disabled.

Set the affected region keys and optional color and decoration asset
IDs. The Preview client uses the existing lighting, fog and decor
resources. It clears the effect when the active occurrence changes or
ends. A linked boss names its definition and authoritative region.

Recurring occurrence IDs derive from the UTC start time in seconds and
are scoped to their event. Publishing a revision updates same-start
upcoming occurrences and cancels superseded upcoming entries. Active
occurrences retain their current revision and authorized settlements.

## World Bosses

Place an authored file under `content/backend/world_bosses/` and name
it after the definition ID. The shipped Brontosaurus definition contains
the encounter rules, existing creature placeholder, server territory,
telegraph duration and two attack definitions. Link it from a seasonal
event or request it locally for a demonstration.

Adjust the `reward` pool and `ground_loot` in the definition. Defeat
freezes eligible effective damage by authenticated account. Largest
remainders allocate any leftover coins by deterministic tie-break.
Durable reward rows are settled in small batches using the original
ledger operation IDs. An admitted encounter retains its full definition,
including the reward pool. Tests may pin lower encounter health on an
isolated database to shorten the demonstration.

## Local operations

Use the existing guarded migrator connection on an isolated database.
Keep the official calendar disabled until it is approved. Examples for a
local authority with the expansion bundle active:

```text
tbg-world-server expansion-admin operator "local witness" events
tbg-world-server expansion-admin operator "local witness" start-event ancestral_festival 300
tbg-world-server expansion-admin operator "local witness" end-event ancestral_festival OCCURRENCE_ID
tbg-world-server expansion-admin operator "local witness" cancel-event ancestral_festival OCCURRENCE_ID
tbg-world-server expansion-admin operator "local witness" bosses
tbg-world-server expansion-admin operator "local witness" boss ENCOUNTER_ID
tbg-world-server expansion-admin operator "local witness" spawn-boss ancestral_brontosaurus outer-forest
tbg-world-server expansion-admin operator "local witness" cancel-boss ENCOUNTER_ID
tbg-world-server expansion-admin operator "settlement retry" retry-boss ENCOUNTER_ID
tbg-world-server expansion-admin operator "local witness" clans
tbg-world-server expansion-admin operator "local witness" stock
```

Boss inspection includes contributions and pending or settled rewards.
The preview connection processes outstanding entitlements idempotently
after restart. An authorized operator can retry a bounded batch for one
encounter using the same ledger identifiers. The local write operations produce an append-only audit
record.

## Shops, materials and recipes

Define vendors in `content/backend/shops/frontier_trader.json`. Give
each one a region, position and interaction radius. An exchange declares
typed item or `tupi_coin` inputs and outputs, revision, stock, restock,
limits and optional event or time requirements. For example, money in
and item out is a purchase, and item in and money out is a sale.
Mixing item and currency inputs supports a combined exchange. Keep
appraised input value at least as high as output value for trading.

Add material or equipment definitions to
`content/backend/items/items.json`. When adding mount gear, use the
existing mount family, equip slot, bind policy and recipe fields.
Define the station and recipe in `content/backend/crafting_recipes/recipes.json`.
Use ingredients, quantity, level and currency requirements. A timed
recipe reserves its inputs, records a durable job and delivers once
through the claim action. Refer to the
[commerce contract and examples](EXP-COMMERCE.md).

## Bundled revisions

Keep the bundle's file paths, byte counts and SHA-256 digests current in
`content/backend/manifest.json`. Publish a strictly higher revision with
the existing migrator command:

```text
tbg-backend-admin publish-content --content content/backend --assets assets/registry.json --actor operator --reason "Approve seasonal content revision"
```

For an existing database, use this publication path when adopting the
new backend revision. On a fresh database `migrate` seeds the initial
active backend bundle. The preview reads a newly active verified bundle
from its configured content directory for seasonal definitions, offers
and future boss requests. Authored merchant scenery in this revision is
included in the client package. Updated merchant positions need an
updated package to move their presentation.

## Preview migrations

| Migration | Effect |
| --- | --- |
| `1007-exp-clans.sql` | Extends guild membership, identity, controls, history and receipts. |
| `1008-exp-commerce.sql` | Adds exchange limits, durable results and timed crafting. |
| `1009-exp-world-bosses.sql` | Adds encounter checkpoints, contributions, rewards and Ground Loot eligibility. |
| `1010-exp-seasonal-events.sql` | Pins seasonal occurrence definitions, visual settings and boss definitions to a revision. |
