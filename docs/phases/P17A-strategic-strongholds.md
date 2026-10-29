# P17-A — Strategic Strongholds: four kinds, eight Evolution paths, 3D identity

**Depends on:** `main` at `fb47717` or later (P16-C balance lab, D-40 Arcanas
live, protocol v8, DB schema v4). Read the coordination notes below first.
**Branch:** `phase/p17a-strategic-strongholds` (planning commit on top of
`fb47717`; rebase on the newest `main` before step 3).
**Owner decisions:** D-41 (this design); checkpoints O-1 (names, default
kind) after step 1, O-2 (values) after step 6, O-3 (look) after step 8,
O-4 (playtest) in step 10.
**Difficulty:** high. Steps 3, 6, and 8 need care; everything else follows
existing patterns (unit Evolution, Arcanas selection, code-built art).

## Goal

1. Four free, selectable `StrongholdKind`s — **Treasury** (economy),
   **Bastion** (resistance), **Artillery** (firepower), **Command** (troop
   support) — chosen before a match and frozen for it in every mode.
2. A `StrongholdEvolution` tree per kind: tier 0 → branch A or B (tier 1)
   → the same branch's tier 2. Eight paths, sixteen evolution steps, paid
   with `Energy` during the match, competing with buying and evolving units.
3. A fair end-of-match rule when the two Strongholds have different max HP.
4. Twenty readable 3D states (4 bases × [base + 4 forms]) built from four
   modular kits in the existing code-built art pipeline.
5. Lab evidence that no kind, branch, or timing is mandatory.

Everything gameplay-related here is **Proposed** until O-2 and O-4.

## Coordination with parallel work (read before step 1)

