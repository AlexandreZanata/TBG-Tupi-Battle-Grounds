# C020 — Quests and events

**ID** — `C020`

**Version** — 1.0.0

**Status** — Implemented for quests (Chronicles of the Frontier, [ADR-0067](../decisions/ADR-0067-chronicles-of-the-frontier.md)). World events keep their own Lawless Frontier implementation and feed quest objectives.

**Owner** — Origins gameplay and event maintainers.

**Consumers** — Authoritative gameplay, the desktop client journal, persistence, economy and operators.

## Scope

Server-authoritative quests, the Frontier campaign, daily and weekly
contracts, NPC trust, titles and survey-chart rewards. Progress comes only
from authoritative events at the sites that own them; rewards settle
through [C016](C016-inventory-and-economy.md) in one durable transaction.
The pure engine is `tbg_world_backend::quests`; the runtime is
`tbg-world-server/src/runtime/chronicles/`; persistence is
`tbg-world-server/src/persistence/chronicles/` over migration 1021
([C015](C015-persistence-and-migrations.md)). Operations:
[CHRONICLES-OPERATIONS](../backend/CHRONICLES-OPERATIONS.md).

## Inputs and outputs

- **Input:** `IntentKind::Chronicles { revision, action }` (wire 1.33,
  [C007](C007-wire-protocol.md)) with `Inspect`, `Accept`, `Abandon`,
  `Track`, `Claim`, `Talk`, `Deliver`, `Ui` (eight interface kinds) and `Ack`.
  The client names a quest or an NPC; it never sends progress or rewards.
- **Input:** authoritative events queued by hooks after their own commit or
  simulation step (table below). A hook is one index lookup when no catalog
  objective reacts to its kind.
- **Output:** `ServerMsg::Chronicles(ChroniclesView)`: a full journal on
  admission, reattach, `Inspect`, stale or conflicting revisions and period
  rollovers; bounded patches afterwards, at most one per explorer every
  250 ms and only when something changed. `revision` is the next revision a
  mutating intent must name.

| Objective kind | Emitted from | Target |
| --- | --- | --- |
| `kill_creature`, `kill_alpha` | creature defeat in the region step | species id (normalised) |
| `kill_bandit` | defeat of a bandit species | species id and organisation |
| `collect_item` | ground pickups, merchant buys and barters, crafted outputs | item id |
| `deliver_item` | `Deliver` at the hand-in NPC (durable) | item id |
| `interact_with_npc` | `Talk` within 6 m | NPC id |
| `visit_region` | first observation of a region and every region change | region key |
| `use_passage` | the passage whose trigger held the explorer when a transfer started | passage id |
| `discover_area` | newly revealed map percent | region key, one unit per percent |
| `reach_location`, `visit_building` | position sample every 500 ms, only for explorers with such a quest | map place, service or structure id |
| `buy_item`, `sell_item`, `barter`, `supply_order` | committed merchant receipt | item id; merchant id for orders |
| `craft_item`, `refine_item` | committed workshop receipt (refinement/components recipes refine) | output item id |
| `upgrade_item`, `repair_item`, `equip_item` | committed workshop, gear and outfit results; loadout selection | `*` |
| `bank_deposit`, `bank_withdraw` | committed vault operation | `coins` or `*` |
| `use_consumable`, `recover_mount` | committed life heal or recovery | `*` |
| `mount`, `dismount`, `natural_attack`, `use_weapon` | accepted ride, attack and shot intents | `*` |
| `world_event` | committed world-event claim | `ancestral_treasure` or `ancestral_vein` |
| `caravan_delivery` | committed caravan contract delivery | `*` |
| `ui_action` | `Ui`, at most 4 per second | interface kind |

