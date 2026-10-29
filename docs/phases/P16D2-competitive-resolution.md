# P16-D2 — Resolve the competitive findings with the existing lab

**Parent:** P16-D, unfinished steps 7–9. This is its execution continuation,
not a replacement value engine or a new strategic expansion.
**Base:** refreshed `main`; planning audit at `becd566` (2026-10-29).
**Branch:** `phase/p16d-competitive-resolution`.
**Status:** planned. Lab corrections and offline research are authorized;
production numbers and mechanics need a subsequent explicit owner decision.
**Blocks:** closing P16-D and activating P16-F1. Preserve D-40: Arcanas
already run online; P32–P38 are not prerequisites for this investigation.

## Goal and bounded deliverable

Fix demonstrated measurement problems, seek executable responses to the
dominant composition, and finish P16-D's balance packet. Deliver one
report and at most two small candidate Rulesets. A defensible no-go is a
valid research result; it does not close competitive acceptance or unblock
P16-F1. Do not promise that every gate can pass through number changes.

Use `docs/media/p16d-resolution/` for short evidence and the report; raw
match records stay under `target/balance/`. Keep one report, not one
document per unit. Commit each step after its check. Never push or merge.

## Read first

- `AGENTS.md`; `docs/ROADMAP.md` P16-C/D/F1 and D2 entries.
- `docs/media/p16d-audit/audit.md` and its referenced measured summaries.
- `docs/GAME-DESIGN.md` §3–§6 and §9; `docs/DECISIONS.md` D-32–D-40;
  `docs/ARCHITECTURE.md` §3–§5 and §10.
- `docs/PREBALANCE.md`; P16-D §9, §12 steps 7–9, and its execution report.
- Lab: `policy.rs`, `runner.rs`, `gate.rs`, `stats.rs`, `duels.rs`,
  `commands.rs`, `cli.rs`, `arcanas.rs`, `value/{measure,estimate}.rs`,
  `tests/{contract,value}.rs`.
- Core: `bot.rs`, `ruleset.rs`, `headless.rs`, `replay.rs`, `hits.rs`,
  `combat.rs`, `synergy.rs`, `targeting.rs`, `summon.rs`, `intent.rs`,
  `tests/contract_roster.rs`. Read other files only for a named step.

## Scope constraints

Reuse `Matchup`, `run_pairs`, `headless::play_with`, Ruleset clones, the
existing CLI, duels, PVE, and Nash solver. No dependency, learning engine,
second combat simulation, database, or production telemetry. Keep legacy
entry points available so existing append-only contracts need no edits.
Extract a cohesive lab module when a new concern warrants it.

No production buff, nerf, root immunity, purchase cooldown, army cap,
deployment tax, Interest, new Shop control, Stronghold kind, Fortification,
or Augment is authorized here. Do not fix a gate by changing its target,
removing policies, redefining its denominator, or hiding a failed row.

## Steps

### 1. Freeze and reproduce `main`

**Files:** the resolution report only.

Record the fetched main SHA, branch, dirty files, toolchain, CPU, protocol,
Ruleset fingerprint and all settings. If main advanced, compare relevant
simulation/lab changes and refresh the audit; never copy its numbers as
new measurements. Reproduce the legacy neutral gate, 1,000 pairs at
`1000000..1001000`, and preserve the historical failing rows.

```bash
cargo build --release -p tbg-balance
target/release/tbg-balance gate --pairs 1000 --threads 16 \
  --seed-start 1000000 --out target/balance/p16d-resolution/legacy
```

Record this as reproduction, not new independent confirmation.
**Check:** the report names any divergence from the audit and its cause.

### 2. Expose the actual experimental context

**Files:** lab `cli.rs`, `commands.rs`, `runner.rs`, `gate.rs`, `search.rs`,
`arcanas.rs`, value command wiring and focused new tests as needed.

Add common CLI flags `--arcanas-a` and `--arcanas-b`. Values are `neutral`,
`default`, or six comma-separated ranks validated with
`ArcanaPreset::complete`. Neutral is diagnostic only. Preserve the
legacy neutral default for reproducibility; the release experiment must
explicitly select complete presets. Thread selection through run, gate,
meta, screen, search, confirm, value and validate; no command may silently
drop it. Preserve existing public signatures with neutral wrappers if
needed. The existing `arcana` command remains the 141-vs-default screen.

