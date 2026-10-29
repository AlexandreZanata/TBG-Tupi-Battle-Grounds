# Game Design — Tupi Battle Grounds

> Authoritative game rules. Legacy rules are preserved from the archived
> design (sources S1–S5 below); MVP additions are marked **Proposed** and
> every number in §5 is a **new assumption** to be tuned by playtests.
> Technology lives in [ARCHITECTURE.md](ARCHITECTURE.md), never here.

## 1. Identity and pillars

**Tupi Battle Grounds (TBG)** is an open-source, browser-first, real-time
1v1 strategy game: automatic combat on a single lane, a continuous
five-offer shop, branching unit evolution, and faction synergies. No
micromanagement — depth comes from what you buy, when you deploy, how you
evolve, and which factions you combine.

| # | Pillar (confirmed legacy, S1) |
|---|-------------------------------|
| 1 | Live 1v1 PvP: both players act simultaneously; the board evolves in real time |
| 2 | One `BattleLine`: no lateral movement |
| 3 | Automation: units move and fight without player input |
| 4 | Continuous `Shop`: offers rotate during combat; no preparation phase |
| 5 | Branching `Evolution` of deployed units |
| 6 | Faction `Synergy` bonuses |
| 7 | Authoritative server owns every competitive outcome |
| 8 | Free-to-play, cosmetics only; never pay-to-win |

## 2. Glossary (ubiquitous language — use exactly)

| Term | Meaning | Code name |
|------|---------|-----------|
| TBG | Tupi Battle Grounds, the product | `TBG` |
| Match | One live session between two players, from start to outcome | `Match` |
| BattleLine | The single lane where units deploy and fight | `BattleLine` |
| Unit | Deployable character with `Archetype`, `Faction`, stats, `Energy` cost; not a skin | `Unit` |
| Archetype | Mechanical role: `Tank`, `DPS`, `Support`, `Ranged`, `Control` | `Archetype` |
| Faction | Visual language + synergy group: `Humans`, `Undead`, `Machines`, `Plants` | `Faction` |
| Energy | The only in-match resource; regenerates; not a currency | `Energy` |
| Shop | Per-player rotating offer of five distinct units during a match; not a store (**Proposed**, D-32) | `Shop` |
| Evolution | In-match branching upgrade of a deployed unit; not account progression | `Evolution` |
| Synergy | Bonus while enough units of one `Faction` (or a defined combo) are alive | `Synergy` |
| PlayerIntention | Client request (purchase, evolve, reposition); a request, never a state change | `PlayerIntention` |
| AuthoritativeServer | The process that owns combat, Energy, shop timers, outcomes | — |
| Stronghold | **Proposed (new):** each player's base at their end of the `BattleLine` | `Stronghold` |
| Cosmetic | Visual item with no gameplay effect | `Cosmetic` |
| Inventory | Account-bound collection of owned cosmetics | `Inventory` |
| Commander | Player-facing name for the player (TBD by brand voice) | `Player` |
| MVPUnitRoster | Launch target of 12 units; 2.0 ships the first 8 first | — |
| Account | **Proposed (P11):** a player identity — one `PlayerName` + one `AccountKey`; holds `Rating` and statistics | `Account` |
| PlayerName | **Proposed (P11):** unique public name chosen at account creation | `PlayerName` |
| AccountKey | **Proposed (P11):** the only credential: `PlayerName-XXXX-XXXX-XXXX-XXXX` | `AccountKey` |
| MatchMode | **Proposed (P12):** `Casual` (no rating change) or `Ranked` (accounts only, rating changes) | `MatchMode` |
| Rating | **Proposed (P12):** an account's ranked skill number (Elo) | `Rating` |
| Leaderboard | **Proposed (P13):** global ranking of accounts by `Rating` | `Leaderboard` |
| StrongholdStyle | **Proposed (P18):** cosmetic look of a `Stronghold`: Stone Keep, Timber Fort, Gatehouse | `StrongholdStyle` |
| StrongholdKind | **Proposed (P17-A, implementing):** the free gameplay type of a `Stronghold` chosen before a match: Treasury, Bastion, Artillery, Command (§10) | `StrongholdKind` |
| StrongholdEvolution | **Proposed (P17-A, implementing):** in-match branching upgrade of a player's own `Stronghold`, paid with `Energy` (§10); not account progression | `StrongholdEvolution` |
| Arcana | **Proposed (P32–P38, extra after P31):** a free pre-match choice that modifies a documented unit attribute | `ArcanaNode` |
| ArcanaPreset | **Proposed (P32–P38):** six bounded ranks chosen before matchmaking and frozen for a match | `ArcanaPreset` |
| RulesetVersion | **Proposed (P35):** compiled version of competitive rules and balance values, recorded with match results | `RulesetVersion` |

