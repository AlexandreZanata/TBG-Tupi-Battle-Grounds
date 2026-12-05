# TBG Origins execution plan

**Status** — Planned. Awaiting the owner's execution instructions.

Source brief — `PROMPT_TBG_ORIGINS_BASE_E_CONTRATOS.txt`, sections 1–14. This file records the analysis and proposed execution order. Repository instructions in [AGENTS.md](../AGENTS.md), [VALIDATION.md](VALIDATION.md), and the [desktop visual correspondence contract](ui/DESKTOP-UI-CONTRACT.md) govern the current work. Treat phase acceptance criteria and commands below as future work.

## Scope and findings

Preserve the existing game as a playable, recoverable TBG Classic under `legacy/tbg-classic/` while establishing TBG Origins in the root of the same repository. Keep the public Classic service available and isolate the two projects' builds, deployment paths, accounts, data, and runtime directories. Keep original authorship, licenses, and third-party notices. Origins uses an original South American fantasy setting and prehistoric mounts. The foundation covers one shared logical world, two connected regions, one provisional mount, one creature, basic targeted PvE, a durable reward, and a desktop multiplayer flow. Social systems, quests, territories, PvP, public accounts, additional species and regions, and cosmetic monetization without competitive advantage belong to later phases. Mobile is outside the foundation.

| Local observation on 2026-11-30 | Consequence for execution |
| --- | --- |
| `phase/native-linux-windows` is at `a3ef8a82997dd6e23e6f8bd95890d76488e3be27`. Its tracked upstream ref `origin/main` is locally recorded at `b480721d7e62c6eadf432f5dabff7745e35df6a7`. Git reported one commit ahead and 851 behind. | P00 compares the current branch, updated upstream, and verified public releases before choosing a preservation SHA. The cached ref provides local context only. |
| The working tree already contains tracked modifications and untracked paths. The changes include instructions, documentation, and `Cargo.lock`. | Preserve the checkout and use an isolated worktree for execution. Identify any intended local changes explicitly before incorporating them. A tag preserves committed content only. |
| The current root manifest uses `crates/*` and contains `tbg-core`, `tbg-client`, `tbg-server`, and `tbg-balance`. The current `rust-toolchain.toml` selects `stable`. | The Classic workspace, lockfile, and toolchain travel together. P02 verifies and pins the Origins toolchain independently. |
| The current checkout contains CI and Native Linux release workflows. The cached `origin/main` tree also lists Android, backend, static, and web release workflows. The local native workflow has a tag-triggered publication job. | Use the chosen base and current remote configuration when auditing release triggers and required checks. A tag name needs review against actual workflows before any publication. |
| Both local commit trees list `archive/` at the root. Neither tree lists root-level `moba/`. | Keep `archive/` at its current path pending resolution. P00 checks the selected base and known refs for MOBA material and records its location or absence from the inspected scope. |

## Owner decisions and execution gates

- **Start** — The owner's current request covers analysis and this local plan. Begin P00 after the owner directs execution. Use the applicable `phase/` naming convention for the execution branch and isolate it from the present checkout.
- **Preservation base** — Record which source commit represents Classic and how it differs from the last proven public release. If the audit leaves a material choice between preserving different product states, present the options to the owner before freezing the base. Keep independent planning and contract work available while dependent steps wait.
- **Historical archive** — The brief proposes relocating `archive/`, and the current root instructions designate it read-only and forbid importing from, editing, or deleting it. Carry out a relocation only if the owner resolves that conflict explicitly. Otherwise keep it in place, list it in the preservation inventory, and document the resulting layout deviation. Handle any MOBA material separately under the instructions that apply to its actual path.
- **Publication** — The brief proposes publishing a preservation tag and execution branch, then opening a PR. The current root instructions prohibit pushes. Keep refs and commits local until an owner instruction explicitly resolves that prohibition for the intended refs. Before any separately authorized publication, complete the workflow and branch-protection audit. A blocked tag publication can leave a local preservation reference while independent implementation proceeds. Production activation and merge are outside this plan.
- **Platform evidence** — Use Linux as the presentation reference. Maintain a shared client presentation and update the desktop correspondence case and motion matrix with each visual change. Check Windows and desktop web separately during consolidation. Record the exact remaining checks for any platform the environment cannot exercise.

## Phases and acceptance

### P00 — Audit, preservation, and inventory

**Dependency** — Owner direction to execute. Resolve the preservation base before creating its reference or moving tracked files.