Save effective presets, policy list/version, cadence mode, per-participant
reaction, seed range/purpose, candidate spec/fingerprint, source revision,
dirty status and raw denominators in every manifest. Rejected or unsupported
combinations fail before running. Symmetric Nash is computed only for a
symmetric strategy set: different fixed presets for row and column are
an ordinary matchup, not a symmetric meta-game. To compare joint choices,
the strategy identity includes both policy and preset.

**Check:** neutral runs reproduce legacy outcomes; default runs match
explicit `Matchup.arcanas`; presets follow participants on seat reversal;
malformed/incomplete presets fail clearly. Preserve BR-AR01–AR10 and D-40.

### 3. Remove cadence confounding in a separate lab mode

**Files:** lab `policy.rs`, `runner.rs`, `cli.rs`; core `bot.rs` only for
extracting its existing action-selection body if necessary; new lab tests.

Add `--cadence legacy|fixed` (default `legacy`). Legacy freezes the audit's
comparison. In fixed mode exactly one scheduler, owned by the lab,
permits one decision per R views for **every** policy and every fallback.
No Favor decisions between scheduled views; no second Bot wait inside
Faction, Favor or Avoid; Bot action selection uses the same scheduler.
Do not change the online/practice Bot's existing `decide` behavior. A small
extraction of its decision body is enough; do not create an AI framework.

**Check:** deterministic decision traces at R = 1, 5, 10 respect those
spacings, including Faction entering/leaving level 2; online Bot traces and
core goldens stay identical. Compare old and fixed cadence before treating
a policy difference as a unit effect.

### 4. Correct observation and statistical claims

**Files:** lab `value/{measure,estimate,report}.rs`, `metrics.rs`, `gate.rs`,
`stats.rs`, report/manifest helpers; `docs/PREBALANCE.md`; new tests.

- Reconcile an ordered Hit/Heal HP ledger in fixtures where events and
  snapshots identify the quantities. A 50-HP unit taking 40 damage then
  healing 20 ends at 30: damage 40, healing 20, overkill 0. A disappearing
  unit with no Hit must not create enemy damage. Include expiry, actual
  overkill, new summons, max-HP transitions and Plants regeneration.
  Where current events cannot identify exact combat damage, mark it
  unavailable or report explicit bounds. Do not infer exact damage from
  net HP loss, invent attacker identity, or change the wire. Full-match
  outcome ΔU remains usable without perfect combat tracing.
- For aggregate comparisons sharing seeds across matchups, resample a
  whole seed across those matchups, retaining both seat orders and both
  candidate arms. Keep per-matchup pair bootstrap. Report per-matchup
  sample counts; multiple comparisons and candidate selection are
  exploratory until a preregistered independent confirmation.
- Preserve the published comeback row and additionally report total
  games, games reaching 2:00, tied HP, decisive eligible games, draws and
  recoveries. Its current denominator excludes early endings, HP ties
  and draws. Add 0:30/1:00 checkpoints as descriptive diagnostics without
  new acceptance thresholds; never compare differently conditioned rates
  as if they were the same metric.
- The existing `Side::majority` finds a unique **plurality**, not >50%.
  Keep historical outputs identifiable; add correctly labeled plurality,
  true majority and mixed counts. These are outcomes conditioned on
  purchases, never causal Faction power.
- Suppress PVE when the reference Energy price is not statistically
  identified above zero. Jointly bootstrap the paired numerator and
  reference-price construction; otherwise label intervals conditional on
  a fixed denominator. Always retain raw ΔU. `Favor(k) vs avoid-k` is a
  context-specific effect, not a mathematical upper bound; the Bot price
  is not a proven lower bound on human value.

**Check:** the audit canaries are covered by meaningful regression tests;
nulls stay null; unavailable values never become finite PVE. Existing
contracts pass without weakening. Update the report when an old interval
or interpretation changes, not the historical measurement files.

### 5. Make duel contexts honest and characterize control

**Files:** lab `duels.rs`, focused scenario helpers/tests, resolution report.

Keep the historical duel configuration and add explicit bonus-off and
bonus-on contexts. Energy regeneration is distinct from Plants' Synergy
regeneration; `arena()` currently disables only the former. Record spawn
cadence (one unit/s), floor counts, unused Energy and the 90-second
remaining-unit-HP tiebreak. Add a bounded simultaneous-vs-staggered
deployment comparison using the same total Energy and units; it is not
the same intervention as changing a policy's purchase preference.

