# Chronicles of the Frontier: validation evidence (2026-12-07)

Evidence for [ADR-0067](../decisions/ADR-0067-chronicles-of-the-frontier.md), contracts
[C007](../contracts/C007-wire-protocol.md), [C015](../contracts/C015-persistence-and-migrations.md),
[C016](../contracts/C016-economy-and-rewards.md) and [C020](../contracts/C020-world-content.md).

- **Source:** branch `feat/origins-chronicles-of-the-frontier`, 43 commits on top of
  `47590ed2` (`main` before PR #193), with PR #193 merged in. Every number below was produced
  on this branch before it was pushed.
- **Machine:** the owner's workstation (31 GB RAM, root disk full, builds on `/data`). Every
  Cargo run took the shared validation lock and used two jobs at most. Database suites ran one
  per fresh `scripts/origins-db-fixture.sh` PostgreSQL.
- **Rule for the numbers below:** a result is listed only if it was produced by the command
  next to it on this branch. Anything not run is listed under [Not verified](#not-verified).

## 1. What was built

| Area | Where | What |
| --- | --- | --- |
| Engine | `crates/tbg-world-backend/src/quests/` | One pure engine for the live server and the backend prototype (P-01): event index, per-explorer transitions, claim plans, contracts from the server clock, markers. |
| Catalog | `content/backend/quests/` | 167 bilingual quest definitions: 95 main (chapters I to VII), 47 side, 24 contract templates (15 daily, 9 weekly) and 1 prepared. Generated report: [CHRONICLES-CATALOG.md](../city/CHRONICLES-CATALOG.md). |
| Validation | `content/chronicles_validate.rs`, `content/chronicles_world/` | Structure, coin ceilings, objective rules at load; targets, regions, NPCs and charts against the real world content in the backend test suite and `tbg-backend-admin`. |
| Wire 1.33 | `crates/tbg-world-protocol/src/chronicles.rs` | Intent `0x1e Chronicles` and server view `0xa5`. The view carries `now_unix` so countdowns follow the server clock. |
| Persistence | `migrations/backend/1021-chronicles.sql`, `tbg-world-server/src/persistence/chronicles/` | Progress, state and claims (unique per character, quest and occurrence), reserved ground drops. |
| Runtime | `tbg-world-server/src/runtime/chronicles/` | Hooks at the authoritative sites, resident journals, rate-limited intents, durable claims, new explorers start in Beginners' City. |
| Client | `tbg-world-client/src/game/chronicles/` | Journal (`T`), tracker, NPC markers, dialogue, Ancestral Trail (`Y`), audio cues, Aruan. |

## 2. Checks that ran and passed

Commands run from the repository root with `CARGO_TARGET_DIR=/data/tbg-origins-chronicles-target`.

| Check | Command | Result |
| --- | --- | --- |
| Format | `cargo fmt --all -- --check` | pass |
| Frame rules | `python3 scripts/check-frame-rules.py` | pass |
| Manifest, catalog and report | `scripts/refresh-backend-manifest.py --check`, `scripts/refresh-content-catalog.py --check`, `scripts/chronicles-catalog-report.py --check` | pass |
| Protocol, including the byte fixture | `cargo test -p tbg-world-protocol` | pass |
| Core | `cargo test -p tbg-world-core` | pass |
| Chronicles engine and world rules | `cargo test -p tbg-world-backend --test chronicles_engine --test chronicles_world` | see section 4 |
| Server runtime unit tests | `cargo test -p tbg-world-server --lib chronicles` | pass |
| Client | `cargo test -p tbg-world-client --lib` | pass (395 before the clock change; the Chronicles subset passed after it) |
| Real server, real wire client, PostgreSQL | `scripts/origins-db-fixture.sh cargo test -p tbg-world-server --test adr0067_chronicles_pg -- --ignored --test-threads=1` | pass over the shipped content and the shipped Aruan |

The PostgreSQL test covers C-E01 (a new explorer gets the first quest on admission, a
veteran is not re-onboarded), W-01 (stale and future revisions, unknown quests and NPCs,
claims before the objectives, interface floods, NPCs out of reach), C-R01 (coins durable
before the answer, a second claim pays nothing) and reconnecting far from the NPC.

## 3. A regression found and fixed

The first union run of `capacity_benchmark` (1,000 players, 20 regions) failed with
`delayed_ticks_over_50ms = 34`. A release run of the integration branch gave a p95 of
38.9 ms, against 11.8 ms for the base `47590ed2` in release. It was not accepted as timing
noise.

Two causes, both in `tbg-world-backend`:

1. `QuestStore::apply_event` cloned the whole `ChronicleIndex` (all 167 quests) for every
   domain event. Only the backend prototype engine used that path, never the live server.
2. Most engine operations began with `self.content.active().clone()`, a deep copy of the whole
   `BackendCatalog`. That copy already existed on the base, but it became much more expensive
   once the catalog carried 167 bilingual quests.

Fix (commit `b983219e`): `LiveContentManager` keeps revisions behind `Arc`, the engine takes a
shared handle with `active_arc()`, `QuestStore` borrows its index in place and index lookups no
longer allocate a key per event. Behavior and public types are unchanged.

## 4. Benchmark: base against the branch

`cargo test [--release] -p tbg-world-backend --test capacity_benchmark -- --nocapture`, one
run per row, alone under the validation lock. Assertions are the benchmark's own: no tick over
50 ms, economy reconciled, every workload category exercised, p95 under 20 ms.

| Build | Commit | p50 | p95 | p99 | Ticks over 50 ms | Result |
| --- | --- | --- | --- | --- | --- | --- |
| Base, release | `47590ed2` | 9.0 ms | 11.8 ms | 12.1 ms | 0 | pass |
| Base, debug | `47590ed2` | 17.9 ms | 23.5 ms | 26.6 ms | 0 | fails its own p95 < 20 ms |
| Branch before the fix, release | `59bd2340` | 26.7 ms | 38.9 ms | 40.9 ms | 0 | fails p95 < 20 ms |
| Branch before the fix, debug | `59bd2340` | 39.6 ms | 54.8 ms | 55.1 ms | 32 | fails |
| Branch after the fix, release | `b983219e` | 0.2 ms | 5.1 ms | 5.4 ms | 0 | pass |
| Branch after the fix, debug | `b983219e` | 1.2 ms | 9.7 ms | 10.5 ms | 0 | pass |

The branch is now faster than the base in both profiles because the base's per-operation
catalog copy is gone. The base's debug failure is older than this work and is listed here
only for the comparison.

## 5. PostgreSQL suites, branch against base

Each row ran alone in a fresh `scripts/origins-db-fixture.sh` database. A combined run in one
database failed in almost every suite because suites leave rows behind; it is not evidence
either way and is not used here. The base is `47590ed2` in its own worktree and target
directory.

**Pass on the branch**

| Suite | Notes |
| --- | --- |
| `tbg-world-server --test adr0067_chronicles_pg` | Real Aruan flow, and two new explorers beside Aruan who progress and claim independently: wallets +5 each, two rows in `chronicle_claims`. |
| `dino_commerce_pg`, `frontier_forge_pg`, `regional_production_pg`, `resource_market_pg`, `tupi_coins_pg` | `tbg-world-server`. |
| `be25_admin_loopback_pg`, `be25_persistence_pg` | `tbg-world-backend`. |
| `be25_gateway_worker_pg`, `be25_load_ladder_pg` | `tbg-world-server`. Both failed first because they accepted the sample quest `quest_first_hunt`, which the 167 Chronicles definitions replaced. They now accept `ch01_q01_welcome` (commit `fb91102c`) and pass. The load ladder also fails intermittently on the base (23 failed requests of 200 in one base run). |

**Intermittent on both, so not caused by this branch**

- `weaponsmith_pg`: the branch passed 2 of 3 runs and the base 1 of 3. The failures are
  `Busy` answers to a workshop or vault request.
- Login `Busy` on admission: 1 run in 5 on both builds.

**Same failing tests on the base and on the branch**

`hot_runtime`, `living_skies_pg`, `mount_artisan_pg`, `p07_server_contract` (3 tests),
`p08_multiplayer_contract`, `p08_predecessor_contract`, `p09_handoff_contract` (2),
`p10_combat_reward_contract` (2), `preview_accounts` (the branch fails 3 of the base's 4),
`be25_cutover_pg`, `be25_content_extensibility_pg` and the `mount_experience` test in the
server library. These fail on `47590ed2` before any Chronicles code exists, so they are not
regressions of this work and are not fixed here.

`vault_transfers_replay_and_survive_relogin` failed in the branch's full library run and passes
alone on both the branch and the base with the same filter, so that failure is cross-test
contamination.

## 6. Real game, real server

`scripts/origins-hud-shots.py` drives the shipped client against the shipped server, a
disposable PostgreSQL and the real content, on a private display. A new explorer is placed
in Beginners' City beside Aruan with the campaign pending. Images are in
[docs/media/chronicles/](../media/chronicles/).

| Step | Image | What it shows |
| --- | --- | --- |
| Arrive | `real-aruan-lodge-ptbr.png` | Tracker "Fale com Aruan 0/1", `?` marker over the lodge, `[G]` prompt, 0 TC. |
| Talk | `real-aruan-dialogue-ptbr.png` | Aruan's dialogue panel; the server marks the talk objective done ("Pronta: volte para concluir"). |
| Claim | `real-claim-5tc-ptbr.png` | After Enter: wallet 0 TC to 5 TC, "Missão concluída: Bem-vindo à Fronteira +5 TC", trust 5%, and the next quest offered. |
| Journal | `real-journal-ptbr.png` | Journal on `T`: the finished quest ticked, its objective and rewards, the other chapters. |
| Accept | `real-tracker-accepted-ptbr.png` | Second quest accepted: tracker "Abra a mochila 0/1, Abra o mapa 0/1". |

The other images in that folder come from the client with the demo view and are labelled
`demo` in their names.

## 7. CI replay

The 13 steps of the `check` workflow (format, frame rules, registry and bake checks, manifest
and catalog checks, core and protocol contract tests, server and backend `cargo check`, and
the rest) were replayed locally with the validation lock. The final replay on the last commit
is recorded in the pull request; the workflow there is authoritative.

## 8. Release 0.9.4 could not deploy: the previous bundle did not load

PR #194 and the staging PR #195 merged, `origins-release` built and published `origins-v0.9.4` as a
prerelease, and the VPS watcher failed on every six-minute run with `incompatible Origins database or durable
state` right after its `pg_dump`. Each failed run sealed admissions for a few seconds, restored the world and
left it serving release 0.9.3.1.01 (the rollout record stayed `ready` for `fd44ed03`, `account/options`
answered 200). No player was offered 0.9.4: the desktop updater ignores prereleases and the promote workflow
only promotes the version on `main` after the public world reports it ready.

Cause: the installer migrates with the new binary against the previous release's content before it rebinds the
catalog. The new backend loader read every file under `quests/` in the Chronicles shape, so the previous bundle's
sample `starter_quests.json` failed with `unknown field name` and `Hunting::load` returned `Incompatible`.
Nothing in the PostgreSQL log, because no statement failed. The PostgreSQL suites and the benchmark never ran
the installer's three steps over the previous bundle, which is why this was not found before release (it was
listed neither as verified nor as unverified).

Reproduction and fix, on the branch `fix/origins-previous-bundle-compat`, one fresh PostgreSQL per run, previous
content from `git archive fd44ed03 content`:

| Step (new binary) | Before the fix | After the fix |
| --- | --- | --- |
| `migrate` with the previous content | exit 1, `incompatible Origins database or durable state` | exit 0 |
| `rebind-catalog <previous digest>` with the new content | exit 0 | exit 0 |
| `migrate` with the new content | exit 0 | exit 0 |
| `tbg-backend-admin validate-content` on the previous backend bundle | `unknown field name` | `revision=15 ... quests=0` |

The loader now treats a bundle below backend manifest revision 16 as having no quests, and keeps rejecting the
old shape in a revision-16 bundle (`tests/previous_bundle_compat.rs`, two tests, pass). The release that carries
the fix is 0.9.4.1.

Not covered by this rehearsal: production rows (the fix does not depend on them, since the failing step reads
only content and creates no rows) and the live-authority start after the rebind, which the deployment itself
exercises.

## Not verified

- A multi-client run on the integrated build with several simultaneous explorers on the live
  client. The two-explorer PostgreSQL test covers the server side of it.
- The Ancestral Trail on `Y` in the real game: the real run tracked only interface
  objectives, which have no place to point at. The trail is covered by the client tests and
  the demo captures.
- Windows. The client changes use no platform API, but no Windows run was made.
- Live play balance. Coin values, contract caps and trust gains are proposed values (see the
  catalog report); nothing was measured with players.