Retired legacy names — never reuse for new concepts: `CharacterDefinition`,
`CharacterCatalog`, `CharacterStudio(Window)`, `ProceduralCharacterBuilder`,
`Mesh3DCharacterFactory`, `MaterialProfile`, `BehaviorProfile`,
`CharacterTextures`, `CharacterAssetMode`, `VisualGrammar`, `CharacterInstance`.

## 3. Business rules

Status: **Confirmed** (legacy, unchanged) · **Adapted** (legacy concept,
2.0 wording) · **Proposed** (new for the MVP, needs playtest validation).
Sources: S1 ADR-001 · S2 ADR-002 · S3 infrastructure-overview · S4 legacy
GLOSSARY · S5 legacy unit schema (all under `archive/docs/` or
`archive/content/characters/definitions/`).

| ID | Rule | Status | Src |
|----|------|--------|-----|
| BR-M01 | A match is a live session between exactly two players | Confirmed | S1 |
| BR-M02 | No sub-rounds or preparation phases; shopping and combat overlap | Confirmed | S1 |
| BR-M03 | A disconnected player gets a reconnect window, then forfeits; the match keeps running meanwhile | Adapted | S1, S3 |
| BR-M04 | Each player has a `Stronghold`; destroying the enemy `Stronghold` wins | Proposed | — |
| BR-M05 | Fixed match clock: regulation, then overtime with faster `Energy`; tie after overtime is a draw | Proposed | — |
| BR-M06 | A player may surrender while the match is in countdown, regulation, or overtime; it is a forfeit (BR-M03): the opponent wins and, in ranked, it is a loss (BR-R04) | Proposed | — |
| BR-B01 | Combat resolves on one lane; units never move laterally | Confirmed | S1, S4 |
| BR-B02 | A unit enters the lane only through a validated purchase-and-deploy intention; MVP deploys at the buyer's `Stronghold` | Adapted | S2, S3 |
| BR-B03 | Allied units pass through each other; a unit stops when an enemy is within its range | Proposed | — |
| BR-U01 | Deployed units move and fight automatically | Confirmed | S1 |
| BR-U02 | Every unit has one `Archetype`, one `Faction`, a stat block, and an `Energy` cost | Confirmed | S4, S5 |
| BR-U03 | ~~Every unit has a `SlotCount` of 1 or 2~~ | **Removed — D-32** | — |
| BR-U04 | Damage, deaths, and results are computed only by the authoritative simulation | Confirmed | S1, S2 |
| BR-U05 | Cosmetics never change stats, hitboxes, or behavior | Confirmed | S1 |
| BR-U06 | ~~A player's living units may occupy at most `SLOT_CAP` slots~~ | **Removed — D-32** | — |
| BR-U07 | There is no limit on how many conventional units a player may own; only `Energy` gates purchases | Proposed (D-32) | — |
| BR-U08 | A summon is a temporary unit created by a unit's ability: it costs no `Energy`, is never sold, never evolves, never summons, neither counts toward nor receives `Synergy`, is not part of the army count, and disappears when its lifetime ends | Proposed (D-32) | — |
| BR-U09 | Guard: an enemy unit or `Stronghold` whose attack range reaches a living Rampart must target the nearest such Rampart | Proposed (D-32) | — |
| BR-U10 | A server-protection entity limit, if ever needed, is documented as server protection with measured evidence (ARCHITECTURE), never as an army rule | Proposed (D-32) | — |
| BR-E01 | `Energy` is the only in-match resource, distinct from any currency | Confirmed | S4 |
| BR-E02 | `Energy` regenerates over time under server rules, up to a cap | Confirmed | S2, S4 |
| BR-E03 | Purchases and evolutions exceeding available `Energy` are rejected, never queued or owed | Adapted | S1 |
| BR-S01 | Each player sees exactly five offers, five distinct units at any time | Proposed (D-32; was three) | S1, S4 |
| BR-S02 | Shop rotation timers come from the server match clock, identical for both players | Confirmed | S1, S4 |
| BR-S03 | The shop sells units only, never stats or advantage | Confirmed | S1 |
| BR-S04 | A purchased offer refills immediately; all offers rotate on a shared timer | Proposed | — |
| BR-S05 | Shop randomness is seeded server-side and never revealed to clients | Proposed | — |
| BR-V01 | Deployed units evolve along a branching tree; the tier-1 choice conditions tier 2 | Confirmed | S4 |
| BR-V02 | Evolution is paid with `Energy` in the match, never with out-of-match purchases | Adapted | S1, S4 |
| BR-V03 | Evolution never applies to cosmetics | Confirmed | S1 |
| BR-Y01 | Enough same-`Faction` units alive together grant a bonus | Confirmed | S2, S4 |
| BR-Y02 | Synergy rules are data owned by the simulation, identical for both players | Adapted | S2 |
| BR-A01 | Clients send only `PlayerIntention`s | Confirmed | S1, S3 |
| BR-A02 | The server validates every intention against Energy, shop, evolution, and match state | Confirmed | S2, S3 |
| BR-A03 | Clients may predict for responsiveness and must reconcile on rejection | Confirmed | S1 |
| BR-A04 | Client-reported damage, balances, and results are never trusted | Confirmed | S2, S3 |
| BR-C01 | Monetization is free-to-play with cosmetics only | Confirmed | S1 |
| BR-C02 | Persistent cosmetics are bound to an account `Inventory` | Confirmed | S1 |
| BR-C03 | Store purchases are granted only after server-side receipt validation | Adapted | S1, S2 |
| BR-C04 | `StrongholdStyle`s are free cosmetics; every style has identical gameplay | Proposed | — |
| BR-P01 | An `Account` is a unique `PlayerName` plus an `AccountKey`; names are 3–16 letters, digits or `_`, start with a letter, are unique ignoring case, and never change | Proposed | — |
| BR-P02 | The `AccountKey` is the only credential: shown once at creation, never shown to other players, not recoverable | Proposed | — |
| BR-P03 | One active session per account; a new login takes over the old one, including a running match | Proposed | — |
| BR-P04 | Guests may play practice, casual matches, and private rooms; ranked play needs an account | Proposed | — |
| BR-P05 | A public profile shows name, rating, rank, record, win rate, faction mix, and the last 10 ranked results; no other personal data is stored | Proposed | — |
| BR-R01 | Two queues: `Casual` (guests and accounts; private rooms are casual) and `Ranked` (accounts only) | Proposed | — |
| BR-R02 | Matchmaking pairs the two longest-waiting players of the same queue, regardless of rating | Proposed | — |
| BR-R03 | Every ranked match changes both players' `Rating` from both ratings (Elo, §5); win 1, draw ½, loss 0 | Proposed | — |
| BR-R04 | A forfeit (including staying disconnected past the window) is a ranked loss and a win for the opponent | Proposed | — |
| BR-R05 | New accounts start at 1000; a rating never goes below 100; the first 20 ranked games move faster | Proposed | — |
| BR-R06 | Ratings and results are computed and stored only by the authoritative server | Proposed | — |
| BR-R07 | The `Leaderboard` lists accounts with ≥ 1 ranked match, ordered by rating, then wins, then name | Proposed | — |