List all 40 evolved forms by A1/A2/B1/B2 and tier costs from Ruleset.
Compare T1 vs base, T2 vs T1, branches and reinforcements in mixed armies,
including damaged-veteran timing and HP-percentage preservation. Grove
needs allies; Nester needs summon-cap occupancy/lifetime contexts. A
mirror Evolution as the sole counter does not establish roster diversity.

Reproduce the Rootcaller windup-denial fixture under actual stats, reversed
IDs and seats, with bounded endurance fixtures identified separately.
Record completed attacks, roots, uninterrupted lock and usable action
windows. Preserve the known 32/28-tick shipped versus 28/24-tick prose
conflict; do not silently choose either. Reuse P32's characterization work
when present. Any duration correction or root-immunity rule is an owner
decision after evidence, not a low-risk buff to a weak win-rate row.

**Check:** bonus-off actually removes all Synergy bonuses; old duel results
remain reproducible; support is not declared useless from a solo duel;
every claimed counter includes its actual context and opportunity cost.

### 6. Find responses with two small policy additions

**Files:** lab `policy.rs` or a cohesive policy helper; focused legality,
visibility and deterministic-trace tests; resolution report.

Implement only `banker-N` and one `counter-composition` policy initially.
Banker uses the existing Saver spending rule with threshold N in whole
Energy; validate N against the tested Ruleset cap. Start with N = 6, 8,
10. The P16-D values 15–40 require a separate offline cap intervention,
otherwise those policies would never spend under today's cap of 10.

Counter-composition observes only MatchView: protect a damage source with
a Tank, prefer splash against visible clusters/summons, and compare visible
frontline/control pressure when selecting affordable offers. Include
access to the offer, acquisition delay, Energy spent and fallback actions;
do not assume a chosen unit is always offered. A compact, declared priority
heuristic is sufficient. Add Evolution selection only for the demonstrated
branch/timing niches from step 5. Never read enemy Energy/offers, hidden
RNG, seed or future state. Keep the old policy pool frozen for its gate;
evaluate an explicitly named expanded pool separately.

Run at most three best-response rounds. Add a policy only when it exposes
a distinct response; stop when the small search stops finding one. Compare
against both Machines and the **whole** expanded pool, at fixed cadence
R = 1/5/10. Label exploitability as a lower bound over tested responses.

**Check:** deterministic legal complete games, no private-data access,
purchase/composition traces and independent response evidence. A ~50%
mirror-heavy result is not a discovered winning counter. An unresolved
dominant response is a finding, not permission for a new mechanic.

### 7. Isolate causes and select at most two candidates

**Files:** existing knob/search/value/scenario interfaces and the report.

Use neutral as control, Default vs Default as the live reference, and the
eight existing named complete presets. First screen these against the
dominant strategy and plausible responses; expand to all 141 only for an
interaction that warrants it, not 141² times the whole pool.

Repeat the audit's total-effect ablations after cadence/statistics fixes:
Machines bonus off, Plants bonus off, Siege splash off, Siege HP, range,
Bloomkeeper healing, Rootcaller damage, T2 cost, Energy cap and Stronghold
damage. Use fixed-composition scenes to separate direct combat effects
from purchase/Shop/survival feedback. Do not add the effects of different
ablations as if independent. Measure banked vs steady deployments,
offer access, and Synergy uptime before diagnosing a systemic rule flaw.

Prioritize Siege's splash/cluster interaction, Bone Brute's tank efficiency,
the lack of a Plant frontline in mono-Faction play, and Evolution timing.
Do not automatically nerf Sawbot or buff Nester because of their Faction.
Do not buff root duration while attack denial is unresolved. The audit's
HP 560 + heal 48 package is a rejected research probe unless new coverage
changes that conclusion; it is not a preapproved patch.

Use existing `screen`/`search` only after fixing their experiment context;
their scalar loss shortlists candidates and never decides release. Test
one variable first, then a small package. If numbers fail, document the
smallest mechanic hypothesis and its falsifying experiment; leave it
disabled and obtain a separate rule decision before implementation.

**Check:** each candidate names its fields, causal evidence, harms,
opportunity costs and rejected simpler alternatives. No more than eight
changed numbers (the existing search bound); prefer fewer. No candidate
is selected merely because its pooled loss falls.