| Branch (unmerged at planning time) | Overlap | Rule for this phase |
|---|---|---|
| `phase/p16f-strategic-expansion` / `pr/p16d-p39-main` (P16-F3/F4, D-37) | Planned four kinds (Treasury, Redoubt, Ballista, Banner) with one **shared** Walls/Arms tree | **Superseded for Strongholds by D-41** (kind-exclusive trees, the owner's names and costs). Reuse its sound technical choices: per-seat Stronghold, `scale_hp`, aura at hit resolution, kinds as bp of the canonical tower. If P16-F docs land first, mark P16-F3/F4 "superseded by P17-A" in the same commit as step 1. |
| P16-F1 (D-36 Siege/Collapse) | Replaces the time-up decision | Independent. BR-SK08 (ratio comparison) is correct with or without Collapse, because Collapse is a percentage of each tower's own max HP. |
| P16-F1 (D-35 BR-E09: "no kind touches base regen") | Conflicts with the Treasury Tithe (BR-SK03) | D-41 wins for Stronghold kinds; record it in DECISIONS if D-35 lands. |
| `phase/p39-quick-challenge` (protocol v8 on its branch, D-39) | Quick challenge by link and rematch must freeze the Stronghold too | Whichever lands second takes the **next unused** `PROTOCOL_VERSION`. Every pairing path, including challenge and rematch, freezes the kind through the same `pair()` copy as Arcanas (BR-SK01). |
| P16-D value model | May re-price units | Re-run step 2's baseline on the newest `main`; tower values are bp of the canonical tower, so they survive re-pricing. |

Decision and rule IDs avoid collisions: D-41, BR-SK01–BR-SK12. GAME-DESIGN
gets a new §10; if another branch already uses §10, take the next free
section number and update every reference here in one commit.

## 1. Diagnosis (HEAD `fb47717`)

**Simulation (`tbg-core`).** The Stronghold has no struct and no kind:
`PlayerState.stronghold_hp: i32` and `stronghold_cooldown: u16`; max HP is
`Ruleset.stronghold_hp` (4 500) everywhere. `combat::stronghold_fire`
targets the nearest enemy unit in range, a Rampart first (BR-U09), deals
`stronghold_damage` (53, P16-C Proposed) every `stronghold_interval` (20
ticks) at `stronghold_range` (6 000), with no windup and no splash.
`sim::advance_phase` decides time-up by **absolute** HP. Unit Evolution
(`intent.rs::evolve`, `Rejection::{MaxTier, WrongBranch, NotEnoughEnergy,
NotEvolvable}`, `Event::Evolved`, `refresh_max_hp` keeping the HP ratio) is
the pattern to mirror. `Death` events carry no cause. Regen is one
`Ruleset` value for both seats. Arcanas (D-40) never touch Strongholds
(BR-AR10).

**Balance lab (`tbg-balance`).** Rulesets as data with knobs registered by
exhaustive destructuring (C5), paired seat-swapped seeds, policies,
duels, gate, Nash, search, `arcana` command. Strongholds are not a
participant attribute yet.

**Server.** The Arcanas pattern is exactly what selection needs:
idle-only validated `SetArcanas`, frozen in `pair()`, `MatchStart` carries
both presets, accounts persist (schema v4), match/ranked rows record what
was applied, replays carry presets (C4 proves server = headless).

**Client art.** `arena/towers.rs` builds one code-made tower (`Lathe`,
`Cyl`, `Box`, `Ring` parts from `art/mesh.rs`, palette colors, merged by
`arena::painted` into vertex-colored meshes) in three pieces (base, middle,
crown) that hide at ≤ 33 % and ≤ 66 % HP. HUD, battle HUD, and tower
damage states divide by the constant `STRONGHOLD_HP`. ART-DIRECTION §6
(archived P18 styles) sets ≤ 4 000 triangles per Stronghold style.

**Measured on current rules** (scratch probe, 4 000 bot-vs-bot matches,
default Arcanas, release; step 2 re-measures with the lab):

| Measure | Value | Consequence |
|---|---|---|
| Median match / time-up share | 116 s / 6.4 % | Max-HP differences reach the time-up rule in ~1 match in 16; 30 of 257 time-ups were within 10 % HP |
| Enemy conventional kills per seat | 11.9 per match | The owner's kill bounty (0.15 Energy, ≤ 0.6 per 10 s) pays **1.77 Energy per match** (≈ 2.7 % of income); the cap binds in 3.5 % of windows. A 0.25 Royal Mint would return ≈ 2.9 Energy for 7 Energy of evolutions: never pays back. **Rejected → Tithe (BR-SK03).** |
| Seat-ticks at the Energy cap (bots) | 0.0 % | Extra income is spent, not wasted (humans who bank will waste it; that is a fair cost) |
| Own units' attack output within 4 / 6 / 7 / 9 / 11 tiles of their own Stronghold | 16 / 33 / 42 / 58 / 72 % | A 4-tile +5 % aura is worth ≈ +0.8 % damage: invisible. **Radius 7/9/11 and +6/9/12 % (BR-SK04).** |
| Stronghold shots / kills per seat | 29.9 shots, 2.0 kills per match | Tower damage tiers move ~30 shots; Artillery identity must survive overkill (tier-2 splash, below) |
| First enemy unit within 6 tiles | median 37 s | Range (+1 tile) matters from the first push onward |

## 2. Design rationale (the contract is GAME-DESIGN §10)

Rules BR-SK01–BR-SK12, the kind and tree values, the default kind, and the
balance gates live **only** in GAME-DESIGN §10 (Proposed, planned). This
section explains them.

Canonical tower: H = 4 500 max HP, D = 53 damage, interval 20 ticks,
range 6 000. Kinds and forms are **basis points of the canonical tower**
plus small absolute additions, so later re-pricing keeps their shape.

These reproduce the owner's table as percentages of the old 4 500/65
reference (4 200/60, 5 200/55, 4 000/80, 4 300/60). Raw tower power (HP ×
damage, canon = 1.00): Treasury 0.86, Bastion 0.98, Artillery 1.09,
Command 0.88 — the utility kinds pay for their passives; the lab decides.
`Classic` (canon tower, no tree) exists only for tests and the lab.

**Why these and not the prompt's first values** (evidence in §1):
Royal Mint is a regen bonus (payback: tier 1 = 3 Energy at +1 Energy/30 s
→ 90 s; tier 2 = 4 Energy → 120 s, so it pays only in matches that last,
which is the "depends on the game" property the owner asked for); the
Command radius and bonus are raised until the aura covers 42–72 % of
own-unit output; Grand Cannon gains splash because pure +20 % gives Heavy
Cannon less DPS than Rapid Fire (86/s vs 93/s) with no niche — with
splash it is the anti-swarm branch, Rapid Fire the anti-single-target
branch. The lab also runs Grand Cannon without splash (variant ruleset) and
keeps splash only if it is needed (gate G3).

**Payback comparison** (3 Energy also buys an Archer or a Bloomkeeper; 4
Energy a Shieldbearer, Sawbot, Hexer, Rootcaller, Bone Brute, or Nester):

| Evolution (cost) | What it buys | Unit with similar Energy |
|---|---|---|
| Fortress T1 (3) | +675 HP on the win condition, permanent | Shieldbearer (4): 650 HP that also blocks and fights, but can die |
| Royal Mint T1 (3) | +1 Energy / 30 s for the rest of the match | Pays back in 90 s; worthless if the match ends sooner |
| Heavy T1 (3) | +10 damage per shot (~+300 over a median match) | Archer (3): 45 damage/s while alive |
| Rapid T1 (3) | +18 % tower DPS | — |
| War Cry T1 (3) | +3 % damage on ~42 % of own output | — |

**Default kind** for a new player or guest: **Bastion** (simplest to
understand, forgiving). Owner may change it at O-1.

**Name collisions to settle at O-1** (default proposed): unit forms reuse
three of these names — Rampart A1 "Bastion" → **Barbican**, Siege Walker
A2 "Artillery" → **Bombard**, Shieldbearer A2 "Fortress" → **Aegis**.
Display strings only; `content.rs` names change, codes and wire do not.

## 3. Architecture

### 3.1 Core data (all integers, no strings in state, no allocation per tick)

- `types.rs`: `enum StrongholdKind { Classic, Treasury, Bastion, Artillery,
  Command }` — order is a serialization contract;
  `pub const SELECTABLE_KINDS: [StrongholdKind; 4]`.
- `content.rs`: `KindDef { name, hp_bp, dmg_bp, tithe, aura_bp, aura_range,
  forms: [StrongholdForm; 4] }` (`[A1, A2, B1, B2]`, like units) and
  `StrongholdForm { name, hp_bp, dmg_bp, range_add, interval: u16 /* 0 = keep */,
  splash_add, tithe_add, aura_bp_add, aura_range_add }` with a `const fn
  sform(name)` zero default; `KINDS: [KindDef; 5]`;
  `STRONGHOLD_EVOLVE_COST: [u32; 2] = [1_800, 2_400]`.
- `ruleset.rs`: `kinds: [KindDef; 5]`, `stronghold_evolve_cost: [u32; 2]`;
  `Ruleset::stronghold_stats(kind, tier, branch) -> StrongholdStats {
  max_hp, damage, interval, range, splash, tithe, aura_bp, aura_range }`
  (pure; same form-summing code shape as `stats_with`). Knobs: register
  every new field in `tbg-balance/src/knobs.rs` (C5 forces it at compile
  time); bp ±1 000 step 100, tithe 0–3, aura bp step 100, radius step 500,
  interval ±3 ticks, costs ±1 Energy.
- `state.rs`: `PlayerState.stronghold: StrongholdState { kind, tier: u8,
  branch: u8, max_hp: i32 }`; `stronghold_hp` and `stronghold_cooldown`
  stay. One helper `scale_hp(hp, old_max, new_max) -> i32` (i64, ≥ 1 if
  hp ≥ 1) used by `refresh_max_hp` and by Stronghold evolution.
- `Loadout { arcanas: ArcanaPreset, stronghold: StrongholdKind }`;
  `MatchState::with_loadouts(seed, [Loadout; 2])` replaces
  `with_arcanas` (keep `with_arcanas` as a thin wrapper only if other
  branches still call it); `MatchState::new(seed)` stays neutral (Classic,
  neutral Arcanas). `lab(seed, rules, loadouts)` for the balance lab.
- Tick order unchanged. `regen_energy` adds the seat's Tithe;
  `stronghold_fire` reads the seat's stats (damage, interval, range, splash
  through the existing `hits.rs` splash routine with the Stronghold as
  attacker); `stats_of` adds the Command aura bp to **damage** using
  `u.x`; `advance_phase` uses BR-SK08.