## 4. How a match plays (MVP)

1. **Start.** Two players are paired. 3-second countdown; both start with
   the same `Energy` and their own five shop offers.
2. **Buy = deploy.** Tapping an affordable offer sends a `Purchase`
   intention. If valid, the unit spawns in front of the buyer's
   `Stronghold` and the offer refills. Rejections: insufficient `Energy`,
   stale offer, match not running. There is no army cap (BR-U07).
3. **Automatic combat.** Units walk toward the enemy `Stronghold`. A unit
   stops when its target is in range: the nearest enemy ahead (unit or
   `Stronghold`; ties broken by lowest unit id). It attacks on its
   cooldown. `Stronghold`s shoot the nearest enemy in range.
4. **Roles.** `Tank`: high HP, short range. `DPS`: high damage, fragile.
   `Ranged`: long range. `Support`: heals the lowest-HP% ally in range
   instead of attacking. `Control`: hits apply a status — *slow* (move
   and attack speed reduced) or *root* (cannot move or attack). Statuses
   do not stack; a new one replaces the old if stronger, else refreshes.
   *Splash* damages every enemy within a radius of the primary target.
5. **Evolve.** Tapping one of your living units opens its evolution
   choices. Tier 1 offers two branches; tier 2 offers the single upgrade
   that follows the chosen branch. Evolution is instant, costs `Energy`,
   and keeps the unit's current HP percentage.
6. **Synergy.** Each faction has bonuses at 2 and 4 living units of that
   faction (every conventional unit counts as one; summons do not count). Bonuses apply to that
   faction's units only, recomputed every tick, preserving HP percentage.
7. **End.** Destroying the enemy `Stronghold` wins immediately. When
   regulation ends, the higher `Stronghold` HP wins; if tied, overtime
   starts with doubled `Energy` regeneration. A tie after overtime is a
   draw. A player who stays disconnected past the reconnect window, or
   who surrenders (two taps in the HUD), forfeits. The result screen
   offers **Play again**.