- Survey the selected Git state, remotes, worktrees, release refs and available artifacts, manifests, lockfiles, toolchain, assets and licenses, and any local publication scripts. Distinguish code present on the selected base from roadmap plans and deployed behavior. Audit branch, tag, release, `workflow_run`, manual and path triggers, action identities, provenance checks, and external required status checks. Record unknowns without claiming the public release matches the chosen commit.
- Create a new annotated local preservation tag bearing the date and source SHA. Record full source and tag identities and confirm the tag resolves to the selected commit. Evaluate remote recoverability on its own evidence. Record actual availability and recovery steps for LFS objects, external assets, release binaries, and production backups without bringing private data into Git.
- Produce `docs/migration/INVENTORY.md`, a machine-readable manifest, and recovery and publication-risk notes. Record source path, destination, source SHA, content hash, purpose, license, and disposition for each group, with per-file hashes where needed for comparison. Mark local-only material explicitly and preserve the original checkout.
- Acceptance — The preservation reference resolves to the chosen commit, inventory coverage is reviewable, and missing external material or release provenance is recorded. Use read-only Git and hash checks in this phase.

### P01 — Relocate Classic and isolate build and release paths

**Dependency** — P00 source reference and inventory. Apply the owner decision for `archive/` before changing its location.

- Move Classic sources, assets, languages, scripts, manifests, toolchain, lockfile, and scoped instructions with `git mv` where applicable. Separate moves from path and workflow repairs. Preserve startup entry points and the current persistence, dependencies, and gameplay. Document the archived generations and create `legacy/tbg-classic/LEGACY-README.md` with provenance, build and play instructions, and verification status. Exclude caches, `.git`, credentials, and private databases from preserved content.
- Audit workspace resolution, `include_str!`, `include_bytes!`, `build.rs`, `license-file`, globs, asset roots, Trunk, installers, and Git-root discovery. Run Classic Cargo commands from its directory so the intended toolchain resolves. Scope `.cargo`, `.gitignore`, `.gitattributes`, and `.github` deliberately. Keep active workflows at the repository root and label stored historical copies.
- Fix CI paths, filters, local `uses:` references, cache keys, release selection, and artifact identities. Maintain required checks or a compatible aggregator and the checks for provenance, workflow identity, version, schema, and contract. Verify that Origins changes and artifacts cannot publish to Classic destinations. Inspect existing Android automation only for Classic continuity. Keep runtime configuration and preview installations isolated from the Classic service and personal installations.
- Create `docs/migration/REUSE-MATRIX.md` with component, original path, decision, rationale, license, removed coupling, destination, and validation evidence. Use `Keep in Classic`, `Reuse after review`, `Historical reference`, or `Reimplement`. Review reusable tooling, telemetry or protocol patterns, small utilities, assets, and applicable notices. Reimplement the rules for the persistent world and review authentication and release trust separately.
- Acceptance — Verify the manifest against the preservation ref, account for every path and difference, and dry-run relevant path and workflow checks. Queue a focused Classic check and a local Practice/online smoke against isolated data, with a before/after comparison where a useful baseline exists.

### P02 — Decisions, contracts, and a compilable Origins workspace

**Dependency** — P00 findings and the root/legacy layout established by P01. Draft contracts against recorded interfaces before implementing each dependent feature.

- Add five explicit root workspace members and exclude `legacy/tbg-classic`. `tbg-world-core` owns world IDs, simulation, combat, and spatial indexing. `tbg-world-protocol` owns versioned wire types, bounds, errors, and serialization. `tbg-world-server` owns authorization, WebSocket, region scheduling, persistence, and metrics. `tbg-world-client` owns shared Bevy presentation, input, and synchronization. `tbg-world-loadtest` owns synthetic clients using the real protocol. Populate `content/`, `assets/`, `migrations/`, `scripts/`, and `deploy/` as their implementations land.
- Write ADRs for preservation, stack, transport, authority, persistence, AOI, and future region distribution. Verify versions and features against manifests, lockfiles, installed examples, and primary documentation. Choose and pin the supported Rust, Bevy, Axum/Tokio, Serde/Postcard, and PostgreSQL tooling. Evaluate Lightyear against the chosen native/web targets and operational cost before committing to one binary WebSocket stack. Keep the protocol separable from the transport, with WebSocket as the current transport.
- Use a modular server process with one simulation owner per region and bounded handoffs to networking and database tasks. Keep I/O, wall clock, and graphics out of the core. Use explicit ticks, reproducible seeded behavior where verified, and documented integer or fixed-point movement units. Verify the server dependency graph is free of graphics, windowing, audio, and Classic crates. Preserve license and notice attribution in both roots.
- Establish Origins `README.md`, `AGENTS.md`, `docs/GAME-DESIGN.md`, `docs/WORLD-DESIGN.md`, `docs/ARCHITECTURE.md`, `docs/ROADMAP.md`, phase specs, and the contract index. Preserve the applicable validation, review, access, and visual rules when scoping the two `AGENTS.md` files.
- Acceptance — Use workspace metadata and dependency graphs to confirm independent members, manifests, lockfiles, toolchains, and runtime roots. Queue narrowly scoped compilation. Confirm the affected contracts name their invariants and observable acceptance before implementation.