- `intent.rs`: append `PlayerIntention::EvolveStronghold { branch: u8 }`;
  reuse `Rejection` variants (BR-SK06). Append `Event::StrongholdEvolved {
  seat, tier, branch }`.
- `view.rs`: append `strongholds: [StrongholdView; 2]` (`kind, tier, branch,
  max_hp`) — about 10 bytes per view, measured in step 7.
- `bot.rs`: the shipped bot evolves its Stronghold when it is not Classic,
  its army ≥ 4, and Energy ≥ cost + 2 Energy (branch by its RNG at tier 0,
  same branch at tier 1). Practice and the lab both use this.

### 3.2 Protocol and server (next unused `PROTOCOL_VERSION`)

- Append `ClientMsg::SetStronghold { kind: StrongholdKind }`,
  `ServerMsg::StrongholdSelected { kind }`, `ServerMsg::StrongholdRejected {
  reason: StrongholdRejection { BadKind, NotIdle } }`; `MatchStart` gains
  `strongholds: [StrongholdKind; 2]`. Decoding stays bounded (1 KiB), never
  panics; `Classic` is `BadKind`.
- Lobby: `Session.stronghold` (default Bastion); `lobby/stronghold.rs`
  mirrors `lobby/arcanas.rs` (idle only); `pair()` copies `Loadout`s into
  `Player`; `match_task` builds `with_loadouts`; `MatchStart` (every
  attach) sends both kinds; `Replay` records `loadouts`.