## 5. MVP starting values (all **new assumptions**, tune via playtests)

Bot-harness balance pass of 2026-10-28 (P7) is applied below; human
playtests decide the final values (decision D-14).

**P16-C balance-lab pass, 2026-10-29 (Proposed, D-33).** Eight numbers
changed on lab evidence confirmed on held-out seeds
(`docs/media/p16c/confirm.txt`): Evolution tier 1 cost 3 → 2, Stronghold
attack 65 → 53, Shieldbearer cost 3 → 4, Hexer damage 30 → 29, Sawbot
cost 3 → 4 and HP 270 → 231, Siege Walker speed 0.6 → 0.66, Rampart cost
5 → 6. They narrow the faction spread and Evolution's cost gap; they do
not remove banked-wave dominance or heavy spam (P16-C report). The
owner's playtest decides.

Distances in tiles, times in seconds. The simulation stores them as
integers (see ARCHITECTURE.md §4).

| Constant | Value | | Constant | Value |
|----------|-------|-|----------|-------|
| BattleLine length (Stronghold to Stronghold) | 16 | | Countdown | 3 |
| Regulation | 180 | | Overtime | 60 |
| Energy start / cap | 5 / 10 | | Energy regen | 1 per ~1.76 s (17 sub-energy/tick; overtime 34) |
| Shop offers / full rotation | 5 distinct / every 10 (**Proposed**) | | Army cap | none (BR-U07) |
| Stronghold HP | 4500 | | Stronghold attack | 53 dmg / 1.0 s, range 6 |
| Evolution cost tier 1 / tier 2 | 2 / 4 | | Reconnect window | 30 |

**Roster (10 units + 1 summon, working names).** Every archetype appears.
Bone Brute, Siege Walker, and Rampart are drawn with the large body plan
(visual only since D-32). Nester, Rampart, and the Beetling are **Proposed**.

| Unit | Faction | Archetype | Cost | HP | Dmg | Every (s) | Range | Speed | Special |
|------|---------|-----------|------|----|-----|-----------|-------|-------|---------|
| Shieldbearer | Humans | Tank | 4 | 650 | 30 | 1.2 | 0.8 | 0.8 | — |
| Archer | Humans | Ranged | 3 | 220 | 45 | 1.0 | 4.5 | 1.0 | — |
| Bone Brute | Undead | Tank | 4 | 1300 | 75 | 1.5 | 1.0 | 0.6 | — |
| Hexer | Undead | Control | 4 | 300 | 29 | 1.4 | 3.5 | 1.0 | slow 40% for 2 s |
| Sawbot | Machines | DPS | 4 | 231 | 55 | 1.05 | 0.8 | 1.3 | — |
| Siege Walker | Machines | Ranged | 5 | 700 | 85 | 2.5 | 6.0 | 0.66 | splash 1.5 |
| Bloomkeeper | Plants | Support | 3 | 280 | heal 40 | 1.5 | 3.0 | 0.9 | heals instead of attacking |
| Rootcaller | Plants | Control | 4 | 300 | 20 | 1.6 | 3.0 | 0.9 | root 0.8 s |
| Nester | Plants | Support | 4 | 300 | 15 | 1.5 | 2.5 | 0.8 | Hatch: every 4.0 s a Beetling; ≤ 2 alive per Nester, ≤ 6 per player |
| Rampart | Machines | Tank | 6 | 1500 | 35 | 1.5 | 0.8 | 0.5 | Guard (BR-U09) |
| *Beetling (summon)* | Plants | DPS | — | 90 | 18 | 0.8 | 0.6 | 1.4 | lifetime 10 s; inherits the Nester's tier and branch at hatch |

**Display names (Proposed, ART-DIRECTION §5):** `Sawbot` is shown as
*Sawknight* and `SiegeWalker` as *Ogre Archer*; code ids and stats are
unchanged.

**Evolution trees** (`T1 → T2` per branch; modifiers stack on the base).

