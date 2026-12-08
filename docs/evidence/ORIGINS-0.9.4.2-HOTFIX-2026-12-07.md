# Origins 0.9.4.2 hotfix: validation evidence (2026-12-07)

Evidence for the 0.9.4.2 hotfix on top of the Chronicles release. It touches contracts
[C007](../contracts/C007-wire-protocol.md) (version-mismatch handling, wire unchanged) and
[C012](../contracts/C012-combat-and-life-cycle.md) (invariant `C012-I06`, respawn destination).

- **Source:** branch `fix/origins-0.9.4.2-hotfix` on top of `52291138` (`main` after PR #196).
  Wire stays **1.33**, catalog revision **30**, migrations through **1021**.
- **Machine:** the owner's workstation (root disk full, builds on `/data`). Every Cargo run took the
  shared validation lock and used two jobs at most; the client was built and tested apart from the
  server. Captures ran on a private Xvfb display with the real client against a real server and a
  fresh `scripts/origins-db-fixture.sh` PostgreSQL.
- **Rule for the numbers below:** a result is listed only if the command next to it produced it on
  this branch. Anything not run is listed under [Not verified](#not-verified).

## 1. Owner requests and what changed

| # | Owner request (2026-12-07) | Change | Where |
| --- | --- | --- | --- |
| 1 | The "client/server version incompatible" screen must tell the player to update, in the game and in the lobby, on a themed background instead of flat blue. | A full-screen update notice with the frontier-at-dusk backdrop, one update button, progress and restart, "Quit game" and, in the lobby, "New version available" with "Not now". It reuses the existing updater and never starts a download by itself. | `desktop_update/gate/`, `game/update_required.rs`, `launcher.rs`, `launcher/input.rs` |
| 2 | Keep the third-person view, but let the player rotate it with the right button and adjust it to taste. | Right-drag orbits and tilts, the wheel zooms, Home resets, and the view is saved in `settings.json` after it rests for one second. A right click that stays put still issues the move or hunt order, now on release. | `game/camera_mode/orbit.rs`, `view.rs`, `preferences.rs`, `input_orders.rs`, `avatar.rs` |
| 3 | Animal names leak out of the map. | The sector line wraps inside its panel instead of overflowing. | `game/map/atlas.rs` |
| 4 | An unarmed rider (claw only) must hold the saddle, not mime a shooting pose. | The local rider on the claw slot gets no weapon entity, no aim target and no shoot, reload or aim layer; the offhand IK target falls back to the saddle horn. | `game/scene/avatars.rs`, `game/locomotion/weapon.rs` |
| 5 | A dead player always returns to the City of Explorers. | `C012-I06` now returns every defeat, PvE or PvP, to Explorer City (the first region with a protected arrival pad), or to the pad it died on when that is inside the city. Only a PvP defeat is shielded on arrival. | `world/lifecycle.rs`, `region/passage.rs` |
| 6 | The default third-person camera looks at what is ahead of the player, like the Dino Storm reference. | The camera sits behind the rider and looks ahead of it, at 27 degrees and 10.5 m, and follows the heading when the player moves or turns. The orbit offset is stored relative to that heading. | `game/camera_mode/chase.rs`, `orbit.rs`, `view.rs` |

## 2. Owner decisions recorded here

- **Respawn:** every defeat returns to Explorer City. Before this release a PvE defeat respawned on
  the pad of the region where it happened. `C012-I06` and its test expectation were updated.
- **Camera defaults (proposed until measured by owner play):** pitch 27 degrees, distance 10.5 m,
  look-ahead 0.28 of the distance, heading follow about one second.
- **Strafing:** pure A or D keeps the camera where it is, so it never circles the rider. W, or a
  diagonal, swings the camera behind the new heading. Click orders and Auto-Farm follow the heading
  fully.
- **The server deploys too.** The respawn rule lives in the server, so this hotfix is not a
  client-only release (the first draft of the notes said it was).

## 3. Commands and results

All commands ran from the worktree with `CARGO_TARGET_DIR=/data/tbg-origins-update-gate-target`.

| Check | Command | Result |
| --- | --- | --- |
| Formatting | `cargo fmt --all -- --check` | Clean. |
| Frame rules | `python3 scripts/check-frame-rules.py` | Exit 0. |
| Client library | `cargo test --locked -p tbg-world-client --lib` | 430 passed, 0 failed, 3 ignored. |
| Core | `cargo test --locked -p tbg-world-core -- --test-threads=2` | 194 passed, 0 failed across 39 test binaries, exit 0. |
| Server build | `cargo check --locked -p tbg-world-server --tests -j2` | Finished, exit 0 (all server test targets compile; the PostgreSQL suites were not run, see Not verified). |

New and changed tests:

| Test module | Tests | Invariant or rule |
| --- | --- | --- |
| `world/respawn_home_tests.rs` | 3: `c012_i06_*` | `C012-I06`: a creature defeat far from the city, a defeat inside the city and a living explorer. |
| `camera_mode/chase/tests.rs` | 10 | Camera behind the heading, hold at rest, follow when moving, strafing is a straight line, frame-rate independence, cut and Home. |
| `camera_mode/orbit/tests.rs` | 13 | Press-frame travel is not a drag, click on release, pitch and zoom limits, wrap, persistence after rest, default view, saved-view clamping. |
| `locomotion/weapon.rs` | 2 | An armed rider aims, shoots and reloads; a rider on the claw slot never raises a weapon layer. |
| `desktop_update/gate/`, `game/update_required.rs` | 9 | Gate state, text and the update-required system. |

The existing cross-region PvP respawn contract tests in `tbg-world-core` keep passing: they exercise
the same `respawn_plan`, `transfer_to` and checkpoint path that a PvE defeat now takes.

## 4. Captures

Real client, private Xvfb display, GPU lock held. Stored as JPEG under
[`docs/media/hotfix-0.9.4.2/`](../media/hotfix-0.9.4.2/).

| File | Shows |
| --- | --- |
| `update-required-game-ptbr.jpg`, `update-required-game-enus.jpg` | The in-game update notice in Portuguese and English against a server on a newer protocol. |
| `update-available-lobby-ptbr.jpg` | The lobby's "New version available" notice. |
| `camera-before-0.9.4.1.jpg` | The previous side-on framing. |
| `camera-default-behind.jpg` | The new default: behind the rider, looking ahead. |
| `camera-orbit-right-drag.jpg`, `camera-low-pitch.jpg`, `camera-zoom-out.jpg` | The orbit after a right-drag, a low tilt and a zoomed-out view. |
| `map-sector-line-wraps.jpg` | The map sector line wrapped inside its panel. |
| `rider-claw-no-weapon.jpg` | A rider on the claw slot holding the saddle, no weapon drawn. |

The camera rows also came from the client's frame trace (`orbit` object per row), which recorded
the behind-heading yaw and the follow weights used above.

## Not verified

- **No live capture of the unarmed attack itself.** The capture fixture has no creature near the
  spawn, and walking to one with the keys was too slow to record. The no-weapon, no-aim result is
  covered by the `weapon.rs` unit tests and the capture of the idle claw rider, not by a recording
  of a claw strike.
- **PvE respawn end to end on the server.** It is proven in `tbg-world-core` (`c012_i06_*`) and by
  reuse of the cross-region path the PvP defeat already takes. The PostgreSQL-backed
  `p10_combat_reward_contract` test that follows a real defeat fails at admission with
  `ProtocolError(Unavailable)` on the base commit too, so this branch did not make it pass. Its
  C012-I06 assertion was updated to expect the capital but it did not execute.
- **Remote riders** were not captured. The local rider reads the authoritative belt
  (`frame.arsenal.armed`). A remote rider's wire `weapon_id` is `NO_WEAPON`, which equals
  `UNARMED_SLOT` (both 255), so the new weapon-layer gate in `weapon.rs` also treats it as
  unarmed. Its aim target and weapon entity were not changed, and no remote claw rider was
  recorded.
- **The launcher-menu update path and the download progress of the gate** were not driven in a
  capture; the notice itself, the lobby notice and the restart text were.
- **Frame time of the new camera** was not measured; the change adds one small system per frame.