- Store (next unused schema version): `accounts.stronghold INTEGER`
  (validated on read, NULL = default); `matches` and `ranked_matches` gain
  `a_stronghold`, `b_stronghold` as 3-byte BLOBs `[kind, final tier, final
  branch]`. The account's saved kind loads after login with its Arcanas
  (one store command returning both).
- `tbg-bots` / `botclient`: handle the new messages; `--stronghold KIND`
  option for load tests.

### 3.3 Client

- `config.rs`: `tbg.stronghold` in localStorage (`load_stronghold`,
  `save_stronghold`); `NetLink::send_request` sends `SetStronghold` with
  `SetArcanas` before every mode request; `StrongholdSelected` updates
  storage (account sync).
- `local.rs`: practice uses the player's kind; the bot's kind is drawn from
  `SELECTABLE_KINDS` with the match seed.
- HUD/battle HUD/towers read `max_hp` from the view (remove every client
  ratio against `STRONGHOLD_HP`).
- Art: `arena/strongholds/` replaces `arena/towers.rs` (§5.4).
- UI: §6.

## 4. Balance protocol (step 6)

**Lab extensions** (smallest set): `Matchup` gains `stronghold:
[StrongholdKind; 2]` per participant (it lives in `PlayerState`, so the
seat swap carries it); policies `Fortify { branch, t1_at_s, t2_at_s }`
(the bot plus Stronghold evolution at those times when affordable),
`FortifyFirst { branch }` (evolves before any purchase), `Turtle` (Bastion
Fortress to tier 2, then `saver`); metrics: Energy spent on the tower vs
units, Tithe earned, tower damage, overkill and kills by the tower, aura
share and extra damage, HP preserved (max-HP gain × end ratio), first
evolution time; command `strongholds` running E1–E8 and printing the gate.

**Experiments** (confirmation seeds for verdicts; discovery/screening for
tuning; paired seat-swapped seeds; bootstrap intervals; reactions 1/5/10):

| ID | Question | Design |
|---|---|---|
| E1 | Is a kind mandatory? | 4×4 kind matrix (+ Classic control), `bot` policy, 2 000 pairs per cell |
| E2 | Does a kind depend on the army? | each kind × strategic pool (bot, evolver, saver, faction-*, favor-*) |
| E3 | Is a branch strictly better? | per kind: A-T2 vs B-T2, A-T1 vs B-T1, each vs never-evolving, same timing |
| E4 | Is early (or late) always best? | T1 at 0:15/0:45/1:15/1:45/never, T2 at +30/+60 s |
| E5 | Tower vs troops | `Fortify` vs the bot spending the same Energy on units (same seeds) |
| E6 | Return on investment | Royal Mint net Energy by match length; Fortress HP preserved; Artillery damage/overkill/kills by branch; Command extra damage by branch |
| E7 | Adversarial | Turtle; Mint + saver; Artillery + heavy spam; War Banner + Machines/Undead Synergy; Sentinel vs Siege Walker range; Grand Cannon splash vs Nester swarms |
| E8 | Meta | Nash over (kind × {bot, saver, heavy, evolver, Fortify-A, Fortify-B}) |

**Gates:** GAME-DESIGN §10.4 (G1–G9; `required` rows block O-2).

Tuning uses `tbg-balance search` restricted to Stronghold knobs (≤ 8
changes, held-out confirmation). Never force 50 %. Simulation verdicts are
reported apart from what only humans can judge (fun, readability, O-4).

## 5. Visual identity (step 8)