| Unit | Branch A | Branch B |
|------|----------|----------|
| Shieldbearer | Bulwark +50% HP → Fortress +50% HP, hits slow 30% 1.5 s | Vanguard +40% dmg, +20% speed → Champion +40% dmg, splash 1.0 |
| Archer | Longbow +1.5 range, +20% dmg → Marksman +60% dmg | Volley +40% attack speed → Arrow Rain splash 1.0 |
| Bone Brute | Ossified +50% HP → Bone Wall +50% HP, hits slow 30% 1.5 s | Butcher +50% dmg → Reaper +30% dmg, splash 1.2 |
| Hexer | Withering slow becomes 60% → Doom +60% dmg | Plague splash 1.0 → Pestilence splash 1.5, +40% dmg |
| Sawbot | Overclock +40% attack speed → Shredder +40% attack speed, +30% speed | Plating +60% HP → Juggernaut +60% HP, splash 0.8 |
| Siege Walker | Longshot +2 range → Artillery +50% dmg | Shrapnel splash +1.0 → Concussion hits root 0.8 s |
| Bloomkeeper | Blossom +50% heal → Grove heal splash 1.5 | Bramble +50% HP, gains 25 dmg attack → Thornwarden hits root 0.6 s |
| Rootcaller | Deep Roots root +0.6 s → Strangle +80% dmg | Spores splash 1.0 → Overgrowth +1 range, root +0.4 s |
| Nester | Brood ≤ 3 alive per Nester → Hive hatch every 3.0 s | Venom Beetling hits slow 30% 1.0 s → Blight Beetlings +50% HP, +50% dmg |
| Rampart | Bastion +50% HP → Citadel +50% HP, hits slow 30% 1.5 s | Spiked +60% dmg → Siegebreaker +40% dmg, splash 1.0 |

**Synergies** (living units of the faction: 2 / 4).

| Faction | Bonus to that faction's units |
|---------|-------------------------------|
| Humans | +20% / +40% max HP |
| Undead | +20% / +40% attack speed |
| Machines | +5% / +20% damage |
| Plants | regenerate 0.75% / 2% max HP per second |

**Ranked rating (Proposed, P12; Elo).** Expected score
`E = 1 / (1 + 10^((R_opponent − R_own) / 400))`; change
`round(K × (S − E))` with S = 1 / ½ / 0; a win is at least +1 and a loss at
most −1. Each player uses their own K.

| Constant | Value | | Constant | Value |
|----------|-------|-|----------|-------|
| Start rating | 1000 | | Rating floor | 100 |
| K, first 20 ranked games | 40 | | K afterwards | 24 |

## 6. Is it fun? (measured, not claimed)

Collected from bot-vs-bot runs (balance harness), match records, and
human playtests. Targets are starting hypotheses.

| Quality | Measure | Target |
|---------|---------|--------|
| Match length | Median duration | 2.5–4 min |
| Decisive play | Matches decided by Stronghold kill / overtime / draw | ≥ 60% / ≤ 30% / ≤ 2% |
| Decision frequency | Intentions per player per match | ≥ 25 (one every 4–7 s) |
| Strategic variety | Win rate of any faction-majority army (harness + humans) | 45–55% |
| Roster health | Purchase share of each unit | ≥ 5% |
| Counterplay | Every unit has a documented counter in the roster | 100% |
| Comebacks | Wins by the player behind in Stronghold HP at 2:00 | ≥ 20% |
| Readability | Testers can explain why they lost | ≥ 4 of 5 testers |
| Replayability | Testers pressing Play again after a match | ≥ 50% |

### Balance lab targets (**Proposed**, P16-C, D-33)

Measured by `tbg-balance gate` over seed pairs (both seat orders, same
participants), 95 % cluster-bootstrap intervals, against a pool of
seeded policies that see only their own `MatchView`: `bot` (the shipped
bot), `evolver`, `saver`, `faction-<f>` for every faction (the *strategic*
styles), the probes `heavy` and `cheap` (P16-B spam) and `favor-<unit>`
for every shop unit (the bot, but always buying that unit). Non-bot
policies decide every 5 views (500 ms). §6 rows above are computed over
games between strategic styles. Bots are not humans: a passing gate is
necessary, never sufficient; the owner's playtest decides.

| Row | Target | Required for release |
|-----|--------|----------------------|
| Seat A score, `bot` vs `bot` | 48.5–51.5 % | yes |
| `heavy` vs `bot`, `cheap` vs `bot` | ≤ 55 % each | yes |
| Strongest strategic style, average against the others | ≤ 60 % | — |
| Each `favor-<unit>` vs `bot` | median of all favor rows ± 10 pp | — |
| Energy-equal duels: base forms averaging ≥ 70 % against the other base forms at every budget (20/40/60 Energy) | none | yes |
| Duels: base forms averaging ≤ 30 % everywhere (Support exempt) | none | — |
| Duels: forms that win on average and that nothing beats ≥ 60 % | none | — |
| Duels: Evolved forms losing to their own base form at every budget | ≤ 25 % of forms | — |
| Duels: Evolution branches never better than their sibling | none | — |
| Nash equilibrium of the full pool: support / largest weight | ≥ 3 policies / ≤ 50 % | yes |

