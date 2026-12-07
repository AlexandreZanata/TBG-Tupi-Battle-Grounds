# ADR-0067: Chronicles of the Frontier — Server-Authoritative Quests, Campaign and Guided Navigation

- **Status:** Accepted (Proposed coin values, contract caps and trust gains subject to owner review). Requested by the owner on 2026-12-07 (Chronicles of the Frontier); delivery and release 0.9.4 requested the same day.
- **Date:** 2026-12-07
- **Contracts:** [C003](../contracts/C003-identity-and-authority.md), [C007](../contracts/C007-wire-protocol.md), [C014](../contracts/C014-content-and-assets.md), [C015](../contracts/C015-persistence-and-migrations.md), [C016](../contracts/C016-inventory-and-economy.md), [C020](../contracts/C020-quests-and-events.md), [C022](../contracts/C022-rendering-and-presentation.md).
- **Extends:** Wire `1.32 -> 1.33`, backend manifest revision `15 -> 16`, backend migration `1021` (the series the server applies, as `1020` map discovery did).

## Context

Origins had a quest *foundation* that nothing used: `tbg-world-backend` carried six objective kinds, two
sample quests and an in-memory `QuestStore`, `tbg_origins.quest_progress` (migration 1005) had no Rust caller
and the live `tbg-world-server` never touched `BackendEngine`. A new explorer therefore spawned in the capital
with no guidance. The owner asked for a complete, playable campaign, regional progression and guided navigation
that reuses what already exists.

This ADR evolves the existing foundation. It does **not** add a second quest engine: the live server and the
backend prototype both drive `tbg_world_backend::quests` (invariant P-01).

## Decision

### 1. One engine, three layers

| Layer | Where | Rule |
|---|---|---|
| Declarative catalog | `content/backend/quests/*.json`, `quests/meta.json` | validated by `BackendCatalog::chronicle_problems()`; the server refuses to start with any problem (C-V01..C-V20) |
| Pure engine | `tbg-world-backend/src/quests/` | no SQL, I/O or wall clock; transitions on `CharacterQuests` |
| Runtime + persistence | `tbg-world-server` | event hooks at authoritative sites, durable claim transaction, `ChroniclesView` push |

Invariants:

- **P-01** One engine for server and backend prototype.
- **P-02** Progress is stored per *objective id*; the current step is derived from counts, so a revised quest keeps
  its progress (`QuestProgress::reconcile` drops unknown ids, clamps the rest, never touches a settled occurrence).
- **P-03** All transitions are methods on `CharacterQuests`; the server passes `now_ms` and persists the dirty set.
- **P-04** Contract periods come from the *server* clock (`Periods::at`: UTC day, ISO week from Monday). The draw is
  `sha256(seed || period || quest id)` over the unlocked templates, one per pool until slots outnumber pools.
  A persisted occurrence id (`0` once, day number, week number) makes reconnecting, restarting or changing the local
  clock unable to renew a contract.
- **P-05** A claim is a pure `ClaimPlan` (coins, items, trust, charts, titles) applied in one durable transaction.
  The in-memory state changes only after the commit (`finish_claim`). The plan clips contract coins to the period cap.
- **P-06** NPC markers are derived per explorer from their own state and never shared.

### 2. Event-driven progress without scans

`ChronicleIndex::build(&BackendCatalog)` is an immutable, catalog-wide index keyed by `(objective kind, normalised
target)` with a wildcard `*` bucket. An event is `ChronicleEvent { kind, target, qty, region, group }`; the server
looks it up (O(1)), walks only the quests the explorer has open, and updates counters. There are no global scans,
no SQL in the 20 Hz tick, and bounded queues: progress is write-behind (dirty set flushed by the DB worker); the
crash window is at most one flush interval (about 1-2 s) of non-economic counters. Economic effects (claims, item
deliveries, coin payouts) are never write-behind: they commit before the client is told (AGENTS.md).

Spatial objectives (`reach_location`, `visit_region`, `discover_area`, `use_passage`) are emitted from the existing
position, region-change, discovery-cell and passage code. `ChronicleIndex::spatial_quests` names the quests that
need a position sample so that explorers with none open pay nothing.

Objective kinds (32, `QuestObjectiveKind::ALL`): `kill_creature`, `collect_item`, `deliver_item`, `visit_region`,
`interact_with_npc`, `craft_item` (the original six keep their names) plus `visit_building`, `reach_location`,
`discover_area`, `use_passage`, `kill_alpha`, `kill_bandit`, `natural_attack`, `use_weapon`, `buy_item`, `sell_item`,
`barter`, `refine_item`, `upgrade_item`, `repair_item`, `supply_order`, `caravan_delivery`, `equip_item`,
`bank_deposit`, `bank_withdraw`, `use_consumable`, `mount`, `dismount`, `recover_mount`, `evolve_mount`,
`world_event`, `ui_action`.

- **C-O01** A quest has 1-6 steps; a step has 1-6 objectives, `all` (simultaneous) or `any` (alternative).
- **C-O02** Only objectives of the *current* step count; later steps ignore events until their turn.
- **C-O03** A kind the server does not emit (`evolve_mount`) may appear only in `availability: prepared` quests,
  which are never offered. The journal does not show prepared quests.
- **C-O04** `ui_action` is the only client-reported kind and the server cannot verify it; a quest holding one may
  pay at most 15 coins. Everything else is emitted by the server from authoritative state.
- **C-O05** `guaranteed_drop_from` makes the explorer's kills of the named creature leave the objective item on the
  ground (bounded to the remaining count, one-time quests only). It solves the starter trap where the juvenile
  capybara's ground drop chance is 10 % (`content/ground-loot.json`) although its loot table always holds a pelt.