### 5.1 Shared language (applies to all kinds)

- **Kit:** one shared plinth, gate, ground ring (team color, ally solid /
  enemy notched), team banner slot, and the three damage pieces (base,
  middle, crown — hidden by HP ratio as today). Each kind adds its own body
  parts; forms add or upgrade parts. Nothing is a recolor.
- **Branch rule:** branch **A widens** the silhouette (walls, armor,
  barrel girth, banner cloth); branch **B raises or extends** it (spires,
  machinery, magazines, masts). A and B are distinguishable as silhouettes.
- **Tier rule:** tier 1 adds the branch's first component and one metal
  **tier band** with studs under the banner; tier 2 upgrades that component,
  adds the second band and a **crown piece**, and grows the tower (T1 +4 %
  height, T2 +10 %). Tier 2 always contains every tier-1 component (kept or
  enlarged), never a disconnected model.
- **Kind silhouettes** (side view): Treasury = wide counting house with a
  **gilded dome**; Bastion = broad **truncated-cone keep with a flat
  crenellated top**; Artillery = **low platform with a long barrel**
  aimed down the lane; Command = **tallest, slender tower with a big
  standard**. Heights (canon tower ≈ 2.3): 2.3 / 1.9 wide / 1.3 + barrel /
  2.6 + 0.9 pole.

### 5.2 Kinds, branches, tiers