**Role invariants (Proposed).** Searched rulesets keep: base range ≤
Stronghold range; cost between 1 Energy and the Energy cap; interval ≥
the minimum; in a faction with a Tank, a Tank has the most HP per Energy;
in a faction with a Ranged unit, a Ranged unit has the longest range; a
zero stays zero (no new ability). Untuned by the lab: Synergy thresholds,
Hatch limits, slow/root effects, and every structural constant.

## 7. Deferred (rules kept, not in the MVP)

- `Reposition` intention: legacy names it but defines no semantics; with
  buy-to-deploy and automatic movement nothing is repositionable yet.
- Buying into a bench and deploying later (MVP merges buy and deploy).
- Shop reroll, offer weighting, duplicate rules.
- Cross-faction synergy combos (allowed by BR-Y01, none defined).
- Remaining 4 units of the 12-unit `MVPUnitRoster`.
- `Inventory`, `Cosmetic` store, receipt validation (BR-C01–C03 stay
  binding: nothing may sell power). Accounts and ranking are planned in
  P11–P13.
- Rematch, spectating, replays, emotes; rating-based matchmaking, seasons,
  and rating decay (revisit with enough players, D-18).

## 8. Retired technology decisions (game rules kept)

| Retired | Replaced by |
|---------|-------------|
| Unity C# client, native app stores | Rust/Bevy browser client (WASM/WebGL2) |
| Nakama + TypeScript match module | Rust authoritative server running `tbg-core` |
| PostgreSQL via Nakama | SQLite for MVP match records |
| Per-character MB-Lab/Mixamo rigging (ADR-003–006; ~8% auto pass rate, ADR-007) | Code-built rigid-part figurines with a shared animation library |
| StoreKit / Play Billing IAP | Deferred; cosmetics-only principle unchanged |

## 9. Arcanas extra — Proposed values, active in every mode (D-40)

The owner moved this extension ahead of P31 (D-40, 2026-10-29): Arcanas
are live in Practice, Casual, Ranked, and private rooms with the values
below, which stay **Proposed** until playtests. Summons (Beetlings)
receive no Arcana bonus, like Synergy (BR-U08). Evidence so far: every
one of the 141 complete presets against the default, bot policy, 512
paired seeds each, scores 46.5–54.9 % and no 95 % interval leaves
45–55 % (`docs/media/arcanas/presets-vs-default.txt`); the full
P34 cross-policy matrix and the P38 human gates remain open.

| ID | Proposed rule |
|----|---------------|
| BR-AR01 | Every player, including a new guest, has all six points and all options immediately; payments, account age, and playtime never grant power |
| BR-AR02 | A complete preset spends exactly 6 points; each of 6 nodes has rank 0–2, costs 1 point per rank, and has no prerequisites; each two-node tree therefore holds at most 4 points; there are no supremes or unlock levels |
| BR-AR03 | Eligibility uses the unit's base `Archetype`, remains unchanged by `Evolution`, and grants no new behavior or missing attribute |
| BR-AR04 | Arcana percentages add to existing percentages on the same base attribute, use wide integer intermediates, and truncate once; preserve current HP percentage when max HP changes |
| BR-AR05 | Preset editing is allowed only while idle; joining either queue or creating/joining a room freezes selection until cancellation or match end; reconnect and account takeover keep the match's original preset |
| BR-AR06 | The server validates ranks, budget, schema, ruleset, and session state; clients send selections, never final bonuses or a claimed seat |
| BR-AR07 | Record both applied presets, their schema, and the RulesetVersion with every result; later tuning never rewrites historical outcomes or Rating |
| BR-AR08 | Provide one active preset per account, recovered across devices, and local storage for guests; a complete default requires no setup; account ownership never changes available power |
| BR-AR09 | Casual and Ranked use identical released Arcana rules; existing Elo, FIFO pairing, account identity, Energy, Shop randomness, Evolution costs, and Synergy thresholds do not change |
| BR-AR10 | The first version changes unit max HP, normal damage, and Bloomkeeper healing only; no Stronghold, cadence, movement, range, slow/root, regeneration-rate, or splash-radius bonuses |

**Node order is a serialization contract**, not alphabetical order.
Names below are English UI names. `DPS` is `Archetype::Dps` in code.

