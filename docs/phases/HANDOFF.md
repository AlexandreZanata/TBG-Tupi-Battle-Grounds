# Origins handoff — 2026-11-30

Read [AGENTS.md](../../AGENTS.md), the [phase status](STATUS.md) and the
[asset status](../assets/STATUS.md) before starting the next work front.

| Item | Value |
| --- | --- |
| Worktree | `/data/tbg-origins-af00` |
| Integration branch | `phase/origins-game-base` |
| Verified code | `e3a809d6` (P10 plus the P08–P09 predecessors) |
| Base | P00–P06 entered `main` at `393bc5fc`. This branch integrates P07 and Asset Factory. |
| Cargo target | `/data/tbg-origins-af-target`, with the shared nonblocking lock and two build jobs |

The main checkout is on an old Classic branch. Keep work in the Origins
worktree. The owner authorized the integration branch push and pull request.
The owner retains the merge decision. Keep the branch history intact.

## Completed work

- [P08](P08-REPORT.md) adds two-client synchronization, effective threat
  visibility and bounded transport. Two native Linux windows ran under Xvfb
  and showed authoritative movement. The [review record](../evidence/P05-P07-REVIEW.md)
  tracks the ten findings and their verified resolutions.
- [P09](P09-REPORT.md) verifies both passage directions and restart recovery
  over real WebSocket and PostgreSQL 19. Terminal receipts and location
  revisions fence the old owner.
- [P10](P10-REPORT.md) adds mounted combat, creature behavior, player respawn
  and durable private rewards over the preview wire 1.2 profile.
- [Asset Factory](../assets/phases/AF00-AF09-REPORT.md) supplies three fixtures
  and the starter mount and forest creature placeholders. Blender 4.5.17 LTS
  is available as `blender` under the local user and in the application menu.
  The Asset Factory doctor verified the bundled glTF exporter and registry.
  `TBG_BLENDER` can select a different executable on another host.
- [Beta CI](../decisions/ADR-0017-beta-ci.md) runs `quality`, `core` and
  `server` and requires all three for `check`. Heavy hosted verification
  resumes after the owner confirms release out of beta.

## Next phase

[P11](P11-CLIENT-AND-DESKTOP-PLATFORMS.md) owns the desktop start paths and
complete loop through the UI. Record Linux, Windows and desktop web
observations separately using the [desktop contract](../ui/DESKTOP-UI-CONTRACT.md).
Graphical passage and combat remain pending. Keep P12 load and release
verification in their own scopes.

## Runtime facts

- Keep at most eight unresolved sequenced messages. The server applies up to
  two intentions per tick and accepts up to 30 inbound messages per second.
  Resync requests are at least a second apart. Loopback handshakes share a
  limit of 16 attempts per five seconds.
- The [development guide](../DEVELOPMENT.md) covers issue, startup and controls.
  `issue --dev` creates a new character with a 24-hour credential. Keep the
  credential file private. Send a fresh direction after a region begin.
- World position maps to `(x_cm / 100, 0, z_cm / 100)`. Facing uses 45-degree
  yaw increments about +Y. The orientation fixture passed on native Linux.
- Use Bevy 0.20.1 examples and `crates/tbg-world-client/src/asset_lab/` for
  current patterns. The graphical proof used a 1280×720 Xvfb display.
- Stop only the containers and processes started in the active work front.

## Open owner decisions

1. The license of the Blender-side factory scripts (ART-014).
2. Whether a Classic change may pass the required check unvalidated now
   that its automation is archived.
3. An interrupted front left a 6 GB cache at `/data/tbg-origins-p08-client-target`.
   Deletion remains an owner decision.