- `retroactive` objectives (`equip_item`, `mount`) count existing authoritative state when the step opens.

### 3. Entry, campaign and the first quest

- **C-E01** *Only new characters* start the campaign. `create_character` places them in `beginners-city` and sets
  `campaign = Pending`; the first main quest (`auto_accept`) is accepted on admission. Existing characters are never
  teleported, re-onboarded or re-granted: their campaign is `Optional` and waits in the journal and at the NPCs.
- Aruan, *Mestre dos Aprendizes*, is a settlement NPC attached to the existing `bc_lodge` building of
  `beginners-city` with the `quests` capability, a Character Creator look and idle/gesture animations.
- NPC ids are the settlement resident ids (`resident-aruan`, `resident-explorer-bank`, ...). Quests reference them
  by id; the content cross-validation checks every id against `content/regions/*.json` (C-N01).

### 4. Rewards, economy and trust

- **C-R01** Rewards are issued through the Tupi Coins ledger. `quest_rewards` is now an *enabled* source in
  `content/economy/tupi-coins.json` (`max_per_event 1000`, no budget). The claim transaction applies mint, items,
  trust, charts and titles together and is idempotent on `(character, quest, occurrence)`.
- **C-R02** Every quest declares a risk notice (`safe`, `wild`, `lawless`, `competitive`) shown before acceptance.
- **C-R03** Coins per quest are capped by difficulty (`coin_ceiling`: 10/40/90/200/400/800); contracts are also
  clipped by the per-period caps in `meta.json` (`daily_coin_cap`, `weekly_coin_cap`).
- **C-X01** *No XP.* No quest pays experience in this milestone: the character level curve and mount evolution stay
  driven by combat and care. The owner may open an XP destination in a later ADR.
- **C-S01..C-S04** NPC trust is a percent per NPC (`0/25/50/75/100` levels in `meta.json`). Quests grant 1-25
  points; a quest may require trust with its giver; `trust_milestones` pay a one-time gift for the claim that
  crosses a threshold; `charts` rewards unlock the existing survey chart of a region.

### 5. Cooperative and competitive content

- **C-C01** Cooperative quests are *individual progress made while in a party or clan group* (`group` on the
  objective, evaluated from the existing party/clan state). No shared mutable quest state exists.
- Competitive quests are contested objectives (`risk: competitive`, red `!` marker); the server awards each explorer
  their own progress. There is no first-come-only reward.

### 6. Wire 1.33 (`C007`)

- Client intent `0x1e Chronicles { revision, action }`; actions: `Inspect`, `Accept`, `Abandon`, `Track`, `Claim`,
  `Talk`, `Deliver`, `Ui`, `Ack`. The client never sends progress or rewards (W-01).
- Server opcode `0xa5 Chronicles(ChroniclesView)`: full journal on login and `Inspect`; patches afterwards.
  Contains active rows (counts by objective order), claimed ids, offers (contracts with the period end), trust,
  titles, NPC markers (`1` grey `?`, `2` blue `!`, `3` red `!`, `4` gold `!`, `5` gold `?`, `6` green check),
  one-shot notices and the new wallet balance after a paying claim (W-02..W-04).
- The client embeds the quest catalog (`include_str!`) for titles, texts and waypoints; the server sends only ids,
  progress, markers and notices, so a catalog revision never needs a text on the wire.

### 7. Guided navigation, UI and audio (client)

- **Ancestral Trail:** a blue footprint trail to the tracked objective. The route is computed locally from the
  region `NavGrid` and the region passage graph; footprints are pooled/instanced, local-only (never replicated),
  and obey the frame rules (`docs/perf/RULES.md`, F1-F9). It is configurable (off / subtle / bright, length).
- **Markers:** NPC world and minimap markers follow P-06 and the wire marker values.
- **Journal "Crônicas da Fronteira":** spawn-on-open window on a configurable key (default `T`), chapter tree,
  quest detail, objectives with counts, rewards, risk notice, track/abandon. **HUD tracker:** compact in first and
  third person. **Dialogue:** a reusable NPC dialogue panel integrated into the city counters.
- **Audio:** accept/progress/ready/claim cues from the existing procedural Audio Factory; no new audio files.

### 8. Persistence (`C015`)

- Backend migration `1021-chronicles.sql`: `tbg_origins.chronicle_progress`,
  `chronicle_claims` (unique `(character, quest, occurrence)`), `chronicle_state` (campaign, tracked, trust,
  titles, contract seed). Non-destructive, additive; `quest_progress` (1005) stays untouched and unused.
- Hydrated on login, flushed by the DB worker, claims in the same transaction as the ledger and inventory writes.

### 9. Content scope

Seven chapters (`ch01..ch07`, 10/10/8/12/30/15/10 main quests), 30-50 side quests across the NPCs, and 20-30
daily/weekly contract templates, bilingual (pt-BR/en-US), with quality over padding. Colossus quests (T-Rex,
Brontosaurus) are real fauna fights with no fake world boss.

## Consequences

- The catalog digest now covers `chronicles` metadata; the backend manifest is refreshed with
  `scripts/refresh-backend-manifest.py` (revision bumps only with `--bump`).
- Wire 1.33 touches every protocol fixture (`v1_33.hex`).
- The old six-kind quest structs and `starter_quests.json` are replaced; tests pin the new ids.

## Limits and open decisions (for the owner)

- No XP rewards (C-X01). Cooperative quests do not share progress (C-C01). `evolve_mount` is prepared, not emitted.
- A server crash can lose at most one flush interval of non-economic quest counters.
- Wire 1.33 may collide with other open fronts that also bump the minor version; integration must renumber.