### 8. Lock and confirm, or report no-go

Preregister discovery `3000000..3000512`, selection
`3100000..3101024`, final confirmation `4000000..4004096`. These blocks
are reserved by this specification, not executed by the planning audit.
Check the existing experiment ledger for reuse; if consumed, reserve new
disjoint blocks **before** opening results. Fix policy/preset lists, context
weights and hypotheses before confirmation. After any retuning, that
confirmation block is discovery and a new final block is necessary.

Compare canon and at most two locked candidates, paired seeds and seat
reversal, neutral/default/selected adversarial complete presets, reactions
1/5/10, duels plus full games, held-out response policies and stress scenes.
Use 4,096 final pairs per declared matchup; report uncertainty rather than
claiming small residual differences are balanced. Preserve GAME-DESIGN
§6/§9 targets. A missed target is explained and stays visibly open; no
unresolved compulsory choice or exploitable attack lock is release-ready.

Run the verification block below. For any proposed runtime change, rerun
the server/headless replay contracts (including the real-clock ignored
test by its current exact name), compare CPU/tick and units alive on the
same hardware/seeds, and reuse the existing large-army stress tests.
Measure p50/p95/max under reported host load, memory and view size when
relevant. Offline throughput alone does not prove server capacity.

**Check:** one comparison covering unchanged baseline, best simple and
best broader candidate if different, with regressions and go/no-go. If
neither qualifies, keep P16-D/F1 blocked and report exactly what remains.

### 9. Produce the reviewable patch packet and stop

The report contains the ten-unit roster review, all 40 evolved forms,
Faction causes, dominant compositions, executable counters or their
absence, Arcana coverage, comebacks, performance, candidate fields and
command/seed manifests. Label code facts, measurements, inference,
hypotheses, recommendations and pending human evidence separately.

Prepare the precise `--apply` spec and the future changed-file list:
`content.rs`, matching Proposed GAME-DESIGN entries, any approved decision,
existing version/hash metadata when required, affected roster/constants/goldens and
server/client displays only when their actual data source requires it.
Do not modify append-only contracts until the same commit contains the
approved canon/decision change they guard. D-40 is already occupied.

Do not apply the packet in this phase without a **subsequent explicit**
owner decision naming its values and any mechanic. The current request
authorizes investigation and a phase, not canonical activation. After
approval, apply as one logical balance commit; rerun confirmation and
runtime verification, two browser clients through a match/reconnect when
multiplayer changes, and obtain human playtest sign-off before competitive
release. Roll back by reverting that commit, preserving historical match
records and evidence. Never force-push or rewrite history.

Add the following short checklist to PREBALANCE for future units,
Evolutions, Strongholds, Fortifications, Augments, Arcanas and economy:
intended role/weakness → accessible counters → contextual PVE/duels → full
games → adversarial response → independent seeds → prior-meta comparison
→ human playtest. Do not implement any future feature to validate it now.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --workspace -- -D warnings
cargo test --workspace
cargo check -p tbg-client -p tbg-core --target wasm32-unknown-unknown
```

Add browser/Trunk and multiplayer checks only for actual changes of those
types, as AGENTS.md requires. A failing `gate --strict` is an expected
research no-go, not a verification pass. Quote exact errors and obey the
same-error-twice blocked-note rule. Do not mark this phase reviewed.

## Acceptance and execution report

- [ ] Context flags and manifests reproduce neutral and live-default games.
- [ ] Fixed cadence isolates policy from reaction speed; online Bot unchanged.
- [ ] Observation canaries, seed clustering, PVE uncertainty and denominators corrected.
- [ ] Synergy contexts and all Evolution tiers are explicit; root denial characterized.
- [ ] Banking and composition responses are legal, tested and costed.
- [ ] Candidate evidence uses locked, independent confirmation and the full declared pool.
- [ ] No unresolved dominance is labeled balanced; no unapproved production rule changed.
- [ ] Performance, determinism, existing contracts and applicable browser checks reported.
- [ ] Balance packet, owner checkpoint, rollback and future-content checklist complete.

**Execution report:** not started. Fill in commits, exact commands, raw
artifact paths, measurements, deviations, blockers, remaining uncertainties
and owner decisions here when executed; the planning audit is not this
phase's execution result.
