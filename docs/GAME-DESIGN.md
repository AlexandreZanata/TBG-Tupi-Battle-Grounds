# TBG Origins game design

## Foundation pillars

- **One shared world.** Players enter the same logical world with persistent characters. Regions partition simulation work while concurrent players in the same encounter observe one authoritative outcome.
- **Mounted exploration.** The first character rides one prehistoric mount through a capital and an exterior forest. The relaxed capital and the more hazardous forest give movement a purpose beyond reaching a target.
- **Readable target combat.** Select an in-range creature and send an attack intention. The server resolves validity, movement, damage, and defeat. Preserve clear target, feedback, and disengagement states from an elevated camera.
- **Persistent progress.** A qualifying initial creature defeat produces a small durable reward once for the eligible entitlement. Retry shows the recorded outcome without issuing another grant.
- **Compact desktop foundation.** Establish a short playable loop, use Linux as the presentation reference, and validate Windows and desktop web separately. Prefer a small art and systems footprint while targeting a polished original presentation.

## First journey

1. Enter the capital on the initial mount. The first safe area teaches movement and makes the forest passage visible.
2. Cross into the outer forest and locate the initial PvE creature. Select a target before issuing an attack. Motion and attack feedback communicate what the server accepted.
3. The creature may disengage and return to its home area when combat eligibility ends. A qualifying defeat opens the reward result. Persistence confirms the reward before it is presented as final.
4. Travel back through the connecting passage or reconnect to the same character. The capital remains the legible point of return.

The current preview has a connected pair of regions, one mount and one creature species. The [observed route](evidence/ORIGINS-FOUNDATION-REPORT.md) records the paired-client movement, passage, mounted encounter and durable wallet. The proposed preview behavior and values live in [C011](contracts/C011-characters-and-mounts.md), [C012](contracts/C012-combat-and-life-cycle.md) and [C013](contracts/C013-creatures-and-ai.md). Reward eligibility and durability follow those rules and [C016](contracts/C016-inventory-and-economy.md).

## Identity and presentation

Propose original South American fantasy and nature through broad silhouettes, forest canopies, waterways, and a settlement whose materials read clearly from an elevated camera. Establish value and color contrast for the mounted character, target, obstacles and passage. Use original assets and identities. AAA is an ambition for polish. Judge asset approval and platform behavior on observed evidence.

Six regions, three creature species, PvP, trading, clans, events, and a content editor are roadmap scope. Mobile follows the desktop foundation.

[C001](contracts/C001-product-and-scope.md) sets foundation scope, [C003](contracts/C003-identity-and-authority.md) defines authority, and [the contract index](contracts/INDEX.md) tracks the dependent gameplay and economy rules. See [world design](WORLD-DESIGN.md) and the [roadmap](ROADMAP.md).

## Farm, experience and Evolution (Proposed, ADR-0024)

- **Movement.** Right click walks to the clicked ground point along a planned route; left click on a creature targets it, closes to striking reach and strikes whenever the cooldown allows; left click on another player follows them. WASD or arrows move at any time and cancel the order; Esc stops.
- **Capybara Meadow.** The first farm lies beside a pond in the Outer Forest. A herd of six capybaras grazes and wanders near home. A struck capybara bites back once if its attacker is in contact, and the herd runs together from the attacker, slower than a mount. A defeated capybara stays down for 3 s, then the herd regrows one 15 s later.
- **Experience.** Each defeated capybara grants **20** experience to the character that defeated it. Experience is durable and never decreases.
- **Evolution.** The mount grows through forms: **Juvenile** (start), **Adult** at **100** experience (larger, 130 HP) and **Alpha** at **300** (largest, 160 HP). A larger body also reaches further, because strike reach is measured between body edges.

Values are proposals for the preview; balance evidence comes later.

## Territories, mini-bosses and the Toxodon (Proposed, ADR-0025)

- **Territories.** Farm animals live in territories. Friendly species share one (capybaras and toxodons in the Capybara Meadow); an exclusive territory holds one species (the Toxodon Wallow). Animals never stand inside each other.
- **Spawning.** A territory fills at once, then respawns one animal at a time on its interval. After every **12** regular spawns of a species, the next one is its mini-boss, at most one alive per territory.
- **Capybara** — passive, 20 HP, 20 XP; flees with its group. **Capybara Elder** (mini-boss) — 60 HP, bites back for 6, 100 XP.
- **Toxodon** — defensive, 60 HP, headbutt 8, 60 XP; chases and strikes back at whoever struck it or its group, for up to 6 s inside its territory.
- **Ancestral Toxodon** (mini-boss) — territorial, 180 HP, headbutt 18, 200 XP; attacks characters within 9 m and, from 3–7 m, winds up for 0.8 s and charges 6 m for 26. A red strip on the ground shows the charge; stepping out of it avoids it.
- **Map.** The Outer Forest is 132 × 140 m. A minimap shows the area around the player and the creatures in view.