| Index | Tree / node | Base Archetypes | Per rank | Rank-2 maximum |
|-------|-------------|-----------------|----------|----------------|
| 0 | War / Guard | Tank, DPS | +4% base max HP | +8% |
| 1 | War / Assault | Tank, DPS | +3% base damage | +6% |
| 2 | Precision / Piercing | Ranged | +3% base damage | +6% |
| 3 | Precision / Endurance | Ranged | +4% base max HP | +8% |
| 4 | Vitality / Resilience | Support, Control | +4% base max HP | +8% |
| 5 | Vitality / Renewal | Support with an existing heal | +5% base direct/splash heal | +10% |

The candidate default is `[2, 0, 2, 0, 2, 0]`. There are 141 complete
rank vectors. Zero/partial presets are diagnostic or editor states, not
valid online selections. Vitality does not raise Plants regeneration's
percentage; a larger max HP can still change its integer healing amount.
Bloomkeeper's attacking forms keep their healing priority and eligibility.
Zero damage/healing stays zero. Splash inherits the modified damage or
heal amount; on-hit status still affects the primary target only.

For each affected attribute, add percentages by source before scaling:

```text
damage = floor((base_damage + Evolution_flat_damage)
               * (10000 + Evolution_bp + Synergy_bp + Arcana_bp) / 10000)
max_hp = floor(base_hp * (10000 + Evolution_bp + Synergy_bp + Arcana_bp) / 10000)
heal = floor(base_heal * (10000 + Evolution_heal_bp + Arcana_heal_bp) / 10000)
```

**Acceptance hypotheses, not claims of balance.** Against other complete
presets, investigate aggregate scores above 55% or individual matchups
above 65%; report neutral controls separately. Require at least three
competitive, non-dominated presets and a default within 3 percentage
points of the best generalist reference. Use held-out paired seeds,
95% confidence intervals, and the existing §6 fun targets. An unresolved
counterless advantage blocks release; a 50% aggregate alone proves nothing.
Human validation needs at least 8 participants and 24 completed matches;
at least 80% must explain their preset and a relevant reason for defeat.

**Conditional combat proposal, not approved or active.** P32 must first
reproduce root lock and resolve the documented durations. If needed, test
a maximum continuous root episode of 32 ticks (1.6 s), including refreshes,
followed by 8 root-immune ticks (0.4 s). This changes the existing refresh
rule and needs an explicit owner decision backed by measurements. A
refresh must never postpone immunity indefinitely. No root bonus is added.

**Deferred alternatives.** Five deep trees, ten points, supremes, Fortress,
Domination, haste, mobility, and range remain outside this extra. If
Stronghold max HP ever varies, first propose fixed per-match maxima and
compare remaining ratios with `i64(hp_a) * i64(max_b)` versus
`i64(hp_b) * i64(max_a)`, including full-health ties and healing cases.
Do not implement that unused subsystem in P32–P38. Reopen progression only
if the small system fails the strategic-choice/playtest gates.

## 10. Strategic Strongholds — Proposed, implementing (P17-A, D-41)

In implementation (P17-A). Every value below is still Proposed. Every value is a balance hypothesis; P17-A step 6
validates them in the lab and the owner approves them (O-2) before any
release. Plan, evidence, and rationale: `docs/phases/P17A-strategic-strongholds.md`.
Canonical tower: 4 500 max HP, 53 damage, every 20 ticks, range 6 tiles;
kinds and forms are basis points of it plus small absolute additions.
A kind is gameplay; `StrongholdStyle` (D-23, archived) stays cosmetic.

### 10.1 Kinds (tier 0)

| Kind | HP bp → HP | Damage bp → dmg | Passive |
|---|---|---|---|
| Treasury | −700 → 4 185 | −800 → 48 | **Tithe:** +1 sub-energy per tick (17 → 18, +5.9 % income; overtime +2) |
| Bastion | +1 500 → 5 175 | −1 500 → 45 | — (resistance is the passive) |
| Artillery | −1 100 → 4 005 | +2 300 → 65 | — (firepower is the passive) |
| Command | −400 → 4 320 | −800 → 48 | **Command aura:** own conventional units within 7 tiles of their Stronghold deal +6 % damage |

`Classic` (the canonical tower, no tree) exists only for tests and the
balance lab. **Default kind:** Bastion.

### 10.2 Evolution trees (tier 1 costs 3 Energy, tier 2 costs 4 Energy)

Additive on the kind's base, same convention as unit forms.

