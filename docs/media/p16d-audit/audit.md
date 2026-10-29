# Competitive balance investigation — planning evidence for P16-D2

Date: 2026-10-29. Production rules were not changed. The deliverable is
the executable [P16-D2 continuation](../../phases/P16D2-competitive-resolution.md),
which finishes P16-D's unresolved competitive work before P16-F1.

## Starting state and reproducibility

The owner requested `main` as the base. `git fetch origin main` succeeded;
the fetched SHA and audit branch base were
`becd5661871bbe632712ff6544de3e1420dcfd97`. The former checkout was
`0902596`, with exactly the same tree `011f48d159a5d5961ebdfa082a951e23c0f8d2d5`.
Local `main` in another worktree was older (`077abe7`); it was not used.
Work was isolated on `phase/p16d-competitive-audit`. No push or merge.

Canonical Ruleset fingerprint: `0d4cedbdadae7651`, protocol v9 (current
`core::protocol::PROTOCOL_VERSION`; D-40's historical report used v8). Arcanas
are active under D-40. The older P16-C fingerprint lacks the later Arcana
fields; equal neutral outcomes matter more than equality of that debug
fingerprint. T1/T2 cost is **2/4 Energy**, start/cap **5/10**, regeneration
**17 sub-Energy/tick**, 600 sub-Energy per Energy. Interest and the P16-F
mechanics are not active.

Hardware: Intel Core i7-13620H, 16 exposed logical CPUs, 10 cores as
reported by `lscpu`; Rust/Cargo 1.99.0; release `opt-level=s`, thin LTO,
one codegen unit. Host load was high (one observation: 66.95/50.94/33.50).
Some probes/tests ran concurrently. Wall times below are observations of
this audit, not controlled CPU benchmarks or evidence of a regression.

The [probe source](probe.rs) only calls existing lab/core APIs. It is not
compiled into any workspace crate or loaded online. Rebuild it without
adding a workspace member:

```bash
mkdir -p /tmp/tbg-competitive-audit
python3 - <<'PY'
from pathlib import Path
repo = Path.cwd()
Path('/tmp/tbg-competitive-audit/Cargo.toml').write_text(f'''[package]
name = "tbg-competitive-audit"
version = "0.0.0"
edition = "2021"
[[bin]]
name = "probe"
path = "{repo}/docs/media/p16d-audit/probe.rs"
[dependencies]
tbg-core = {{ path = "{repo}/crates/tbg-core", features = ["lab"] }}
tbg-balance = {{ path = "{repo}/crates/tbg-balance" }}
[profile.release]
codegen-units = 1
lto = "thin"
opt-level = "s"
''')
PY
CARGO_TARGET_DIR=target cargo build --offline --release \
  --manifest-path /tmp/tbg-competitive-audit/Cargo.toml
```

Commands executed, excluding compilation and contract-test simulations:

```bash
target/release/tbg-balance gate --pairs 1000 --threads 16 \
  --out target/balance/p16d-audit/baseline
target/release/probe default 1000 1000000 target/balance/p16d-audit/default
target/release/probe ablations 1024 2000000 target/balance/p16d-audit/ablations
target/release/probe presets 512 2200000 target/balance/p16d-audit/presets
target/release/probe duels 1 0 target/balance/p16d-audit/duels
target/release/probe canaries 1 2000000 target/balance/p16d-audit/canaries
target/release/probe root 1 0 target/balance/p16d-audit/root
target/release/probe packages 512 2400000 target/balance/p16d-audit/packages
```

- Neutral gate: 172 matchups × 1,000 pairs × two seats = 344,000 games,
  seeds `1000000..1001000`, 204.59 s including reporting/duels.
- Default full pool: the same 344,000 games/seeds, 202.664 s.
- Ablations: 12 Rulesets × six matchups × 1,024 pairs × two seats =
  147,456 games, `2000000..2001024`, 130.595 s.
- Preset response screen: ten fixtures × six policies × 512 pairs × two
  seats = 61,440 games, `2200000..2200512`, 40.836 s.
- Three packages: three × 172 matchups × 512 pairs × two seats = 528,384
  games, `2400000..2400512`, 242.830 s.
- **Total: 1,425,280 complete policy games**, plus two deterministic duel
  matrices (7,350 seat-specific duels each), six control fixtures and
  observation canaries. Duel probes have no statistical seed sample.

Small outputs are preserved beside this report; raw matrices/gate CSVs
remain in the command directories under `target/balance/`. All policy
experiments here use the legacy cadence. `--reaction 5` is not a common
fixed cadence; that limitation is part of the findings.

Neutral reproduction uses the old confirmation block deliberately. Other
blocks are new **exploratory** evidence, including the package comparison;
none is the untouched final confirmation of a selected release patch.
The legacy gate uses 10,000 bootstrap resamples, the probe summaries 2,000,
and paired intervention differences the existing 10,000-resample method.
Matchup intervals cluster the two seat-swapped games by seed. Aggregate
gate intervals still use the old cross-matchup clustering; treat them as
legacy output. Only the probe's separately printed comeback interval
resamples a whole seed across all strategic matchups. No multiplicity
correction or inference about human players is claimed.

## Findings, ordered by consequence

1. **High, measured: the historical imbalance remains on main and with
   live-default Arcanas.** The neutral gate reproduces all 40 rows and 18
   failures exactly. Machines 70.9%, Plants 28.6%, heavy 58.5%, median
   116 s, comeback 9.5%, 19/40 evolved forms flagged, Nash support one.
   With Default vs Default: Machines 71.3%, Plants 28.2%, heavy 57.4%,
   median 115 s and support one, almost 100% `faction-machines`. Its
   strongest-style mean is 77.6%. Arcanas do not remove the imbalance in
   this pool. The default report has 35 rows, **not 40**: it intentionally
   omits the five neutral duel rows; 14 fail. This is not an 18→14 fix.

2. **High, code and measured: the Siege splash interaction is a large
   cause, while Machines Synergy alone is not the explanation.** At live
   default, Machines vs Bot is 68.51% [65.67,71.36]; zeroing only Machines
   bonuses gives 65.14%, paired difference −3.37 pp [−5.08,−1.68]. It
   still scores 95.85% vs the Plants policy. Removing base Siege splash
   gives Machines vs Bot 40.26%, difference −28.25 pp [−31.25,−25.22],
   but heavy vs Bot rises from 58.08% to 71.92%. These are **total effects
   of a global Ruleset intervention**, including policy/Shop feedback;
   not additive decompositions or a recommendation to delete splash.

3. **High, code: policy labels confound unit preference and cadence.**
   `Controller::decide` bypasses the reaction flag for Bot; Favor calls
   its fallback between scheduled decisions, while Faction calls a
   separately paced Bot only on its outer scheduled decisions at level 2.
   BotAvoid also compounds its wait. Thus `confirm` at reactions 1/5/10
   does not give both sides the same reaction schedule. Favor rows are
   policy probes, not causal rankings of a single character. `heavy`
   means most expensive **currently affordable**, not exclusive expensive
   spam; it may repeatedly buy Archer and Bloomkeeper before Energy can
   reach a more expensive offer. New-unit spam and banking need actual
   composition/timing traces.

4. **High, reproduced: Rootcaller has action denial that weak aggregate
   results hide.** With an Archer and one Rootcaller in mutual range,
   artificially high HP isolates attack scheduling. After a 10 s warm-up,
   the next 40 s produce 25 completed Archer hits against base Rootcaller,
   **zero** against Deep Roots, and **zero** against Overgrowth. Deep
   Roots roots all 800 measured ticks; Overgrowth roots 700/800, but its
   gaps still do not permit a completed windup. Both ID orders reproduce
   zero completed hits. This fixture does not prove a real-match winning
   composition: HP is artificial, seats were not mirrored, and no
   reinforcements/Shop enter. It demonstrates a real action-denial
   mechanism worth testing before buffs. The shipped 32/28-tick versus
   documented 28/24-tick duration conflict was already frozen in
   `contract_roster.rs`; no value was silently corrected.

5. **High for research reliability, reproduced: observation can be
   wrong.** `Observer::observe` calls net HP loss effective damage and
   nominal Hit minus net loss overkill. The fixture 50 HP → hit 40 → heal
   20 → 30 HP reports damage 20/overkill 20, instead of 40/0. A unit
   disappearing without any Hit is credited as 50 enemy damage. Nester
   expiry, same-tick healing, regeneration and HP-ratio transitions need
   cause-aware reconciliation or an explicit unavailable result. The
   **full-match win-score counterfactual remains usable**; these bugs do
   not invalidate its outcome arithmetic automatically.

6. **Medium, code and measured: duel context is misdocumented.**
   `duels::arena` disables Energy regeneration and Stronghold damage,
   not Synergy. `Scenario.regen=false` likewise does not turn off Plants
   regeneration. Units deploy one per second and unresolved fights use
   remaining unit HP at 90 s. With all Synergy bonuses set to zero only
   offline, Evolution flags change **19/40→21/40**, weak bases add Hexer,
   and branch-without-niche flags add Sawbot T2. The production-context
   historical 47.5% is reproducible, not a universal Evolution valuation.

7. **Medium, code: confidence and labels overstate what is known.**
   `Side::majority` is unique plurality (e.g. 4/3/2/1 qualifies). The
   Faction score conditions on purchases, which themselves depend on
   surviving and winning; it is not causal power. Gate aggregation splits
   reused seeds into separate matchup clusters. `reference_lambda` accepts
   a positive point estimate even when its interval crosses zero (the
   canary returns `Ok(0.001)` for [−0.01,0.012]); PVE intervals hold that
   denominator fixed. Favor/Avoid effects are not proven upper bounds,
   nor is a Bot Energy price a proven human lower bound. The historic
   validation ranking only holds seeds out within a small, fixed candidate
   catalog and policy context; it does not validate unseen units/policies.

## Recovery and economy

The Default pool's strategic games number 44,000. Only 18,010 reach 2:00;
14,318 are decisive with unequal checkpoint HP; 1,307 recoveries give
**9.13% [8.47,9.80]** among those eligible games. This excludes early
losses/wins, HP ties and draws. The observed recovery incidence among
all games is 1,307/44,000 = 2.97%, a different descriptive quantity, not
a replacement success rate. Survivor conditioning matters when the median
match ends before the checkpoint. Earlier checkpoints are needed to
compare candidate recovery fairly; the 20% target was not changed.

Saver is no longer the dominant strategy in this pool. In the isolated
default seed block it scores 57.96% [54.79,61.08] vs Bot and about a third
vs Machines in the default full pool. Lowering the cap 10→8 produces
59.28% vs Bot; paired change +1.32 pp [−2.00,+4.64]. This does not support
that cap reduction as a cure. It also changes Saver's spending threshold,
so it does not isolate timing with a fixed policy. Banking is not proven
harmless: burst-vs-steady, response policies and common cadence remain
missing. Do not activate Interest or add deployment penalties from this
evidence.

## Roster review, not a universal strength ordering

Scores below are Default Favor-vs-Bot (1,000 paired seeds), **not** individual
win probabilities. HP/Energy is descriptive base arithmetic, not PVE.
Named duel counters refer to 40-Energy homogeneous armies, legacy
Synergy, no Stronghold fire and the duel tiebreak; match counters require
mixed-army confirmation. No precise per-unit damage, mitigation, overheal
or human skill ranking is claimed.

1. **Siege Walker — potentially dominant; highest investigation priority.**
   Ranged splash/pressure, 140 HP/Energy; Favor 61.2%. Long range,
   durability, clustered splash and Guard protection complement each
   other. Base Siege has no other base-form counter in these duel budgets;
   at 40/60 Energy its counters are its own Longshot/Artillery. Longshot
   reaches eight tiles versus Stronghold six. This makes the gate's
   zero-counterless result compatible with compulsory Siege access.
   Preserve the splash identity; test marginal splash/target density,
   cost and durability before a broad Faction nerf. High confidence in
   the measured risk, incomplete confidence in the final remedy.
2. **Bone Brute — potentially dominant in combat contexts.** Tank,
   325 HP/Energy, Favor 58.1%; oppressive base-duel flag. Its body and
   damage support ranged/healing compositions; slow movement and ranged
   pressure are limitations. Siege and Nester beat its base duel at 40
   Energy. Reaper has strong duel results, while its A forms/Butcher
   lose to more base bodies in the flagged contexts. Investigate cost/HP
   opportunity cost after improving the opponent pool; no immediate nerf.
3. **Archer — strong, situational.** Ranged damage, 73.33 HP/Energy,
   Favor 57.1%; benefits from a Tank and support, weak to the tested
   Bone Brute/Siege/Nester armies. Longbow has the T1 duel niche over
   Volley, but solo duels do not settle clustered Arrow Rain or mixed
   timing. Range changes have large historical PVE; use caution. Medium
   confidence, no isolated adjustment supported yet.
4. **Rampart — strong, situational frontline.** Guard Tank, 250 HP/Energy,
   Favor 48.8%; expensive (6), slow, low direct pressure, protects Siege.
   Shieldbearer/Archer/Bone Brute/Siege are tested duel responses. Citadel
   is flagged; Spiked/Siegebreaker need protected-army tests. Its
   contribution to dominant composition is plausible from Guard code;
   not separately quantified by an ablation here.
5. **Nester — strong in duels, inconclusive in full compositions.**
   Support/summons, 75 HP/Energy before free Beetlings; Favor 39.5%, yet
   oppressive base-duel flag. Siege is a duel response. The six-summon
   per-player limit, lifetime and clustered splash constrain scaling.
   All four forms are flagged against more base Nesters; buying more
   bodies and shared summon-cap saturation need separation. Do not
   nerf it from its duel flag or buff it from its Faction score alone.
6. **Shieldbearer — inconclusive, possible poor frontline value.** Tank,
   162.5 HP/Energy, Favor 40.4%; same cost as Bone Brute with half its
   base HP, faster movement and Humans HP Synergy. Archer/Bone Brute/
   Siege/Nester counter its base duel. Champion has a splash niche;
   Bulwark/Fortress/Vanguard are flagged. Contextual HP/support and
   arrival timing matter; a global tank buff is not established.
7. **Bloomkeeper — situational support, not proven unviable.** Healing,
   93.33 HP/Energy, Favor 41.4%; needs damaged allies and frontline
   protection; vulnerable to burst/splash. Solo healing duels cannot
   establish its value. Blossom/Grove/Thornwarden are flagged; Bramble
   retains healing priority. Heal 40→48 improves Favor vs Bot by
   +3.10 pp [1.10,5.13] but does not rescue mono-Plants. Do not interpret
   historical +299 PVE as a generalist-army guarantee.
8. **Hexer — weak, situational control in this coverage.** 75 HP/Energy,
   Favor 36.6%; slow can support ranged allies; many base duel counters
   include Shieldbearer/Archer/Bone Brute/Siege. Withering/Doom are
   flagged; Plague/Pestilence bring splash niches. Its weak-base flag
   appears only when Synergy is removed. Mixed-control utility remains
   insufficiently tested for a buff decision.
9. **Sawbot — potentially unviable as the tested preference, not proven
   useless.** Fast melee DPS, 57.75 HP/Energy, Favor 27.6%, weak-base
   flag; fragile and exposed to ranged/root pressure. Most base armies
   beat it in the 40-Energy duel. Juggernaut adds a distinct HP/splash
   route; Shredder gains a flag without Synergy. It is nevertheless
   heavily purchased by the dominant Machines policy. Investigate that
   contradiction before changing it; do not nerf all Machines.
10. **Rootcaller — inconclusive: weak purchase policy and dangerous
    evolved action denial.** Control, 75 HP/Energy, Favor 31.8%, weak-base
    flag; wants ranged allies and protection, loses many solo duels.
    Deep Roots/Strangle are flagged despite the root-lock fixture;
    Spores/Overgrowth change clustered pressure. Damage 20→24 has no
    detected Favor benefit (−0.22 pp [−1.39,0.98]). A numeric weakness
    does not authorize more root duration. First validate usable counters
    and the existing canon conflict.

Beetlings are effects of Nester: no purchase cost/Evolution/Synergy/Arcana
of their own, tier/branch inherited at hatch. Their capped count, expiring
HP and occupancy must be included in Nester's value, not ranked as an
independently purchasable unit.

## Evolution findings

The legacy neutral matrix flags these 19 forms against their own base
at every 20/40/60-Energy budget: Shieldbearer A1/A2/B1; Bone Brute
A1/A2/B1; Hexer A1/A2; Siege Walker B2; Bloomkeeper A1/A2/B2;
Rootcaller A1/A2; Nester A1/A2/B1/B2; Rampart A2. With bonuses off it
also flags Sawbot A2 and Siege Walker B1 (21/40). Archer T1 and
Bloomkeeper T2 have branch-without-niche flags; bonus-off also adds
Sawbot T2. The complete per-form scores are in the preserved duel output.

These comparisons charge base purchase plus cumulative 2/4 Evolution
costs, and deploy different numbers of bodies. They do not compare T2
incrementally against T1 on the same damaged veteran, healing formation,
position or timing. Grove cannot be judged by a solo-healer mirror and
Rootcaller's attack-denial fixture contradicts a blanket claim of no
utility. No Evolution is declared universally dominated here. Lowering
T2 cost 4→3 in full games raises heavy vs Bot by +1.93 pp [1.03,2.91]
and lowers Bloomkeeper Favor by −2.20 pp [−3.83,−0.56]. A global
Evolution discount is not supported as the next patch.

## Strategy, Faction and Arcana diagnosis

In the exploratory control full pool, `faction-machines` has almost all
Nash weight. Across its 18 matchups it buys 262,872 units: Sawbot 37.81%,
Siege 29.93%, Rampart 16.95%, others 15.31%. It is not a pure Siege army.
The code pursues four living Machines, then switches to Bot; Guard,
survival, splash and policy timing interact. Sawbot's weak Favor row does
not imply it causes the Faction advantage, or that it is irrelevant.

Default full pool's nearest existing response is `favor-siegewalker` at
48.55% vs Machines; Bone Brute Favor scores 43.77%, Saver 33.45%.
The preset screen's best observed response is also Siege Favor with
`ranged=[2,0,2,2,0,0]`, **48.54% [44.34,52.64]**, versus Machines with
Default. This is a near-mirror candidate, **not a verified winning
counter**. No nonredundant adversarial policy was implemented in this
planning audit; that missing coverage is an explicit step of D2. The
current Nash statement is limited to the existing 19 policies.

Plants has no Tank or Ranged base unit; it fields two Supports and a
Control. The mono-Faction policy cannot choose a proper frontline before
reaching level 2; this is a code-level coverage limitation, not proof that
hybrid Plants strategies cannot compete. Machines beats that policy
96.04% in the ablation control. Zeroing Plants regeneration increases
Machines' score only +0.93 pp [0.15,1.76]; boosting Bloomkeeper heal leaves
it 96.04%. Root damage +20% leaves it 96.73%. A Faction-wide buff or
stronger regeneration is not justified as a cure for missing composition.
Test protected Rootcaller/Bloomkeeper hybrids, offer access and timing
before adding a new character or changing the Faction identity.

The ten preset fixtures are Neutral, Default and the eight named presets
already in `arcanas.rs` (generalist duplicates Default intentionally).
Only the row participant changes preset; the opponent is Machines with
Default. This 60-matchup response screen is not a 141² matrix or a test
of all preset-policy combinations. It finds no winning counter; it does
not certify absence of a compulsory preset. Keep D-40 and the existing
141-vs-default historical experiment; do not weaken Arcanas from this
coverage alone.

## Compared proposals and decision

The package comparison uses fresh exploratory seeds `2400000..2400512`,
Default vs Default, the same 19-policy pool, 512 paired seeds per matchup.
Full reports are preserved in `packages.txt`; none is a release candidate.

- **Unchanged control:** Machines 72.5%, Plants 27.8%, heavy 55.0%
  (point-estimate gate pass, not equivalence evidence), duration 115 s,
  conditional comeback 7.92% [7.07,8.83], one-policy Nash Machines.
- **Conservative:** Siege HP 700→560, Bloomkeeper heal 40→48. Machines
  68.6%, Plants 29.7%, heavy **58.6%** (previous pass becomes fail),
  duration 114 s, conditional comeback 8.76% [7.83,9.74]. The point Nash
  becomes almost 100% `favor-siegewalker`; its purchases in this context
  are mostly Archer/Bloomkeeper/frontline, not pure Siege spam.
  **Reject as a winning patch:** modest Faction improvement, unresolved
  concentration and heavy regression; no final confirmation.
- **Aggressive causal alternative:** remove base Siege splash. Machines
  51.9%, Plants 32.2%, Undead **68.4%**, heavy **69.6%**, duration 122 s,
  conditional comeback **5.41% [4.71,6.15]**. Nash becomes almost 100%
  `heavy`, which buys mostly Archer/Bloomkeeper in these games.
  **Reject:** identity loss, new dominance and worse recovery. This was
  an ablation, not a proposed new character design.

Other isolated probes do not solve the identified problem: Siege HP −20%
only lowers Machines-vs-Bot by 3.81 pp; range 6→5.5 changes it −1.56 pp
with an interval including zero; cap 10→8 does not reduce Saver reliably;
Stronghold damage 53→65 actually raises Machines-vs-Bot by 3.00 pp
[1.17,4.83]. Do not infer that every value between those probes behaves
linearly. Full isolated estimates are in `ablations.csv`.

**Recommended smallest next patch: repair the offline experiment, not
activate either tested numeric package.** Then use the corrected tools
for counters, marginal splash/cluster tests, protected Plants hybrids and
incremental Evolution value. No measured candidate here achieves a
healthy meta or warrants a canonical switch. There is no honest “overall
balance improved by X%” result: partial improvements were accompanied by
new/worse failures.

Only the Rootcaller duration conflict/action-denial risk currently points
to a possible mechanic decision; this audit does not establish that
immunity or any particular replacement rule is necessary. A systemic
banking fix is still an open hypothesis. Avoid global purchase cooldown,
army limits, deployment taxes, Interest, blanket Faction buffs/nerfs,
global Evolution discounts, and a new model/training infrastructure.

## Verification, limitations and handover

Production core, client/server source and all existing contracts remain
unchanged. Verification actually executed:

- `cargo fmt --all -- --check`: passed.
- `cargo clippy --offline --workspace -- -D warnings`: passed.
- `cargo test --offline -p tbg-core -p tbg-balance`: 81 passed, zero failed.
- `cargo test --offline --workspace`: balance/core/client checks passed;
  server account socket tests were blocked by the sandbox. Exact error at
  `crates/tbg-server/tests/accounts.rs:46:71`:

  ```text
  called `Result::unwrap()` on an `Err` value: Os { code: 1, kind: PermissionDenied, message: "Operation not permitted" }
  ```

  Eight socket cases failed for that same environment restriction;
  assertions were not changed.
- Resolution: `cargo test --offline -p tbg-server` outside the socket
  sandbox passed **71 tests**, zero failed, one ignored. Together with
  the workspace attempt's 107 non-server tests, all **178 distinct
  executed tests** passed in the appropriate environment. This is not a
  claim that the first workspace command exited successfully.
- The ignored test was `c4b_realtime_server_match_equals_headless_replay`;
  the accelerated C4a server/headless replay test passed. No fresh 1×
  real-clock or browser/reconnect acceptance is claimed for these docs.
- `cargo check --offline -p tbg-client -p tbg-core --target wasm32-unknown-unknown`:
  passed.
- The standalone probe's final release build, `rustfmt --edition 2021
  --check docs/media/p16d-audit/probe.rs`, and `cargo clippy --offline
  --manifest-path /tmp/tbg-competitive-audit/Cargo.toml -- -D warnings`
  (with `CARGO_TARGET_DIR=target`) passed. The first probe build had

  ```text
  error[E0277]: the size for values of type `[[MatchResult; 2]]` cannot be known at compilation time
  ```

  An explicit nested-Vec type resolved inference. This was not a simulation
  error.
- `git diff --check`: passed. The neutral gate table was compared with
  `docs/media/p16c/gate-after.txt` and matched exactly.

> blocked (initial verification, resolved): server socket tests inside the
> sandbox returned `Operation not permitted`. Repeating that configuration
> was stopped; the same tests passed with local socket access outside it.

Human testing must still establish whether players can acquire and execute
responses through the actual Shop, understand losses, recover from waves,
enjoy duration/timing, and find diverse builds. Synthetic bot outcomes
cannot establish fun, skill expression or the eventual human metagame.
No new CPU/tick, targeting, network, live-server memory or phone/browser
performance measurements were made; audit wall time is not a substitute.

P16-D2 reserves fresh discovery/selection/confirmation blocks and requires
same-hardware stress/replay checks for any later runtime proposal. It
includes a short future-content acceptance routine, an exact patch packet,
owner decision, human gates and revert-based rollback. P16-D remains open;
no phase was marked reviewed and P16-F1 is not unblocked by this document.