### P03 — Playable movement, sessions, and area of interest

**Dependency** — P02 contracts for identity, time, regions, replication, protocol, sessions, and presentation. Land the minimal PostgreSQL character and development credential schema needed for persistent login in this phase. P04 extends it for checkpoints, handoff, and economy.

- Wire local PostgreSQL, migrations, and the server with Origins-only configuration. Development sessions require an explicit loopback setting and random, verifiable credentials bound to a persistent character. Specify expiry, reconnection, combat disconnect policy, and concurrent-session replacement. Validate session generation when taking commands off the simulation queue and when handling disconnect callbacks.
- Start at 20 Hz simulation and approximately 10 Hz snapshots. Specify tick ordering, Tokio scheduler behavior and bounded recovery, input sequence handling, frame and decode bounds, handshake/version rejection, rate/queue limits, and slow-client timeout. Use bounded FIFO paths for transactional events and coalesce replaceable state before socket writes. A complete AOI snapshot identifies its epoch and entity set so the client can remove entities that leave relevance.
- Index movement, spawn, and despawn in a spatial grid. Define relevance radius, hysteresis, cadence, and priorities. Account for combat relevance, enforce admission under concentration, and keep private state outside replication. Ship one shared mounted presentation, elevated camera, and clear movement feedback with native and desktop web entry points. Interpolate remote movement and use bounded prediction/reconciliation history with acknowledged input for the local character.
- Acceptance — Two authenticated clients in the same region see authoritative movement and AOI entry/exit. Verify version, credential, frame, sequence, and stale-session rejection, reconnection to the same character, and bounded queues. Collect Linux evidence and queue Windows/web observations of the same shared cases.

### P04 — Region handoff, combat, and durable rewards

**Dependency** — P03 sessions, authoritative movement, and AOI. Establish handoff, combat, persistence, economy, and recovery invariants before wiring the flow.

- Connect a small capital and an external region in the same process. Use `Active(source) → Transferring → Active(destination)` with a transfer ID, revision, timeout, invalid-destination handling, retry outcome, and reconnect behavior. Decide when destination persistence and activation are acknowledged. Maintain a single simulation owner, update the spatial index, and reset client prediction and replication state at region changes and teleport boundaries. Specify fencing and recovery for a future multi-host handoff in the contract.
- Add one creature, target selection, and an authoritatively resolved attack with range and cooldown validation. Define minimal spawn, AI, death, respawn, and reward behavior in versioned content. Integers represent progression, currency, and quantities where applicable. Expose only the public state clients need for presentation and play.
- Add bounded asynchronous persistence with field ownership and revision-guarded checkpoints. Record the intended position-loss window and its dependence on successful writes. Derive a stable reward key on the server from the authoritative event, character, and operation. Store the effect and durable idempotency receipt atomically. Retry with matching payload returns the recorded result. Reject conflicting reuse of the key. Document failure before commit, after commit with a lost response, and database unavailability. Acknowledge confirmed economic effects after commit.
- Acceptance — Verify with real PostgreSQL that traversal preserves a single entity and owner, stale checkpoints cannot overwrite newer state, rewards survive restart, a lost response cannot cause another grant, and an unavailable database cannot yield false success. Exercise target, range, and cooldown rejection and both reconnect paths. Inspect motion and attack feedback on the shared client.

### P05 — Consolidation, measurements, and handoff

**Dependency** — P01–P04 integrated, plus access to the environments and any publication authorization necessary for the corresponding checks.

