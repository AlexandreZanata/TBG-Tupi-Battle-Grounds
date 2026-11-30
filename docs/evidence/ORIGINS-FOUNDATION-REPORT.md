# Origins Technical Preview foundation

**P13 result** — Partial. The local gameplay route is verified on Linux and
desktop Chrome. The recorded scope covers two players, two regions, one
mounted encounter, a durable reward and recovery in one authoritative
process. Windows runtime, exact desktop correspondence, approved gameplay
art and the deferred Classic runtime smoke remain open.

| Review item | Identity |
| --- | --- |
| Integration branch | `phase/origins-game-base` |
| Runtime and packaging inputs | `66694fd71f5d7712227b61ae6016566223a7c865` |
| P13 slow-reader case | `70db8cdd3aa2d3eac89361b4ccba475539188311`; changes only the load contract tests |
| Historical review base | `main` at `393bc5fc18875cfb370292b6057b4af13a993ee6` |
| Owner review | [PR #87](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/pull/87) |
| Input rules | [P13 scope](../phases/P13-CONSOLIDATION.md) · [validation policy](../VALIDATION.md) |

The P00–P12 reports are indexed in [phase status](../phases/STATUS.md).
The reviewed branch includes the five Origins crates, the Asset Factory
and the frozen Classic relocation. P13 reconciled the guides and added
one short correctness case. The preserved gameplay catalog, runtime
defaults and public scope are the ones tested below.

## Classic custody and release boundary

The P13 source audit used `66694fd71f5d7712227b61ae6016566223a7c865`.
The annotated local tag `pre-origins-20261130-51daeee6` and the existing
exact-source `server-51daeee6b887759e6143a556703deed6939244b7` ref resolve
to `51daeee6b887759e6143a556703deed6939244b7`. The preserved tree is
`01e87574c072687fcec711cd68505f4d188b950a`. The manifest SHA-256 remains
`0a0d3818adcffe0a75f572412f5b7176ceb631b83f261fb967d8fff62ba9c488`.

| Criterion | Scope and observed result |
| --- | --- |
| C027-I01, exact tagged source | `git rev-parse 'refs/tags/pre-origins-20261130-51daeee6^{commit}' 'refs/tags/server-51daeee6b887759e6143a556703deed6939244b7^{commit}' '51daeee6^{tree}'` reproduced both source SHAs and the recovery tree. The GitHub tags and historical package checksums remain in the preservation and recovery records. [P00 evidence](P00-CLASSIC-PRESERVATION.md) · [Recovery](../migration/RECOVERY.md) |
| C027-I02 and I03, paths and modes | A `csv.DictReader` comparison of the manifest against `git ls-tree -rz --full-tree` at the source, the pre-archive commit `4a0782b3^`, and `66694fd7` reconciled all 4,026 paths and modes. Source records identify 3,990 distinct blobs. The current mapping has 3,990 unchanged paths, seven workflows with P02 adaptations that match their pre-archive blobs, and 29 documented non-workflow adaptations. The two Cargo profiles are included among the unchanged paths. [P01 mapping](P01-CLASSIC-RELOCATION.md) · [P02 scope](P02-CLASSIC-ISOLATION.md) |
| C027-I03, Classic and historical archive freeze | `git diff --exit-code 4a0782b3 66694fd7 -- legacy/tbg-classic archive LICENSE` passed. `git rev-parse '51daeee6:archive' '66694fd7:archive'` returned `bf1e20d12e1a8de046578fd661a9544b597ea4b8` twice. Root and Classic `LICENSE` retain baseline blob `fec0526fe601e0deb679bb4ab7e974db44def745`. The Classic notice changes only its historical notice link. Classic and MOBA manifests, both lockfiles and the Classic Rust 1.99.0 pin match the baseline. |
| C027-I05, independent workspaces | `cargo metadata --offline --locked --no-deps --format-version 1` passed from the Origins root, `legacy/tbg-classic`, and `legacy/tbg-classic/moba`. Their five, five, and three packages resolve separate roots and default targets. Every Origins package path dependency remains under root `crates/`. The MOBA workspace retains its adjacent Classic `tbg-core` imports. Classic uses scoped `TBG_ADDR`, `TBG_DB`, `TBG_AUTH_ORIGINS`, `TBG_DATA_DIR` settings and SQLite. Origins uses `TBG_ORIGINS_*`, a distinct PostgreSQL fixture, and separate local game and operations listeners. [Development](../DEVELOPMENT.md) |
| C025 and C027-I05, delivery and required status | `git ls-tree -r --name-only 66694fd7 .github/workflows` listed only `ci.yml`. It runs on PRs, pushes to `main`, and explicit validation dispatch. Its permission is `contents: read`. `actionlint -shellcheck= .github/workflows/ci.yml` passed. `scripts/ci-required-checks.py` accepted complete success and rejected missing, extra, skipped, failed, and cancelled lanes. The active gate needs `quality`, `core`, and `server` under beta policy. [Archive decision](../decisions/ADR-0014-origins-only-ci.md) · [Beta CI](../decisions/ADR-0017-beta-ci.md) |
| C027-I04, local Classic web structure | `PYTHONDONTWRITEBYTECODE=1 python3 web/scripts/check.py` from `legacy/tbg-classic` passed 208 landing, 16 public admin, 23 admin app, and 23 admin preview mappings. Generated catalogs passed. The check inspected static assets. |

The path comparison used `planned_p01_path` for ordinary entries and mapped
`.github/<suffix>` to `legacy/tbg-classic/ci/archived-github/<suffix>` for
the seven workflows and two Cargo profiles. All nine destination blobs and
modes matched the former root paths at `4a0782b3^` exactly. The 29 other
adaptations trace to the P01 move/repair, P02 release-scope tooling and docs,
and root Git rules for relocated SQLite and binary model formats. The
additional paths in the frozen trees are `legacy/tbg-classic/LEGACY-README.md`,
`legacy/tbg-classic/scripts/classic_changes.py`, and
`legacy/tbg-classic/ci/archived-github/README.md`.

GitHub's default-branch revision `393bc5fc` still contains the older root
workflow definitions. The backend, browser, static and Android workflows
limit their publishing chain to authorized `main` push events and the owner
opt-in. Native and Android manual promotion additionally require their
dispatch and reviewed artifact gates. The review branch and PR do not
satisfy those publication conditions. The archived definitions, original
allowlists and former release-family scope remain in the audit record.
[Historical release audit](../migration/RELEASE-RISK.md)

The four local package tags for desktop `v0.1.4-colossus.10`, browser, static,
and `android-v0.1.4-colossus.10-android.58` resolve to
`77e6de34c0d28ba0f25f36e04a1003b551932e9d`. The exact-source backend has its
own `51daeee6…` release ref. Use P00 for package attribution, known public
artifact metadata and the original backend digest. Git ref availability and
package identity do not establish which binary a live service is running.
Current production activation and private backup restorability were outside
this review. [Package and recovery inventory](../migration/RECOVERY.md)

### Deferred Classic runtime

The Classic and MOBA target directories were absent. `CARGO_TARGET_DIR` was
unset. The original checkout's target symlink points to absent
`/data/dev/build-cache/TBG-Tupi-Battle-Grounds-target`. The known worktrees and
configured Origins target contained no executable matching `tbg-server` and
`tbg-client` Classic debug/release pair. Under the validation policy, the
Classic entry-point check and Practice/online smoke remain deferred. Run the
focused check from `legacy/tbg-classic` when a matching cache is available.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 cargo check --locked -p tbg-server --bin tbg-server
```

For the runtime check, use the matching Linux server/client and the explicit
loopback address in the Classic guide. Start the server with a new temporary
SQLite file. Use temporary preferences for Practice and separate disposable
guest identities for the two-player online match. Retain the exercised
artifact identities and the result. [Exact local replay steps](../../legacy/tbg-classic/LEGACY-README.md)

## Consolidated checks

### Build, package and local fixtures

The P13 host was Linux x86-64 with Rust 1.99.0. Compilation used the
shared nonblocking lock, the existing target and two build jobs. The
database fixtures used separate disposable PostgreSQL 19 databases. The
predecessor case starts with the initial migration so it runs in its own
fixture. All source and fixture work used the Origins worktree.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p08_predecessor_contract -- --test-threads=1
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server \
      --test p07_server_contract --test p08_multiplayer_contract \
      --test p09_handoff_contract --test p10_combat_reward_contract -- --test-threads=1
  '

flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  bash -ec '
    cargo check --locked -p tbg-world-server --bin tbg-world-server \
      -p tbg-world-loadtest --bin tbg-world-loadtest
    cargo build --locked -p tbg-world-client --bin tbg-world-client
    scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-loadtest \
      --test p12_load_contract -- --test-threads=1
  '

# From crates/tbg-world-client, with Trunk 0.22.1.
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-af-target \
  trunk build --locked --dist /tmp/tbg-p13-web-dist
```

| Criterion and target | Result | Observed boundary |
| --- | --- | --- |
| Linux headless server and load client | Locked binary check passed. | The normal dependency graphs have 106 and 51 distinct names. Both exclude Bevy, window, renderer and audio crates. The load binary excludes the server and PostgreSQL. |
| Native Linux client | Locked binary build passed. | The repo contains the shared renderer, asset registry and native transport. The graphical observations below are separate from this build. |
| Desktop WebAssembly | Trunk/wasm-bindgen 0.2.130 completed. | The debug WASM file is 415,012,711 bytes with SHA-256 `fc48a8b1de375a6b7c048b6dc43e07c7e5c2ce1284463fe2fbb93787612011f8`. |
| Linux PG19 upgrade | `p08_predecessor_contract`: 1 passed in 0.92 s. | Tested the initial migration, upgrade, catalog rebind, permission bounds and writer recovery. |
| Linux PG19 identity and transport | `p07_server_contract`: 4 passed in 10.43 s. | Tested credential rejection, takeover, fenced work, denied malformed or excessive frames, durable location, and world progress during a DB timeout. |
| Linux PG19 multiplayer and AOI | `p08_multiplayer_contract`: 1 passed in 11.27 s. | Tested visibility entry, retention, exit and re-entry with two actual clients. |
| Linux PG19 passage and recovery | `p09_handoff_contract`: 2 passed in 3.28 s. | Tested round trip, admission while pending, one owner, stale checkpoints, terminal receipts, and restart from the stored location. |
| Linux PG19 combat and wallet | `p10_combat_reward_contract`: 3 passed in 16.79 s. | Tested bad target, cooldown and range, one lethal result, durable respawn, exact replay after discarded completion and restart, rejection of conflicting payloads, and rollback without false success. |
| Linux PG19 bounded functional clients | `p12_load_contract`: 3 passed in 15.92 s. | Two clients used the real wire. The new five-second case had a throttled reader and a moving peer in the same region. Both stayed admitted, and the moving peer continued to receive authoritative responses. |

The slow reader limits itself to one frame per 750 ms after admission. The
new case checks ordinary service to the other client at that rate. A kernel
write queue filled to its blocking deadline and concentrated admission at
the 64-character regional limit remain distinct scenarios. The core
concentrated-view fixtures and transport FIFO tests provide evidence at
their own boundaries. The original measured workload remains one run.

Normal `cargo tree --offline --locked -e normal -p <package>` graphs passed
for core, protocol, server and load client. Core and protocol exclude
async, socket, SQL and rendering packages in these graphs. Locked metadata
found exactly five root packages and no path dependency into the Classic
tree. Formatting, diff whitespace, checked-in asset registry revision 16,
canonical gameplay catalog, the fixture shell script syntax and CI syntax
passed. The changed tracked artifact scan found only source and curated
assets among the build-related paths. The largest changed tracked artifact
was a 229,788-byte AF09 capture. No generated Cargo target, Trunk
distribution or local fixture credentials entered this review tree.

### Reused evidence

- The P06 and P10 pure core and content tests include the concentrated-view
  and creature lifecycle cases. The P06, P09 and P10 profile fixtures cover
  golden and malformed codec inputs. Core and protocol sources have no
  changes since the integrated P10 proof. [P06 evidence](P06-FOUNDATION.md)
  · [P10 evidence](P10-COMBAT-REWARD.md)
- The P12 source, manifests, lockfile, content, Compose definition and
  measurement scripts match `9290c3a4`. The same-code run admitted eight
  clients for 45 seconds, completed four passages and one reward, and
  recorded 913 world step samples. Processing p95/p99 upper bounds were
  3/5 ms, scheduling lag was 5/10 ms, and there were zero delayed ticks.
  The server sampled 10.75 MiB peak RSS and used 2.85 CPU seconds.
  Downstream application p95 was 1,010 B/s per client. This result applies
  to the split route on the declared host and build profile.
  [Measurement and exact command](P12-LOCAL-LOAD.md)

### Graphical observations by target

| Target and configuration | Observed outcome | Scope |
| --- | --- | --- |
| Linux x86-64, Xvfb, Vulkan, RTX 4060 | Real P11 movement, two-player visibility, AOI exit, passage, combat, committed reward and wallet recovery. Final native P11 also displayed the two contingency actors when the presentation registry was invalid. | P11 records both route artifacts and the final native fault case. The P13 locked build used the same client code. |
| Chrome 158.0.8127.36, desktop WebGL2, Xvfb | Real P11 first admission, keyboard movement and AOI exit, passage, pointer selection, strike, reward and R recovery. P13 displayed a contingency actor with the invalid registry using the current bundle. | The graphical routes and the separate one-client fault fixture exercise different cases. |
| Native Windows | Shared implementation and local launch instructions. | Windows compiler target and runtime runner were unavailable. |

[Platform commands, source and capture hashes](P11-DESKTOP-PRESENTATION.md)
· [Desktop comparison contract](../ui/DESKTOP-UI-CONTRACT.md)

The P13 Chrome test invalidated only a temporary copy of the presentation
registry and issued a real development credential. The application
connected to Capital and showed the visible magenta actor plus the
unavailable-registry notice. The server admitted one session and sent one
Welcome, one RegionBegin and 43 snapshots. It stopped cleanly. The capture
SHA-256 is `947c1cdad8cf72d1abe78e00d6539ebeac7ebbf4029703935d07c56fede49fc8`.
The source worktree for the browser command was `70db8cdd`. The bundle was
built from the same client sources at `66694fd7`.

```sh
scripts/origins-db-fixture.sh xvfb-run -a -s '-screen 0 1440x900x24' \
  python3 /tmp/tbg-p13-chrome-fallback.tvGCLh/check.py \
    /tmp/tbg-p13-chrome-fallback.tvGCLh
```

The capture and sanitized JSON are in the ignored local evidence directory
`.local/evidence/P13/`. The test collected two browser diagnostics
concerning a missing auxiliary resource and preload integrity. The valid
WebSocket, registry rejection and visible WebGL2 checks passed. The
temporary invalid registry never entered the source or the normal bundle.

## Remaining acceptance

| Gate | Next check or action |
| --- | --- |
| Windows and exact desktop correspondence | On an authorized Windows runner, build `cargo build --locked -p tbg-world-client --bin tbg-world-client --target x86_64-pc-windows-msvc` under its shared build lock. Replay the P11 two-character route and compare matched ticks, frame dimensions, focus states, color and motion against the Linux reference. Include the resized desktop case. |
| Approved visuals | Review the original raptor silhouettes and clear the authored mount and creature assets for gameplay before replacing their current stand-ins. Record the exact registry revisions and model digests, then repeat the affected views. [Asset status](../assets/STATUS.md) |
| Slow-write saturation and peak concentration | Retain the bounded two-client behavior and the pure concentrated-view proof. Authorize a separate real-wire workload before exercising the kernel write deadline or the full regional limit. [Performance budget](../PERFORMANCE-BUDGET.md#p12-scenarios-and-report) |
| Durable recovery | Use an isolated copy to exercise abrupt-process cut points, confirmation age, backup restoration and live revocation of a connected socket. The current evidence covers discarded completion, controlled restart and rejection on the next credential admission. |
| Classic local runtime | Restore access to the matching Classic cache and run the focused check and disposable Practice/online steps in the custody section. Availability and current hosted binaries require a separate check. |
| Further product scope | Review the 50/200 workloads separately. More content, authoring, public registration, progression and items, social and clans, territories, and distributed workers belong to later authorizations. The local Technical Preview precedes those Alpha and production gates. |

## Contract review

The [contract index](../contracts/INDEX.md) retains the canonical states.
The matrix records implementation traces, observed tests and open
requirements for all 28 contracts. The P13 test results above supersede the
earlier fixture results for the selected server targets on the integrated
runtime. A source inspection supports a trace, while verification refers
to the particular recorded test or observation.

| Contract and state | Evidence by implemented invariant | Remaining scope |
| --- | --- | --- |
| [C001](../contracts/C001-product-and-scope.md) · Accepted | I01–I04 have Linux loopback server and disposable PostgreSQL 19 evidence for one authority, reciprocal capital/forest passage, the starter mount, one PvE encounter and one committed reward after retry. Replay and crash/restart cases are in `p09_handoff_contract` and `p10_combat_reward_contract` at `e3a809d6`. I05 has real Linux/Vulkan and Chrome/WebGL2 route observations captured on the P11 working tree and recorded at `7dd7d42a`. I06 has the separate workspace, content, asset registry and Classic custody review. [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) | Windows execution, matched visual/motion parity, approved final art, wider world and public service remain outside the observed route. |
| [C002](../contracts/C002-architecture-and-dependencies.md) · Partially implemented | I01–I04 are dependency boundaries measured from the five locked workspace packages. The host graph commands are `cargo metadata --locked --no-deps --format-version 1` and `cargo tree --locked -e normal -p <package>`. I05–I06 have one-process region handoff and nonblocking owner progress during a real database lock timeout. I07 has client reconciliation and no predicted damage tests. I08 has actual WebSocket admission, movement and reconnect via `p12_load_contract` and the eight-bot run at `9290c3a4`. The load binary reuses only the pure core catalog/position types and bounded wire DTOs. The server dependency belongs to its test fixture. [P06](P06-FOUNDATION.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) · [P12](P12-LOCAL-LOAD.md) | Distributed ownership remains a design and operational gate. |
| [C003](../contracts/C003-identity-and-authority.md) · Partially implemented | I01, I03–I05 have authenticated lease takeover, stale input and late close fencing in `p07_server_contract`, plus generation/lifetime reuse in `p06_core_contract` and the C003 session unit test. I02 and I05 have one owner during destination reservation, fresh epochs and revision-fenced persistence in `p09_handoff_contract`. I06 has invalid lifetime, invalid target and wrong-region rejection in `p10_combat_reward_contract`. The integrated targets ran on Linux with PostgreSQL 19 at `e3a809d6`. [P07](P07-AUTHORITATIVE-SERVER.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) | Evidence covers one authoritative process. |
| [C004](../contracts/C004-simulation-and-time.md) · Partially implemented | I01–I04 have Linux pure fixtures `c004_and_c011_apply_ordered_settings_then_move_once_per_tick` and `c004_rng_and_c013_authored_creature_lifetimes_are_explicit` in `p06_core_contract`, rerun at `e3a809d6`. I05 has the server unit case `overload_preserves_admitted_work_and_resolves_new_requests_in_order` and separate world processing and scheduling-lag samples on Linux at `9290c3a4`. I06 traces through `runtime::Owner::advance` to `RegionState::step` and was exercised by live movement, handoff and combat ordering. [P08](P08-MULTIPLAYER.md) · [P10](P10-COMBAT-REWARD.md) · [P12](P12-LOCAL-LOAD.md) | Tick and work bounds are proposed for the preview. The measured workload did not force synthetic AI saturation or characterize sustained overload. |
| [C005](../contracts/C005-regions-and-navigation.md) · Partially implemented | I01–I02 and I06 have reciprocal geometry and footprint sweeps checked by `p06_content_contract` and `p06_core_contract`. I03–I05 have a real same-socket round trip, destination reservation, typed competing-handoff denial, source visibility while pending, and prior-epoch/revision rejection in `p09_handoff_contract`. The return route worked over real WebSocket and PostgreSQL 19 in the Linux integrated regression at `e3a809d6`. [P06](P06-FOUNDATION.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) | The authored topology covers two regions in one process. |
| [C006](../contracts/C006-aoi-and-replication.md) · Partially implemented | I01–I04 have generation-aware cells, forced threat inclusion, complete views and epoch behavior in `p06_core_contract`, `p08_multiplayer_contract` and native client synchronization tests. The real fixture observed exact 48 m entry and 56 m retention, removal and re-entry. I05 has private reward notices absent for observers in `p10_combat_reward_contract`. I06–I07 have a concentrated pure core fixture, shared reservation limits and fail-closed projection; the live P08 fixture observed ordinary complete rows and aggregate projection metrics. These targets ran on Linux with disposable PostgreSQL 19 at `e3a809d6`. [P08](P08-MULTIPLAYER.md) · [P10](P10-COMBAT-REWARD.md) | Live concentration at the full admission limit and deliberately unrepresentable live projections remain separate evidence. |
| [C007](../contracts/C007-wire-protocol.md) · Partially implemented | I01–I02 and I04–I06 have exact and malformed Linux codec fixtures in `p06_wire_contract`, `p09_wire_contract` and `p10_wire_contract`; the current version is 1.2 and 1.0–1.1 golden bytes remain historical. I03–I08 have real lease binding, epoch barrier, stale and rejected movement watermark, and resync ordering cases in `p07_server_contract`, `p08_multiplayer_contract` and `p09_handoff_contract`. The integrated targets ran at `e3a809d6`; Linux and Chrome consumed the current version in the P11 route. [P07](P07-AUTHORITATIVE-SERVER.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) | Cross-version simultaneous admission and capacity behavior remain outside the tested profile. |
| [C008](../contracts/C008-transport-and-backpressure.md) · Partially implemented | I01 has malformed, incompatible and oversized application/frame/fragment rejection exercised by `p07_server_contract`. I02–I04 and I06 have server transport unit tests for replaceable unsent snapshots, writer-held messages, FIFO deadlines, flushed barriers, heartbeat and snapshot pacing. I05 adds the P13 five-second slow-reader and healthy-peer case. I05 and I07 also have a temporarily paused reader with a progressing peer, lease takeover and typed closure in `p08_multiplayer_contract`, and authority progress during a database timeout in the P12 P07 regression. I08 has measured private replacement, byte, route and error counters at `9290c3a4`. P07–P10 integrated fixtures use Linux, real sockets and PostgreSQL 19 at `e3a809d6`. [P07](P07-AUTHORITATIVE-SERVER.md) · [P08](P08-MULTIPLAYER.md) · [P10](P10-COMBAT-REWARD.md) · [P12](P12-LOCAL-LOAD.md) | The bounded pause does not reach kernel write-buffer saturation. Full deadline/compression permutations and slow-reader capacity remain pending. |
| [C009](../contracts/C009-client-synchronization.md) · Partially implemented | I01–I07 are exercised by `cargo test --locked -p tbg-world-client --lib game::sync::tests -- --test-threads=1` and the P10 game library regressions on Linux at `e3a809d6`. Cases cover complete replacement by generation, holding a delayed remote pose, local receipt and watermark reconciliation, history bounds, epoch reset, queued fresh view ordering and the initial/resync readiness deadline. The Linux/Chrome functional P11 route separately shows a real AOI exit, transfer, combat and wallet recovery. [P08](P08-MULTIPLAYER.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) | Exact correspondence of correction and interpolation at matched render cadences, Windows execution and cross-target motion remain pending. |
| [C010](../contracts/C010-accounts-and-sessions.md) · Partially implemented | I01–I05 have local-only startup, exact Origin, invalid/expired/revoked credential rejection, SHA-256 digest-only identity storage, and real takeover/stale callback fencing in `p07_server_contract` and the identity persistence code. I06 has current and recovered character reconnect in `p07_server_contract`, `p09_handoff_contract` and the Linux/Chrome P11 route. I07 has real disconnected character retention in `p08_multiplayer_contract`, with retained fight/expiry checks in `p10_combat_contract`. The consolidated server fixtures ran on Linux and disposable PostgreSQL 19 at `e3a809d6`; P12 tested post-timeout admission at `9290c3a4`. [P07](P07-AUTHORITATIVE-SERVER.md) · [P08](P08-MULTIPLAYER.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) · [P12](P12-LOCAL-LOAD.md) | The out-of-process revocation fixture exercises the next authentication. It does not demonstrate notification to an already-connected session. |
| [C011](../contracts/C011-characters-and-mounts.md) · Partially implemented | I02–I06 have ordered one-step movement, integer diagonal, neutral controls, stale lease, closed obstacle sweep and facing in `p06_core_contract` and `p06_content_contract`. Local prediction uses the shared core movement API. I01 and I05 additionally have persistent native socket mount hydration, transfer and server-confirmed same-character respawn in P07/P09/P10. I07 has invalid tuning and independent presentation checks through the gameplay catalog and AF01 registry tests. The integrated fixtures ran on Linux at `e3a809d6`. [P06](P06-FOUNDATION.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) | One starter mount and initial tuning were exercised. Alternate mounts, progression and balance validation remain open. |
| [C012](../contracts/C012-combat-and-life-cycle.md) · Partially implemented | I01–I05 have inclusive contact and closed obstacle geometry, invalid target/range/cooldown rejection, ordered competing strikes, one defeat and Busy without spending health/cooldown in the pure `p10_combat_contract` and real `p10_combat_reward_contract`. I06–I07 have player defeat disabling moves, durable checked respawn at the safe pad with a fresh epoch, and retained aggression through detach until expiry. Linux tests and disposable PostgreSQL 19 ran at `e3a809d6`; P11 observed the mounted strike and durable wallet on each tested UI target. [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) | One mount, strike and encounter. Balance, encounter-scale contention and additional combat classes remain pending. |
| [C013](../contracts/C013-creatures-and-ai.md) · Partially implemented | I01 has safe habitat, obstacles, pads and authored tune rejection in `p06_content_contract`, plus entity capacity checks in core. I02–I05 trace to `region/encounter.rs` with spatial candidate perception, stable tie-break/pursuit, bounded steering and return for one encounter slot. P10 demonstrates retained aggression and expiry, and real target/defeat behavior. I06–I07 have exact fresh creature handle and ordinal after respawn, old lifetime retirement and one defeat entitlement in `p10_combat_contract` plus one private PostgreSQL reward. Linux real and pure tests ran at `e3a809d6`. [P06](P06-FOUNDATION.md) · [P10](P10-COMBAT-REWARD.md) | Separate targeted observation of every AI state/fault and synthetic decision saturation remains pending. The eight-bot workload did not qualify population-scale AI behavior. |
| [C014](../contracts/C014-content-and-assets.md) · Partially implemented | I01–I04 have unique typed IDs, checked canonical manifest and file hashes, bounded paths, references, tuning and gameplay-owned geometry in `p06_content_contract` and admission with validated content. P08 predecessor rebind checks dependencies and stored location compatibility under exclusive authority. I05 has AF registry/provenance checks and real native loading of original assets. I06 has mismatched digest rejection in `p07_server_contract` and the separate registry digest used by P11; the measurement input content is unchanged from `9290c3a4` to `66694fd7`. Linux fixtures ran at `e3a809d6`, with P11 actual Linux and Chrome packaging/runtime evidence. [P06](P06-FOUNDATION.md) · [P08 repairs](P08-PREDECESSOR-REPAIRS.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) · [AF03](../assets/evidence/AF03-THEROPOD.md) | Cross-revision gameplay key retirement is not exercised by schema-1's six definitions. The preview has temporary gameplay meshes with provenance. Artistic approval, live content migration and distribution approval remain separate. |
| [C015 Persistence](../contracts/C015-persistence-and-migrations.md) · Partially implemented | I01/I05/I06: `p07_server_contract` on Linux loopback and PostgreSQL 19 checks database/role guards, repeat migrations, credential rejection and recovered identity. `p08_predecessor_contract` at `dbf4f5a7` exercises authentic v1 upgrade, pre-upgrade database rejection, history checksums, permissions, gap and catalog mismatch. I02–I04/I07: the bounded writer and `synchronous_commit=local` are visible in `persistence`; fixtures at `805e6ee1` and `163fd380` show conditional checkpoint, respawn, transfer and reward, including stale writes, dropped completion and unavailable/failed work. [P08 repairs](P08-PREDECESSOR-REPAIRS.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) | Full worker saturation and physical commit-path WAL or connection-loss injection have separate evidence gates. |
| [C016 Economy](../contracts/C016-inventory-and-economy.md) · Partially implemented | I01–I07 in the mounted route: `p10_combat_reward_contract` on Linux/real PG19 at `163fd380` records one winning last hit, private notice, committed wallet+receipt, concurrent exact replay after unused completion and reopen, beneficiary/amount conflicts, stale location isolation, rollback of a denied balance write, and a replay whose historical receipt leaves a later balance intact. `p10_combat_contract` covers denied lethal reservation and the server unit fixture `c016_canonical_v1_defeat_request_bytes` checks canonical bytes. Source inspection shows checked bounds and SQL constraints. [P10](P10-COMBAT-REWARD.md) | Overflow and all payload-field mutation variants lack real PostgreSQL cases. Loss of a solely volatile entitlement has no recovery guarantee. Other inventory/economy operations are outside this route. |
| [C017 Handoff](../contracts/C017-region-handoff.md) · Partially implemented | I01–I03/I07/I08: `p09_handoff_contract` at `805e6ee1` and `163fd380` tests a local PG19-backed round trip under one owner, denial while a row lock keeps admission pending, original route fencing, stale intent rejection, old/returned AOI generations and replacement session. I04–I06: the companion fixture checks invalid placement, atomic revision and receipt, exact replay after unused result, changed payload conflict, terminal abort fencing late commit and stale checkpoints, latest durable placement and restart. The pure core verifies reservation accounting. [P09](P09-HANDOFF.md) | Live admission at a saturated destination, process interruption at every cut point and distributed ownership/failover remain separate. Sequential late arrival after abort is narrower than all possible commit/abort races. |
| [C018 Recovery](../contracts/C018-world-recovery.md) · Partially implemented | I01–I06: the Linux/PG19 fixtures in `p07_server_contract`, `p08_predecessor_contract`, `p09_handoff_contract` and `p10_combat_reward_contract` at `163fd380` cover single-writer exclusion and revocation, catalog/schema checks, committed pose after restart, same-region conflict rehydration with a fresh lifetime, a stale checkpoint that preserves newer storage, restored handoff/reward, and clean and degraded drains. The P11 graphical routes also recovered the recorded wallet after restart. [P07](P07-AUTHORITATIVE-SERVER.md) · [P08 repairs](P08-PREDECESSOR-REPAIRS.md) · [P09](P09-HANDOFF.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) | I07 isolated backup/compatibility restore and approved cutover remain pending. Abrupt crash position-loss age and a process crash between commit and publication were outside the fixture's narrower discarded-completion and controlled restart observations. |
| [C019 Social](../contracts/C019-social-and-clans.md) · Draft | I01–I05 have design-only evidence at `1ea000b2`. The local preview has no chat, roles or membership service. [P05](P05-CONTRACT-REVIEW.md) | Membership, delivery authorization, moderation and private-channel checks belong to a later phase. |
| [C020 Quests/events](../contracts/C020-quests-and-events.md) · Draft | I01–I05 have design-only evidence at `1ea000b2`. The P10 reward belongs to the authoritative encounter under C016. [P05](P05-CONTRACT-REVIEW.md) · [P10](P10-COMBAT-REWARD.md) | Durable quest progress, entitlement, occurrence and schedule tests remain future work. |
| [C021 Territories/PvP](../contracts/C021-territories-and-pvp.md) · Draft | I01–I05 have design-only evidence at `1ea000b2`. `region/combat.rs` restricts the preview attack target to creatures. [P05](P05-CONTRACT-REVIEW.md) · [P10](P10-COMBAT-REWARD.md) | Conflict authority, registration, settlement, operational policy and activation lack implementation evidence. |
| [C022 Presentation](../contracts/C022-rendering-and-presentation.md) · Partially implemented | I01/I03–I06: the shared P11 work integrated at `7dd7d42a` exercised movement, AOI exit, passage, selection, cooldown/strike, receipt and reconnect at 1280×720 under Xvfb, Linux x86-64 Vulkan/RTX 4060 and Chrome 158 WebGL2/ANGLE Intel. Chrome verified pointer targeting with the valid registry. The final native binary displayed the controlled fallback with an invalid registry. The report records input, adapters, registry digest, captures and the pre-fallback scope of the P11 Chrome build. P13 then observed the contingency actor in the current Chrome bundle. [Desktop matrix](../ui/DESKTOP-UI-CONTRACT.md) · [P11](P11-DESKTOP-PRESENTATION.md) | I02 remains open. Exploratory crop pixels differed by up to one channel unit and Chrome showed its focus outline. Windows lacks a verified runner, and matched ticks/motion, resized cases and graphics budgets retain separate requirements. |
| [C023 Security](../contracts/C023-security-and-administration.md) · Partially implemented | I01–I03/I05/I06: Linux loopback/PG19 `p07_server_contract` and `p09_handoff_contract` at `163fd380` show disabled admission, numeric binds and exact Origin, invalid/expired/revoked credentials at next admission, takeover and old work fencing, bounded malformed/oversized input and separate private metrics. P10 shows failed storage cannot grant success. I04: `c024_i01_i03_i04_private_metrics_record_timeout_while_world_progresses` at `9290c3a4` checks a synthetic credential is absent from metrics. [P07](P07-AUTHORITATIVE-SERVER.md) · [P10](P10-COMBAT-REWARD.md) · [P12](P12-LOCAL-LOAD.md) | Active-socket revocation notification, comprehensive log/error redaction verification and public ingress/TLS/abuse/operator authorization are independent gates. |
| [C024 Observability](../contracts/C024-observability-and-capacity.md) · Partially implemented | I01/I03/I04: Linux/PG19 `p07_server_contract` at `9290c3a4` exercises a real PG lock timeout during continued world progress and fixed labels. `metrics::tests` verify bounded percentiles and separate processing/lag. I02/I05: P08 live AOI/transport counters, server transport FIFO/heartbeat/deadline tests, core concentrated view/admission and `p12_load_contract` local caps/movement/reconnect. I06: P12 run at `9290c3a4` verified one split eight-bot route for 45 s, four transfers and one reward, p95/p99 world processing upper bounds 3/5 ms, CPU/RSS, payload and loopback traffic. [P08](P08-MULTIPLAYER.md) · [P12](P12-LOCAL-LOAD.md) | The split route is one dev-profile observation. Kernel slow writes/readers, live peak concentrated admission, AI saturation and 50/200 remain pending. |
| [C025 Delivery](../contracts/C025-delivery-and-operations.md) · Partially implemented | I01–I05: P02's Linux policy tests at `7c2f4a82` checked release selectors and opt-ins. `4a0782b3` archived Classic workflows unchanged under ADR-0014. The beta `ci / check` aggregates three Origins lanes fail-closed. I06: the P12 local evidence records source, lockfile-resolved build context, platform and binary hashes for the exercised server/load run. I07: P07 and P10 fixture observations cover clean/degraded drain and acknowledged commit, and the P12 run reports zero pending durable operations after shutdown. [P02](P02-CLASSIC-ISOLATION.md) · [ADR-0014](../decisions/ADR-0014-origins-only-ci.md) · [ADR-0017](../decisions/ADR-0017-beta-ci.md) · [P10](P10-COMBAT-REWARD.md) · [P12](P12-LOCAL-LOAD.md) | I08 isolated backup, rollback/cutover, production enablement and release provenance/certification are separate gates. Historical checks attach to their exact source runs. |
| [C026 Validation](../contracts/C026-validation-and-agents.md) · Accepted | I01–I05 are evidenced as process by the phase reports and P13 command list. The PG19/socket and separate platform routes identify evidence scopes, and documented scoped Cargo/Trunk commands share the two-job nonblocking lock. Define each claimed result against the observed source/runtime. [Validation](../VALIDATION.md) · [P10](P10-COMBAT-REWARD.md) · [P11](P11-DESKTOP-PRESENTATION.md) · [P12](P12-LOCAL-LOAD.md) | Each new phase needs its own checks. Accepted policy supplies no performance, platform or runtime certification by itself. |
| [C027 Classic custody](../contracts/C027-legacy-preservation.md) · Partially implemented | I01–I03/I05: P00 audited source `51daeee6` and the exact-source backend archive. P01 at `37febd99` verified mode/blob moves, then recorded path exceptions. P02 locally checked archived release interlocks; `4a0782b3` preserved archived Classic automation under ADR-0014. See P13's current custody results separately. [P00](P00-CLASSIC-PRESERVATION.md) · [P01](P01-CLASSIC-RELOCATION.md) · [P02](P02-CLASSIC-ISOLATION.md) · [Recovery](../migration/RECOVERY.md) | I04 matching Classic executable Practice/online, activation/attestations and private backup restoration have separate scopes. Source custody and published package provenance describe different checks. |
| [C028 Privacy/monetization](../contracts/C028-privacy-and-monetization.md) · Draft | I01–I03 have partial local behavior: `p07_server_contract` at `163fd380` verifies server-owned dev attachment and private listener separation, the PG timeout test at `9290c3a4` verifies synthetic credential absence from metrics, and P10 verified private reward notices and observers without wallet receipts. [P07](P07-AUTHORITATIVE-SERVER.md) · [P10](P10-COMBAT-REWARD.md) · [P12](P12-LOCAL-LOAD.md) | I04–I05 and wider I01–I03 remain design for public identity, reports, retention/deletion, export, payments and any future cosmetic entitlements. |
