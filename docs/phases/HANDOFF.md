# Origins handoff — 2026-11-30

Read [AGENTS.md](../../AGENTS.md), the [phase status](STATUS.md) and the
[asset status](../assets/STATUS.md) before starting the next work front.

| Item | Value |
| --- | --- |
| Worktree | `/data/tbg-origins-af00` |
| Integration branch | `phase/origins-game-base` |
| Verified base | `163fd380` (P08–P10). |
| Desktop client | P11 evidence at `7dd7d42a`; the P13 bundle verifies the integrated client at `66694fd7`. |
| Measured load code | `9290c3a4` (P12 eight-bot run). |
| Model laboratory | `8a20715d` (AF03) and `495ec75e` (Asset Lab). |
| Base | P00–P06 entered `main` at `393bc5fc`. This branch integrates P07 and Asset Factory. |
| Cargo target | `/data/tbg-origins-af-target`, with the shared nonblocking lock and two build jobs |

The main checkout is on an old Classic branch. Keep work in the Origins
worktree. The owner authorized review of the integration branch through
[PR #87](https://github.com/AlexandreZanata/TBG-Tupi-Battle-Grounds/pull/87).
The owner retains the merge decision.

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
- [P11](P11-REPORT.md) adds passage guidance, pointer selection and a
  loopback browser launcher. The Linux and Chrome graphical routes reached a
  durable reward and recovered the same wallet after restart. Windows and
  exact cross-target correspondence remain pending.
- [P12](P12-REPORT.md) adds bounded private metrics and a real WebSocket
  load client. The eight-bot split route recorded four passages and a
  reward in one local run.
- [Asset Factory](../assets/phases/AF03-AF09-ITERATION-REPORT.md) adds three
  original theropod prototypes and an Asset Lab inspection update. The
  published registry also includes three fixtures
  and the starter mount and forest creature placeholders. Blender 4.5.17 LTS
  is available as `blender` under the local user and in the application menu.
  The Asset Factory doctor verified the bundled glTF exporter and registry.
  `TBG_BLENDER` can select a different executable on another host.
- [Beta CI](../decisions/ADR-0017-beta-ci.md) runs `quality`, `core` and
  `server` and requires all three for `check`. Heavy hosted verification
  resumes after the owner confirms release out of beta.

## Owner review

[P13](P13-REPORT.md) consolidated the preview at partial scope. The
[foundation report](../evidence/ORIGINS-FOUNDATION-REPORT.md) reconciles
Classic custody, the 28 contracts and the latest focused checks. The
[desktop contract](../ui/DESKTOP-UI-CONTRACT.md) tracks per-target graphics. The first
[local load run](../evidence/P12-LOCAL-LOAD.md) qualifies only its measured
scenario. AF04 requires owner review of the static prototype silhouette
before proceeding to rigging. [Asset status](../assets/STATUS.md)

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