- Finish `docs/PERFORMANCE-BUDGET.md`, `docs/SECURITY.md`, `docs/ASSET-PIPELINE.md`, `docs/DEVELOPMENT.md`, `docs/VALIDATION.md`, `docs/OPERATIONS.md`, and `docs/evidence/`. Record maintenance and draining behavior for the persistent world, checkpoints, pending transactions, shutdown, recovery, and code rollback that preserves newer player progress. Keep metrics private and logs bounded in cardinality and free of credentials. Carry forward the inbound validation, timeouts, rate limits, and TLS requirement for any future public service. Describe compatible glTF/GLB and rendering optimization paths as future work where applicable.
- Provide bot options for count, duration, seed, movement pattern, and scenario. Cover distributed and concentrated movement, region crossings, reconnects, and a slow reader through the same protocol as the client. Prepare 50- and 200-connection profiles for future instructions. After correctness checks, the planned measurement is one local run of up to 25 bots for up to 60 seconds, subject to the owner's execution scope and available resources.
- Record provisional tick objectives of p95 under 20 ms and p99 under 35 ms within a 50 ms tick period. Set and justify limits for memory, connections, entities, AOI, snapshot size, traffic, commands, queues, AI/navigation, and assets. Record commit, hardware, build, scenario, seed, duration, CPU, RSS, traffic, tick percentiles and lateness, AOI, queue peaks, coalesced snapshots, rejects, RTT, and database latency/errors from measurements. Report rendering observations separately from headless load.
- Consolidate one targeted validation pass and publish the evidence locally. Record exact commands for local database setup, migration, credential issue, server, native/web clients, and bots. Review the diff and keep commits logical across relocation, isolation/CI, contracts, implementation, and validation. If publication is authorized and verified safe, publish the intended refs and open a reviewable PR. Report local and remote results in Portuguese.
- Acceptance — Demonstrate the complete playable flow with exact entry points, verify repository preservation and isolation, and record each pass, failure, and pending check with scope and evidence. Leave incomplete platform or environment checks visible in the handoff.

## Contract coverage

Create `docs/contracts/INDEX.md` and `C001-<topic>.md` through `C028-<topic>.md`. Each contract carries ID and version, state, scope and exclusions, data owner, consumers, input/output types, stable invariant IDs, numeric bounds or explicit pending decisions, state transitions, errors, concurrency, security, persistence, compatibility, observable acceptance, code and test paths, evidence, and planned evolution. Use `Draft`, `Accepted`, `Implemented`, `Partially implemented`, or `Verified`. Attach scoped evidence to `Verified`. Keep canonical rules and provisional values in the contracts and link to them from phase docs.

| Required before | Contracts |
| --- | --- |
| P00–P01 preservation and release decisions | C025 Delivery and operations, C026 Validation and agents, C027 Legacy preservation |
| P02 project and dependency decisions | C001 Product and scope, C002 Architecture and dependencies, C014 Content and assets, C028 Privacy and monetization |
| P03 multiplayer loop | C003 Identity and authority, C004 Simulation and time, C005 Regions and navigation, C006 AOI and replication, C007 Wire protocol, C008 Transport and backpressure, C009 Client synchronization, C010 Accounts and sessions, C011 Characters and mounts, C015 Persistence and migrations (local identity first), C022 Rendering and presentation, C023 Security and administration, C024 Observability and capacity |
| P04 gameplay and recovery | C012 Combat and life cycle, C013 Creatures and AI, C015 Persistence and migrations (checkpoints and economy), C016 Inventory and economy, C017 Region handoff, C018 World recovery |
| P05 catalog completion for future features | C019 Social and clans, C020 Quests and events, C021 Territories and PvP. Keep implementation status explicit for these and other future portions of the catalog. |

## Validation and evidence

Apply [VALIDATION.md](VALIDATION.md) per work front. Documentation work uses diff and link checks. Rust work uses package formatting and at most one cached focused compilation per front where appropriate. A designated reviewer consolidates the deduplicated targeted checks on the integrated tree. Each phase spec must name the actual commands and acceptance cases once the relevant files and targets exist. The example below shows a focused compile check for the proposed Origins server binary.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
  env CARGO_BUILD_JOBS=2 cargo check --locked -p tbg-world-server --bin tbg-world-server
```

Respect exit 75, missing lock support, and unavailable cache as deferrals. Preserve running sessions and caches. Keep the full suite and larger load tests outside this execution scope. Within consolidation, group observations so one run can supply evidence across related invariants:

- **Preservation and builds** — Manifest comparison, intentional differences, independent dependency and toolchain resolution, focused Origins server/client and web path checks, and isolated Classic check and smoke. Inspect candidate branch and tag triggers before any authorized publication.
- **Two-client play and desktop visuals** — Login, movement, AOI entry/exit, transfer with a single active owner, PvE, reward feedback, and reconnect. Record Linux reference evidence and separate Windows and desktop-browser evidence, including movement, transitions, and attack timing.
- **Protocol and capacity** — Reject invalid version, frame, credential, sequence, target, range, and old-session control. Check admission and bounded queues with concentration and a slow client, then collect the short bot run if executable.
- **Persistence and failures** — Verify a matching retry after a lost committed response, conflicting reward key rejection, restart with committed progression/reward, expected position checkpoint recovery, stale checkpoint rejection after transfer, and failure during a database outage. Capture evidence from the real PostgreSQL flow.

The final handoff records branch and preservation SHA, commits and PR status where applicable, Classic recovery and play steps, reuse decisions, executable Origins steps, the contract status index, measured results, and exact outstanding validation. Current delivery consists of this local plan.
