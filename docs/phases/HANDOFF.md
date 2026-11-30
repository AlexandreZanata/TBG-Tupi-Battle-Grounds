# Origins handoff — 2026-11-30

This file lets a new executor continue without repeating the audit. Read
it after [AGENTS.md](../../AGENTS.md), then the
[phase status](STATUS.md) and [asset status](../assets/STATUS.md).

## Where the work is

| Item | Value |
| --- | --- |
| Worktree | `/data/tbg-origins-af00` |
| Branch | `phase/origins-game-base`, local only, never pushed |
| Last verified commit | `b421bbae` plus the commit that adds this file |
| Base | `main` at `393bc5fc` (P00 to P06), merged with `phase/origins-server` (P07) |
| Interrupted work | `wip/p08-server-partial` at `fbd81636`: ten server files, 282 insertions, never compiled, tested or reviewed |
| Cargo target | `/data/tbg-origins-af-target`, always with the shared lock and two jobs |

The main checkout of the repository sits on an old Classic branch. Do not
work there.

## Done and verified

- **P07 integrated.** The server contract passed on the merged tree:
  `scripts/origins-db-fixture.sh cargo test --locked -p tbg-world-server --test p07_server_contract -- --test-threads=1`
  reported 2 passed, and `cargo test --locked -p tbg-world-server --lib`
  reported 7 passed.
- **PostgreSQL 19.0** pinned by digest in `compose.origins.yaml`, required
  at server startup, recorded in
  [ADR-0016](../decisions/ADR-0016-postgresql-19.md). The fixture above ran
  on it.
- **Asset Factory** AF00, AF02, AF01 and the Asset Lab base, with three
  fixtures and two blockout placeholders bound to `starter-mount` and
  `forest-creature`. See the [asset report](../assets/phases/AF00-AF09-REPORT.md).
- **CI during beta** runs only the `quality`, `core` and `server` lanes and
  preserves the required `check` job. See
  [ADR-0017](../decisions/ADR-0017-beta-ci.md). The Origins workflow has
  never run on GitHub.
- **Independent review of P05 to P07** with ten findings in
  [the review record](../evidence/P05-P07-REVIEW.md). Only finding 10 is
  resolved.

## Not done

1. **P08 server delta.** P07 already wired the spatial index, hysteresis,
   complete AOI views, 10 Hz production, the replaceable snapshot mailbox
   and pacing. Still missing: effective-threat relevance, reservation
   accounting, AOI and tick metrics, review findings 5, 6 and 7, a shared
   region-number-to-key helper in `tbg-world-core`, and
   `tests/p08_multiplayer_contract.rs` with two real clients. The WIP
   branch may hold a start on findings 5 to 7. Review it before reuse.
2. **P08 client.** Nothing exists. Add transport, synchronization, scene,
   input and HUD modules to `crates/tbg-world-client`, with prediction
   through the core movement rule and remote interpolation.
3. **Review findings 1, 2, 3, 4, 8 and 9.** Findings 2 and 3 block P09 and
   P10 and must land before them.
4. **P09** and **P10**, in that order.
5. **Consolidation**: update the roadmap, phase status, contract states
   and Portuguese phase reports, then push the branch and open the pull
   request. The owner authorized the push and the pull request on
   2026-11-30. Never merge it and never force-push.

The owner's instructions for each phase are in
`/data/downloads/TBG_ORIGINS_ETAPAS_EXECUTAVEIS/prompts-prontos/`
(`P08-multiplayer-aoi.md`, `P09-regioes-recuperacao.md`,
`P10-combate-economia.md`).

## Facts worth keeping

- **Server limits a client must respect**: at most 8 unresolved sequenced
  messages, 2 intentions applied per tick, 30 inbound messages per second,
  resync requests at least one second apart, and 16 handshakes per five
  seconds shared by all loopback clients. Held direction is reset only on
  attach and detach, so send a fresh move after every region begin.
- **Wire v1.0** snapshots carry `region_epoch`, `view_seq`, `server_tick`,
  `last_applied_move_seq`, `last_resolved_client_seq` and entity rows with
  position in centimeters and a facing index. Health, combat, reward and
  pending passage have no wire form yet. A wire revision follows C007.
- **Presentation mapping**: world position is `(x_cm / 100, 0, z_cm / 100)`
  and yaw is the facing index times 45 degrees about +Y. Verified on native
  Linux by the orientation fixture.
- **Bevy 0.20.1** differs from older versions. Copy patterns from
  `crates/tbg-world-client/src/asset_lab/` and from
  `~/.cargo/registry/src/index.crates.io-*/bevy-0.20.1/examples/`.
- **Headless client runs**:
  `xvfb-run -a -s "-screen 0 1280x720x24" <binary> …`. About one run in
  twenty died inside the graphics driver. Rerun on a non-zero exit.
- **Blender** 4.5.17 LTS is installed under the local user's application
  directory and available as `blender` on PATH. The Asset Factory doctor
  verified the bundled glTF exporter and registry on 2026-11-30.
  `TBG_BLENDER` can select a different executable on another host.
- **`issue --dev`** always creates a new character with a 24-hour
  credential. Never print or commit the credential file.
- Other containers and processes on the host belong to other projects.
  Stop only what you started.

## Open owner decisions

1. The license of the Blender-side factory scripts (ART-014).
2. Whether a Classic change may pass the required check unvalidated now
   that its automation is archived.
3. A 6 GB build cache at `/data/tbg-origins-p08-client-target` from an
   interrupted work front can be deleted.