## Riding and walking on foot (Proposed, ADR-0027)

- **Dismount.** Press F while riding: the rider climbs down in **1.1 s** and lands **0.85 m** to the raptor's left; the raptor waits where it stood.
- **On foot.** The rider walks at **2.2 m/s** with a small footprint. On foot it cannot strike and passages do not take it; animals can still attack it.
- **Mount.** Press F on foot within **3 m** of your own raptor (or press F farther away to walk back to it): the rider climbs up in **1.4 s** and rides on where the raptor stood, in its current form.
- A respawn always starts mounted; leaving the region takes the raptor along.

## Backend economy and authority rules (Proposed)

- **Crafting stations (`BE011-I01`).** Crafting stations are defined in the backend content catalog by region, coordinates and interaction radius, and the server derives which stations are in range from the character's authoritative position (clients never supply a station id). `capital_workbench` sits in `capital` at `(1200, 800)` cm with a **600 cm** (6 m) interaction radius. Recipes with no station id may be crafted anywhere.
- **Kill reward proximity (`BE006`).** A character is eligible for a creature kill reward only when in the creature's authoritative region and within **2,000 cm** (20 m) of the defeat position.
- **Item binding (`BE001`, `BE002`, `BE008`).** Unique items declare a `bind_policy` in `items.json`: `None` (default, freely tradable), `BindOnPickup` (sets `ItemInstance::bound = true` on mint/grant; e.g., `reinforced_saddle`), or `BindOnEquip` (sets `ItemInstance::bound = true` permanently the first time the item is equipped; e.g., `frontier_weapon`, `frontier_armor`). Stackable items never bind. Bound items are refused in direct trades, marketplace listings and mail attachments.
- **Idempotency retention window (`BE012-I04`).** Operation receipts are retained for **24 hours** (`86,400,000 ms`). Compacting receipts older than 24 h advances a per-actor `OperationId` high watermark; any retry or older `OperationId` at or below the actor's watermark (or any UUIDv7 / retained receipt older than 24 h) is refused as expired instead of re-executing.
- **Territory contest scoring (`BE017`, `BE25`).** Capture points are strictly server-computed: each validated `TerritoryContest` action by an eligible guild member standing inside the territory's region during an open contest window awards **10** control points with a **5,000 ms** per-character cooldown.

## New mounts, fauna and frontier ranged weapons in backend catalog (Proposed, ADR-0028 + 2026-12-01 asset pack)

- **Besta Tupi (ADR-0028 alignment).** Backend catalog aligns `besta_tupi` with ADR-0028: attack bonus **8**, range **1,200 cm**, cooldown **28 ticks**, reload **18 ticks**, durability **120**, bound to the real `besta_tupi` visual asset (`placeholder_visual: false`).
- **Primitive frontier firearms.** `bacamarte_silex` (level 3, `BindOnEquip`, attack **18**, HP **+15**, range **650 cm**, cooldown **36 ticks**, reload **24 ticks**, durability **140**, close-range Carnotaurus synergy) and `carabina_explorador` (level 4, `BindOnEquip`, attack **15**, defense **+2**, speed **+150 bps**, range **1,600 cm**, cooldown **32 ticks**, reload **20 ticks**, durability **160**, long-range Raptor kiting). Both are craftable at `capital_workbench` and stocked by `frontier_trader`.
- **Terror Bird fauna (`outer-forest`).** `terror_bird` (155 HP, attack 22, defense 6, 58 XP, 11 tokens, respawn 35 s) and mini-boss `terror_bird_alpha` (420 HP, attack 36, defense 14, 185 XP, 38 tokens, respawn 240 s) drop stackable crafting materials `terror_bird_feather` and `terror_bird_talon` (with `terror_bird_alpha_boss` also able to drop `carabina_explorador`).
- **Carnotaurus & Ankylosaurus mount families and saddles.** Six mount palettes added to `progression/levels.json` while preserving `raptor_forest` as starter mount: `carnotaurus_forest` (lv 4), `ankylosaurus_moss` (lv 5), `carnotaurus_crimson` (lv 6), `ankylosaurus_iron` (lv 7), `carnotaurus_obsidian` (lv 8), and `ankylosaurus_ember` (lv 9), paired with craftable/purchasable `BindOnEquip` mount gear `carnotaurus_saddle` (lv 4, +8 atk / +10 def / +40 HP / +500 speed bps) and `ankylosaurus_saddle` (lv 5, +4 atk / +20 def / +85 HP / +250 speed bps).