| Kind / form | Silhouette and geometry | Materials (palette) | Ability feedback |
|---|---|---|---|
| **Treasury** base | Octagonal two-storey house (`Lathe`), half-sphere dome (`Ball` clipped by the roof ring), coin finial, brass-bound vault door, two strongboxes at the gate | STONE, BRASS, GOLD, OAK | Gold glint on the dome every Tithe Energy (every 30 s at base) |
| Armored Vault T1 | Steel plates on the lower walls, studded wider vault door | + STEEL, IRON | — |
| Armored Vault T2 | Four sloped buttresses, external vault annex with its own door | + IRON | Hit sparks are steel-blue |
| Royal Mint T1 | Large brass gear on one side, coin-press arm on the roof | + BRASS, GUNMETAL | Gear turns slowly (animated part) |
| Royal Mint T2 | Forge chimney with ORANGE glow, second gear, coin heap at the gate, small crane | + ORANGE | Glint every Tithe Energy (more often) |
| **Bastion** base | Broad truncated cone keep (glacis), square merlons, large relief shield on the front | STONE, ROCK, IRON | — |
| Fortress T1 | Low outer curtain wall ring, two wall shields | + ROCK | — |
| Fortress T2 | Four massive buttresses, overhanging machicolated top | + ROCK, IRON | Heavier hit shake |
| Sentinel T1 | Slender watchtower spire on top (+0.6 height) with a lookout | + OAK | Range ring flashes on the ground at first shot of a push |
| Sentinel T2 | Raised firing platform with a mounted scorpion (crossbow) | + IRON, OAK | Scorpion recoils on each shot |
| **Artillery** base | Half-height round platform, turntable, long cannon aimed down the lane, cannonball pyramid, ammo crates | STONE, GUNMETAL, IRON, OAK, BRASS | Cannon recoil + muzzle flash; cannonball projectile (the Siege Walker's) |
| Heavy Cannon T1 | Barrel ×1.3 girth with iron bands | + IRON | Bigger flash |
| Heavy Cannon T2 | Mortar-sized barrel, counterweight frame | + GUNMETAL | Splash ring (existing VFX) on impact |
| Rapid Fire T1 | Drum magazine above the breech, reload gear | + BRASS | Drum turns per shot |
| Rapid Fire T2 | Triple barrel cluster, belt feed, second gear | + BRASS, STEEL | Barrels spin while firing |
| **Command** base | Tall slender tower, balcony, central pole with a large team-colored standard, heraldic shield | STONE, OAK, LINEN, GOLD, team color | Aura band (below) + banner wave |
| War Banner T1 | Wider standard, stone arch over the gate | + GOLD | Aura band brighter |
| War Banner T2 | Golden crown finial, two braziers, larger standard | + GOLD, ORANGE | Brazier flicker |
| Forward Banner T1 | Two auxiliary masts with pennants on the walls | + OAK | Aura band longer (radius 9) |
| Forward Banner T2 | Four masts, outward beams with flags pointing down the lane | + OAK, LINEN | Aura band longer (radius 11) |

**Command aura band:** a flat, translucent team-colored strip on the lane
from the Stronghold to the aura radius (one quad mesh, updated only on
`StrongholdEvolved`). It is gameplay information, visible to both players,
on every quality tier.

### 5.3 Evolution feedback, damage, collapse

- `StrongholdEvolved` → reuse the unit evolve burst (`vfx.rs`) scaled ×2, a
  0.3 s scale pop (0.92 → 1.0), the evolve sound; swap the three baked
  meshes. The client applies the new form only on the event (BR-SK06).
- Damage states: the existing base/middle/crown hiding, driven by the
  view's `hp/max_hp`; kind parts are assigned to one of the three pieces.
- Collapse at defeat and smoke are **not** new here (the owner archived
  P18/P21 effects); keep today's behavior.

### 5.4 Construction and cost

- `arena/strongholds/{mod,kit,treasury,bastion,artillery,command}.rs`, each
  kind `fn parts(tier, branch, own) -> Pieces { base, middle, crown:
  Vec<Part>, moving: Vec<MovingPart> }` in the existing `Part` format,
  baked with `arena::painted`. No new asset system, no textures, no new
  dependency.
- Build the 5 forms of the two kinds in play at match start (≤ 30 meshes,
  milliseconds); keep them in a client-side cache resource; swap handles
  on evolution.
- Budgets: ≤ 4 000 triangles per form (ART-DIRECTION §6; measure and
  report all 20), ≤ 3 baked meshes + ≤ 2 animated parts + 1 aura band per
  tower (≤ +3 draw calls per tower vs today). Animated parts freeze on the
  Low quality tier; geometry never changes by tier (D-24).
- `?gallery=strongholds` shows the 20 forms in a grid with team colors.

### 5.5 Legibility acceptance

- Silhouette test: render the 20 forms as flat dark silhouettes; the four
  kinds and the A/B shapes are distinguishable without color.
- Game-camera captures at 1920×1080 and 390×844, both seats, all forms
  (`docs/media/p17a/`).
- Blind test at O-3 (≥ 5 people, phone at arm's length): kind ≥ 90 %,
  branch ≥ 80 %, tier ≥ 80 % correct.

## 6. Player integration (step 9)

- **Lobby, desktop (HTML):** a "Stronghold" feature card opening a dialog
  reusing the Arcana editor's modal markup and CSS: four cards with a
  pre-rendered portrait (WebP produced from the gallery by a script like
  `scripts/arcana-browser.cjs`), name, identity, HP, damage, passive,
  strong against, weak against, and both branches (names + effects).
  **Numbers come from Rust** (`Ruleset::canon()` published as data
  attributes, the battle-HUD bridge pattern), never from a JSON copy.
- **Lobby, phone and PWA (Bevy menu):** one row "Stronghold: Bastion ▸"
  that cycles kinds and shows a one-line identity; the same storage key.
- **Guests:** play immediately with the default or their stored choice.
- **In match:** tapping/clicking the own Stronghold, or a tower button
  beside the Energy panel (kind icon + tier pips), opens the same panel
  shape as unit Evolution: tier 0 shows two branch cards; tier 1 the next
  step; tier 2 "Fully evolved"; cost, effect, available Energy, disabled
  state when unaffordable; sends `EvolveStronghold`; pending until the
  view confirms (no client-side commit). Tapping the enemy Stronghold
  shows its kind, branch, tier, and stats (read-only).
- **Result screen:** both kinds and final evolutions.
- No new currency, timers, workers, unlocks, or screens beyond the dialog.

## 7. Steps (in order; check and commit each)

### 1. Canon and decision (docs only)
Files: `GAME-DESIGN.md` (§10 and the glossary rows exist from the
planning commit: change their status from "planned" to "implementing";
§4 item 7 wording → BR-SK08 lands with step 3), `DECISIONS.md` (D-41
exists: record O-1),
`ART-DIRECTION.md` §6, `ROADMAP.md`. If P16-F docs exist on the base, mark
P16-F3/F4 superseded. **O-1:** owner confirms names, the three unit-form
renames, and the default kind.
**Done when:** committed (`docs(p17a): canon for strategic Strongholds`).

### 2. Baseline on the newest main
Run `tbg-balance gate --pairs 1000` and `arcana --pairs 256` on canon; add
the probe numbers of §1 as a lab command output (`strongholds --baseline`
prints kills, aura coverage at 4/7/9/11 tiles, tower shots/kills, time-up
share) into `docs/media/p17a/baseline.txt`.
**Done when:** committed (`docs(p17a): baseline`).

### 3. Per-seat Stronghold and the ratio rule (both seats Classic)
Files: core `types.rs`, `content.rs`, `ruleset.rs`, `state.rs`, `sim.rs`,
`combat.rs`, `intent.rs` (only `scale_hp` reuse), `view.rs`, `replay.rs`;
client HUD/battle HUD/towers read `max_hp` from the view.
Behavior with Classic on both seats is identical: prove it (outcomes and
end ticks of the determinism goldens unchanged; hashes move because of new
serialized fields — refreeze them in this commit, as D-40 did).
Tests: BR-SK07 (ratio kept, ≥ 1, i64 no overflow at max values), BR-SK08
(different max HP; equal ratio → overtime; draw after overtime; both
destroyed same tick → draw; a max-HP change on the last tick does not
change the winner).
**Done when:** `cargo test --workspace` green; committed.

### 4. Kinds and passives
Implement §2.1 (Tithe in `regen_energy`, aura in `stats_of`, tower stats
in `stronghold_fire`, splash path). Tests (core `tests/strongholds.rs`):
each kind's HP/damage from bp; Tithe exact per tick, doubled in overtime,
capped; aura only on conventional own units inside the radius, damage
only, applied once per hit, additive with Evolution/Synergy/Arcana (hand
computed), never on summons or heals; Classic unchanged.
**Done when:** committed (`feat(p17a): Stronghold kinds (BR-SK02–SK04)`).

### 5. Evolution trees, intention, events, view, bot
Implement §2.2, `EvolveStronghold`, `StrongholdEvolved`, `StrongholdView`,
bot behavior. Tests: every rejection in BR-SK06 order (no Energy, tier 2,
wrong branch, Classic, countdown, after the outcome); branch locked after
tier 1; max HP update via BR-SK07; cooldown kept (BR-SK09); evolution on
the tick the tower dies or the clock ends (no effect on the result,
BR-SK08); duplicate intentions (second one refused by tier/Energy); the
16 form stats against GAME-DESIGN §10 (a contract like `contract_roster`);
determinism with kinds and evolutions (two runs, same hash).
**Done when:** committed (`feat(p17a): Stronghold Evolution (BR-SK05–SK09)`).

### 6. Lab and balance (O-2)
Lab changes of §4; contracts: C5 covers new knobs; C7 canaries for each
kind (×2 HP and ×2 damage caught, Tithe ×3 caught by ROI rows); thread
invariance. Run E1–E8 on confirmation seeds; tune with `search` if a
required gate fails; write `docs/media/p17a/{e1..e8,gate,proposal}.txt`;
update GAME-DESIGN §10 values (still Proposed) only with held-out
evidence. **O-2:** owner approves values or a mechanic change.
**Done when:** required gates pass or the owner records a decision.

### 7. Online
Protocol (next unused version), lobby selection and freeze (all modes,
including P39 paths if merged), account persistence (next unused schema),
match/ranked records, `MatchStart`, replays, `tbg-bots`. Tests (server
`tests/strongholds.rs`): invalid kind and Classic → `BadKind`; selection
while queued/in room/in match → `NotIdle` and unchanged; both kinds in
`MatchStart` per seat; reconnect re-sends them; account preference
restored on another device; Ranked and Casual identical rules; evolution
of the opponent impossible by construction; C4a/C4b replays with kinds
and evolutions; migration twice on an old database; view size measured
(largest view < 32 KiB unchanged).
ARCHITECTURE §3 (per-seat Stronghold, `Loadout`) and §5 (new messages)
are updated in this step.
**Done when:** committed; C4b run once and pasted in the report.

### 8. 3D kits and forms (O-3)
§5. Gallery, captures, silhouette test, triangle and draw-call report,
FPS at 30 units desktop and phone (Low). **O-3:** owner approves the look.
**Done when:** committed with `docs/media/p17a/` captures.

### 9. Selection and evolution UI
§6 on desktop HTML lobby and battle HUD, Bevy menu and HUD for phones;
portraits generated by script; client tests for storage parsing and the
panel's states.
**Done when:** `trunk build --release` and a two-browser match where both
players pick different kinds, evolve, reconnect, and finish.

### 10. Validation and report (O-4)
All verification commands; gate on confirmation seeds; C4b; a two-device
match (desktop + phone) with evolution and a reconnect; legibility blind
test; human playtest (≥ 4 people, ≥ 10 matches, questions: which kind and
why, did evolving the tower feel worth it, could you tell the enemy's
tower). Fill the report.

## 8. Security and consistency tests (where they live)

Invalid kind / Classic / selection while committed (step 7) · evolution
without Energy, of tier 2, wrong branch, during countdown, after the end,
on the defeat tick, before the time limit (step 5) · duplicate messages
(step 5, step 7 rate limits unchanged) · reconnect during evolution (step
7) · HP max updated once, passives once, aura once, Tithe cap (step 4) ·
summons give no economic or aura advantage (step 4; Tithe does not read
kills at all) · fair ratio comparison (step 3) · same seed + intentions =
same result, offline = online (C2, C4) · Ranked = Casual rules (step 7).

## Do NOT

- Reactivate archived P18 or add cosmetic styles, skins, or a store.
- Add a generic modifier, ability, aura, or effects engine; out-of-match
  tower progression; new currencies, timers, or workers.
- Let Arcanas or Synergy touch Strongholds; let a client confirm an
  evolution before the server; read Stronghold max HP from
  `Ruleset.stronghold_hp` in the simulation after step 3.
- Change unit stats, Shop, Energy regen (except Tithe), match timings, or
  Elo; add a dependency; weaken rate limits or decoding bounds.
- Build 20 independent models, textures, or a new asset pipeline.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p tbg-client -p tbg-core --target wasm32-unknown-unknown
node --test crates/tbg-client/tests/*.test.js
cargo test -p tbg-server --test lab_equivalence -- --ignored
cargo run --release -p tbg-balance -- strongholds --pairs 2000
cargo run --release -p tbg-balance -- gate --pairs 1000
(cd crates/tbg-client && trunk build --release)
```

## Acceptance checklist

- [ ] GAME-DESIGN §10 status "active"; D-41 approved; O-1 names settled
- [ ] Ratio rule and HP policy implemented and tested (step 3)
- [ ] Four kinds and sixteen evolution steps implemented with contracts
- [ ] Required gates G1–G4, G6–G8 pass on confirmation seeds, or an owner
      decision is recorded
- [ ] Selection frozen in practice, casual, ranked, rooms, challenge, rematch
- [ ] 20 forms readable (silhouette + blind test), budgets reported
- [ ] Two-browser and two-device matches with evolution and reconnect
- [ ] Docs and roadmap updated; report filled

## Risks

| Risk | Mitigation |
|---|---|
| A kind or branch dominates | G1–G3, G8; `search` on Stronghold knobs; tier-2 capabilities can be dropped by variant |
| Turtling and long matches (Bastion Fortress) | G7, Turtle policy, ratio rule removes HP-at-time advantage |
| Economic snowball (Treasury) | Flat Tithe (no kills), cap waste, G6 band |
| Aura invisible or decisive | G9 tracked, radius and bp are knobs, aura band makes it readable |
| Merge conflicts with P39 / P16-F / P16-D | Coordination table; next unused protocol/schema numbers |
| Visual noise or FPS drop | ≤ 4 000 tris per form, ≤ 3 extra draw calls per tower, Low tier freezes animations |
| Name confusion with unit forms | O-1 renames |

## Reviewer checklist

- Compare the 20 form stats with GAME-DESIGN §10 and `content.rs`.
- Check that every Stronghold read in the simulation goes through the
  seat's state; grep the client for `STRONGHOLD_HP` ratios.
- Re-run the gate and `strongholds` on confirmation seeds; read E3 and E7.
- Verify freeze points in every pairing path, including P39's if merged.
- Inspect the silhouette sheet and the phone captures yourself.

## Incremental delivery (if schedule slips)

Release 1: steps 1–7 and 9 with step 8 limited to the four base kits plus
the tier bands and one component per branch. Release 2: the full tier-1/
tier-2 component sets and animations of §5.2. The rules, protocol, and
data are complete in Release 1, so Release 2 is client-only.

## Phase report

_Not executed. Fill in: HEAD and protocol/schema numbers used, baseline,
E1–E8 tables with intervals, gate before/after, values changed, owner
decisions O-1–O-4, C4b output, view size, triangle/draw-call/FPS table,
legibility test results, deviations, limitations._