`evolve_mount` is never emitted (C-O03).

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `C020-I01` | Update progress only from eligible authoritative events, never from a client report of completion. `ui_action` is the only client-reported kind and guards at most 15 coins (ADR-0067 W-01, C-O04). |
| `C020-I02` | Apply progress at most once per eligible event and objective within one character and quest occurrence. Only the current step counts (C-O02). |
| `C020-I03` | A claim or delivery commits in one PostgreSQL transaction before memory or the client changes; `chronicle_claims` is unique on `(character, quest, occurrence)`, so a replay or a concurrent claim pays nothing (`AlreadyDone`, C-R01, P-05). A full bag rolls the whole claim back (`InventoryFull`). |
| `C020-I04` | Contract periods come from the server clock (`Periods::at`); draws are deterministic in the persisted per-explorer seed; occurrences are period ids, so reconnects, restarts and client clocks cannot renew a contract (P-04). Coins are clipped to the per-period cap. |
| `C020-I05` | Progress is stored per objective id and reconciled against the live catalog on load; a revision never moves credit to another occurrence (P-02). |
| `C020-I06` | Only characters created after migration 1021 start in `beginners-city` with the campaign `pending`; existing characters stay `optional` and are never moved or re-onboarded (C-E01). |
| `C020-I07` | No SQL in the tick, no global scans: hooks are O(1) when nothing reacts, the inbox is bounded (4096 events, overflow counted), views are bounded by the `MAX_CHRONICLE_*` limits, and the write-behind crash window is one flush interval (2 s) of non-economic counters. |
| `C020-I08` | Guaranteed objective drops (C-O05) spawn one unit per kill, only for one-time quests, only while the current step still needs the item, and are reserved for the killer (`ground_drops.reserved_for`). |

## Limits and open decisions

Active quests per explorer, offers and contract slots come from
`content/backend/quests/meta.json`. Proposed runtime limits (measure before
changing): flush interval 2 s, patch coalescing 250 ms, spatial sampling
500 ms, NPC reach 6 m, 4 interface acknowledgements per second, inbox 4096
events. Interface acknowledgements and rides count wildcard objectives only;
the wire names slots, not catalog items.

## States and errors

Occurrence status: `active` → `ready` → `claimed`, or `abandoned` /
`expired`. Campaign: `pending` → `started` (first paying claim) or
`optional`. Results (`ChronicleResult`): `Ready`, `Applied`, `Stale`,
`Conflict`, `Locked`, `NotOffered`, `AlreadyActive`, `AlreadyDone`,
`NotReady`, `NotActive`, `NotAbandonable`, `TooFar`, `MissingItems`,
`InventoryFull`, `TooMany`, `UnknownTarget`, `Unavailable`. Mutating
intents (`Accept`, `Abandon`, `Track`, `Claim`, `Deliver`) must name
`journal revision + 1`: lower is `Stale`, higher is `Conflict`, both answered
with a full view. `Ui` floods and `Ack` produce no view. A journal still
loading or settling answers `Busy`; a schema without migration 1021 answers
`RuleRejected` and counts `Unavailable`.

## Concurrency and security

The owner task serialises all journal changes per explorer; one claim or
delivery is in flight per explorer and blocks further intents. The claim
transaction locks the explorer's `chronicle_state` row first. The
write-behind upsert never overwrites a `claimed` row and merges counters
with `GREATEST` for the same accepted occurrence, so a late flush cannot
lower progress written by a delivery. Talk, Deliver and turn-in claims
check the authoritative position against the settlement NPC (6 m, alive,
same region, not in transfer).

## Persistence and compatibility

Migration 1021 adds `chronicle_state`, `chronicle_progress` and
`chronicle_claims` and `ground_drops.reserved_for`; `quest_progress` (1005)
is untouched. Details in [C015](C015-persistence-and-migrations.md).

## ADR-0070 amendment (arena objectives)

Objective kinds `arena_enter` (target `field` or `*`), `arena_bout` and `arena_win`
(target `duel`, `group` or `*`) are emitted by the server. A finished bout counts only if
it stayed live for at least 100 ticks past its countdown and its rival set differs from the
explorer's recent bouts, so arranged fights and alternate characters cannot farm progress;
every arena quest pays once (`repeat: once`). The optional chain `side_arena_q1_call` ..
`side_arena_q5_companions` is never required by the main campaign.

## Acceptance and evidence

- Engine: `cargo test -p tbg-world-backend --test chronicles_engine`.
- Runtime: `cargo test -p tbg-world-server --lib chronicles`.
- PostgreSQL: `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --lib chronicles::pg_test -- --ignored --test-threads=1`,
  the `c_o05_reserved_quest_drops_go_only_to_their_explorer` ground test and
  `--test adr0067_chronicles_pg -- --ignored --test-threads=1`.
- Per-tick cost: `cargo test -p tbg-world-server --lib chronicles_tick_cost -- --ignored --nocapture`.

## Planned implementation and evolution

Open for the owner: XP destinations (C-X01), shared cooperative progress
(C-C01), `evolve_mount` emission and item-specific `equip_item` targets.