| Kind | Branch | Tier 1 | Tier 2 |
|---|---|---|---|
| Treasury | A **Armored Vault** | Reinforced Vault: HP +1 200 bp (4 725) | Grand Vault: HP +1 200 bp more (5 265) |
| Treasury | B **Royal Mint** | Minting: Tithe +1 (19/tick) | Royal Mint: Tithe +1 more (20/tick, +17.6 %) |
| Bastion | A **Fortress** | Reinforced Walls: HP +1 500 bp (5 850) | Imperial Fortress: HP +1 500 bp more (6 525) |
| Bastion | B **Sentinel** | Watchtower: range +1 000 (7 tiles) | Royal Sentinel: damage +1 500 bp (53) |
| Artillery | A **Heavy Cannon** | Heavy Projectiles: damage +2 000 bp (75) | Grand Cannon: damage +2 000 bp more (86) **and splash 1.0 tile** |
| Artillery | B **Rapid Fire** | Fast Reload: interval 20 → 17 ticks | Advanced Mechanism: interval 17 → 14 ticks |
| Command | A **War Banner** | War Cry: aura +9 % | Supreme Command: aura +12 % |
| Command | B **Forward Banner** | Forward Post: aura radius 9 tiles | High Command: aura radius 11 tiles |

### 10.3 Rules (BR-SK01–BR-SK12)

| ID | Rule |
|---|---|
| BR-SK01 | Every player owns all four kinds for free. A preference is chosen while idle, validated by the server, and **frozen when the player commits to a match**: quick, ranked, room create/join, quick challenge and rematch (P39), and practice. Reconnects and account takeover keep the frozen kind. |
| BR-SK02 | A kind is a set of bp and small additions on the canonical tower; `Classic` is never selectable online. |
| BR-SK03 | Treasury Tithe adds sub-energy per tick to its owner's regen while the match runs (doubled in overtime). Income above the Energy cap is lost. No kill bounty exists. |
| BR-SK04 | Command aura: an own **conventional** unit (never a summon) whose `|x − stronghold_x(seat)|` ≤ radius adds the aura bp to its damage bp, additive with Evolution, Synergy, and Arcana bp, truncated once. Damage only; never max HP or healing. Evaluated where unit stats are computed, so it applies once per hit by construction. |
| BR-SK05 | `StrongholdEvolution`: tier 0 → choose branch A or B (tier 1) → the same branch (tier 2). Costs 3 then 4 Energy. Instant, permanent, never sold, undone, or switched; no out-of-match progression. |
| BR-SK06 | The intention carries only the branch; the seat comes from the connection, so a player can only evolve their own Stronghold. Validation order: not live → `NotRunning`; `Classic` → `NotEvolvable`; tier 2 → `MaxTier`; wrong branch → `WrongBranch`; Energy → `NotEnoughEnergy`. A refusal changes nothing but `last_seq` (as today). |
| BR-SK07 | When max HP changes, current HP keeps its ratio: `hp' = floor(hp × max' / max)`, at least 1 while alive (the unit rule, GAME-DESIGN §4). |
| BR-SK08 | When regulation (or overtime) ends, the higher **remaining HP ratio** wins: compare `i64(hp_A) × i64(max_B)` with `i64(hp_B) × i64(max_A)`. Equal ratios → overtime (or draw after overtime). Together with BR-SK07, a last-second HP evolution cannot change the result. |
| BR-SK09 | An evolution never resets a running cooldown; new damage, interval, range, and splash apply from the next shot. |
| BR-SK10 | Both kinds, tiers, branches, and max HP are public from `MatchStart` and in every view. |
| BR-SK11 | Arcanas and Synergy never modify a Stronghold (BR-AR10 unchanged). Guard (BR-U09) binds every kind: Artillery still shoots a Rampart in range first. |
| BR-SK12 | A kind is gameplay; `StrongholdStyle` (D-23, archived) and any future skin is cosmetic and may never hide or alter the kind- and branch-defining components or the tier markers (§5.1). |

### 10.4 Balance gates (lab, confirmation seeds; `required` rows block the owner's value approval)

| ID | Row | Target | |
|---|---|---|---|
| G1 | Each kind vs the field (opponent kinds equally weighted), `bot` | 45–55 % | required |
| G2 | Any kind vs any single kind | ≤ 60 % | required |
| G3 | Each branch: T2 vs sibling T2 within 40–60 %, and better in ≥ 1 matchup | both branches of every kind | required |
| G4 | Never-evolving vs the best `Fortify` timing, same kind | ≥ 40 % | required |
| G5 | Best T1 timing | not the earliest for every kind and matchup | tracked |
| G6 | Royal Mint net Energy > 0 | in 30–70 % of matches | required |
| G7 | Median duration / time-up / draws | ±15 s of the step-2 baseline / ≤ 15 % / ≤ 2 % | required |
| G8 | Nash over E8 | ≥ 3 kinds in support, largest kind ≤ 50 % | required |
| G9 | Command aura extra damage at tier 0 | ≥ 2 % of own unit damage | tracked |
