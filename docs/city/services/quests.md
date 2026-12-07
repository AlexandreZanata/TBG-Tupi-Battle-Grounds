# Quests — Chronicles of the Frontier

Chronicles of the Frontier (`ADR-0067`) is the quest system of TBG Origins. Any settlement resident whose
service lists the `quests` capability can offer and receive quests. The Explorer Lodge (Joana) keeps the notice
board; Aruan's Apprentice Lodge in `beginners-city` opens the campaign. The full, generated list of quests is in
[CHRONICLES-CATALOG.md](../CHRONICLES-CATALOG.md).

## Quest hosts

- `apprentice_lodge` (Aruan, `resident-aruan`) is a new `beginners-city` service on the existing `bc_lodge`
  building, with the map marker `beginners-aruan`. Its only capability is `quests`.
- Every capital service except the player market, plus the outer-forest sawmill, the river-basin quarry and the
  highland mine, also lists `quests`: 24 hosts in total.
- The `quests` capability never narrows who a service admits. When a service's other capabilities share one
  `allowed_reputations` list, `quests` copies it. Otherwise it omits the list. The world-core test
  `adr0067_chronicles_npcs_contract.rs` checks this for all five reputations.

## Catalog layout

`content/backend/quests/` holds one file per chapter or concern. The backend manifest lists every file:

| File | Content |
|---|---|
| `meta.json` | chapters, contract slots and caps, trust levels, trust milestones, titles |
| `ch01_first_steps.json` … `ch07_colossi.json` | main chapters: 10/10/8/12/30/15/10 quests |
| `side_city.json`, `side_frontier.json` | side, trust, regional, cooperative, competitive, justice, emergent and legendary quests |
| `contracts_daily.json`, `contracts_weekly.json` | daily and weekly contract templates, in pools |

The chapters run in sequence. Each chapter's first quest requires the last quest of the previous chapter. Chapter 5
branches into three routes (river and highlands, the trail forests, the deserts) and closes at
`ch05_q30_frontier_atlas`.

## What objectives target

| Kind | `target` | Resolved against |
|---|---|---|
| `visit_region` | region key | `content/catalog.json` regions |
| `reach_location`, `discover_area` | map place id | `map_places` of the objective region |
| `visit_building` | structure id | `structures` of kind `building` in the objective region |
| `use_passage` | passage id | `passages` of the objective region |
| `interact_with_npc` | resident id | settlement residents (`resident-…`) |
| `kill_creature` | creature id or `*` | species that spawn in the objective region |
| `kill_alpha` | elite id or `*` | elites (`species[].elite`) that spawn in the objective region |
| `kill_bandit` | `ash_claw`, `iron_fang`, `frost_crown`, a `bandit_*` creature, or `*` | bandit species of that organisation in the region |
| `supply_order` | shop id or `*` | backend shops with orders |
| `bank_deposit`, `bank_withdraw` | `coins` or item id | — |
| `craft_item`, `refine_item`, `upgrade_item`, `repair_item` | output item or `*` | available recipes of the matching category |

## Authority

The server alone counts progress from its own events and pays rewards. Clients only send intents to accept, abandon,
claim or track a quest. Claims apply coins, items, trust, charts and titles in one transaction, which is idempotent
on `(character, quest, occurrence)`. No quest pays experience (C-X01).

## Economy

Coin ceilings per difficulty are 10/40/90/200/400/800 (C-R03). A quest with a UI-only objective pays at most 15.
Daily contracts are easy and pay at most 35 coins. With three daily slots, the best possible draw is 95 coins,
under the 120 daily cap. Weekly contracts are hard and pay at most 180. With two weekly slots, the best possible
draw is 350, under the 400 cap. The generated catalog report lists the coin total of every chapter.

## Risk notices

Every quest's risk notice must cover the places its objectives involve (C-R02):

- Waypoints, places, buildings and passages use the risk tier at their position.
- `visit_region` uses the region's default tier.
- A kill objective uses the most lenient tier where its target spawns.
- Green maps to `safe`, yellow to `wild` and red to `lawless`.
- Lawless risk must be declared as `lawless`. `competitive` does not replace it.

## Prepared content

`side_nilo_ancestral_bond` (Nilo, legendary, `evolve_mount`) is `prepared`. It ships in the catalog, but no one can
accept it until mount evolution is a server event. No live quest requires it, and it is never a contract.

## Validation

- `BackendCatalog::chronicle_problems()` checks the catalog on its own when it loads (C-V01..C-V20).
- `validate_against_world_and_assets` also checks it against the world:
  - givers and turn-ins are residents that offer quests;
  - every host offers a live quest;
  - targets and waypoints resolve inside the declared region;
  - kill targets spawn at reachable points;
  - guaranteed drops are in the creature's loot;
  - risk notices are honest;
  - the chapter chain holds;
  - a full contract draw stays under the caps.
- The tests are in `crates/tbg-world-backend/tests/chronicles_world.rs` and `chronicles_engine.rs`.

[ADR-0067](../../decisions/ADR-0067-chronicles-of-the-frontier.md) ·
[authoring guide](../../backend/CONTENT-AUTHORING.md#4-chronicles-quests) ·
[engine](../../../crates/tbg-world-backend/src/quests/) ·
[world cross-check](../../../crates/tbg-world-backend/src/content/chronicles_world/)
