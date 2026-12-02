# ADR-0030: Mounted Character Physics, Two-Bone IK, Dino Storm HUD, Hunter's Bags & Casa da Montaria

- **Status:** Accepted (Linux reference verified; Windows and desktop web pending consolidation)
- **Date:** 2026-12-01
- **Supersedes / Extends:** ADR-0027 (riding/dismount), ADR-0028 (Besta Tupi ranged combat), ADR-0029 (Explorer Outpost), wire v1.6 -> v1.7, content catalog rev 6 -> rev 7

## Context

Explorer Outpost (ADR-0029) shipped a playable lobby, but visual and gameplay inspection highlighted six foundational gaps blocking commercial-grade presentation and feel:

1. **Mount-rider coupling & clipping (MOTION00–MOTION06):** Saddles had no standardized stirrup sockets, the Raptor rear blanket clipped the flexing thigh crest at `Run@6`, mounted riders lacked real-time foot-to-stirrup IK, off-hand foregrip IK, stride-synced `RideWalk`, or spring-damped torso inertia, and weapon layering lacked pelvis/leg masking.
2. **Shooting polish & duplicate projectiles (MOTION07):** Crossbow shots triggered on repeated `ACTION_SHOOT` ticks could spawn duplicate bolts and launched from an approximated offset instead of the live weapon barrel socket after bone propagation.
3. **Authoritative body pass-through (MOTION08–MOTION10):** Characters could walk straight through other live players, parked mounts, and farm creatures, and dismount landing checked only static obstacles rather than occupied live bodies.
4. **Obstructive debug HUD:** The 7-line top-left debug block obscured gameplay instead of presenting a compact Dino Storm-inspired frontier HUD.
5. **No Hunter's Bag inventory or multi-weapon switching:** Players could not inspect 3D-pictured bags or swap between `Besta Tupi`, `Bacamarte de Silex`, and `Carabina de Explorador`.
6. **No Mount Stable ("Casa da Montaria"):** The three Carnotaurus and three Ankylosaurus variants existed in the Asset Factory without an interactive Outpost stable building or authoritative mount-swapping flow.

## Decision

### 1. Standardized Sockets, Clip-Free Saddles & 3D Asset Additions (MOTION01–02)
- Every saddle (`raptor_saddle`, `carnotaurus_saddle`, `ankylosaurus_saddle`) exports canonical unit-scale sockets `socket_seat`, `socket_stirrup_left`, `socket_stirrup_right`, and `socket_saddle_horn`, with per-mount stirrup clearances (`stirrup_x`, `tread_z`, `seat_lift`) and contoured rear blanket tapering (`BLANKET_LIFT = 0.011`) eliminating thigh/flank and `Run@6` hip clipping across Raptor, Carnotaurus, and Ankylosaurus.
- Every weapon (`besta_tupi`, `bacamarte_silex`, `carabina_explorador`) exports `socket_grip_left`, `socket_grip_right`, and `socket_projectile_origin` positioned cleanly below wooden stocks/leather grips so hands brace rather than intersect barrel/stock geometry.
- Added 2 3D Hunter's Bags (`bag_hunter_satchel`, 404 tris; `bag_explorer_pack`, 656 tris), the NE Outpost Mount Stable (`outpost_stable_a`, 3,324 tris), looping `RideWalk` + refined 6-keyframe recoil/recovery `Shoot`/`RideShoot` clips on `human_base`, and 18 Cycles GPU studio 256×256 RGBA portrait PNGs (`assets/ui/icons/*.png`, including 6 species portraits).
- Declarative `MountProfile` table maps Raptor, Carnotaurus, and Ankylosaurus `seat_offset`, torso exclusion capsules, knee pole hints, and secondary motion gains with zero hardcoded species assumptions.

### 2. Real-Time Procedural Animation, Two-Bone IK & Shooting VFX (MOTION03–07, MOTION11–12)
- Explicit `PostUpdate` execution chain after `AnimationSystems` and before `TransformSystems::Propagate`:
  1. `secondary_motion::apply_secondary_motion`: frame-rate-independent critically damped spring-damper (`omega = 14 rad/s`) driven by stride phase, acceleration, turn rate, gait blend, mount scale, and firearm recoil kick, counter-stabilizing neck/head.
  2. `riders::aim_upper_body`: multi-bone smoothed yaw/pitch aim offset across `spine_01..03`, `neck`, and `head` (propagated to remote avatars via `aim_at`).
  3. `ik::solve_rider_ik`: analytical Two-Bone Leg IK planting both boots flush onto live rendered `socket_stirrup_left/right` (with ankle-to-sole lift, `<= 98.5%` reach clamping, and thigh/knee/shin midpoint mount torso exclusion capsule pushout) plus `OffhandTarget` (`WeaponForend` for two-handed aimed rifles/crossbows, `SaddleHorn` otherwise during mounted locomotion/reloading).
- `effects::spawn_from_muzzle_sockets` runs strictly `.after(TransformSystems::Propagate)` so bolts, 4-pellet blunderbuss blasts, carbine slugs, muzzle flashes, gun smoke, and simultaneous mounted bite bursts (`ACTION_DUAL_ATTACK`) originate cleanly, deduplicated permanently by monotonic server `EntityRow::action_seq`.
- 4-tier Animation LOD (`Local`, `Near <= 18 m`, `Mid <= 36 m` half-rate, `Far > 36 m` clip-only) plus `F8` Physical Diagnostic Lab overlay docked beneath the minimap.

### 3. Authoritative Space Blocking, Dual Combat, Loadout Switching & Wire v1.7 (MOTION08–10)
- `tbg-world-core::collision` introduces explicit `CollisionCategory` Space Blocking (`MountedPlayer`, `OnFootPlayer`, `ParkedMount`, `FarmCreature`, `HostileCreature` block each other and `StaticObstacle`; `DecorativeEntity` never blocks) with deterministic integer `sweep_and_slide` (`BODY_MARGIN_CM = 4`, tangential circular shoulder-slide at 82% speed) over `SpatialIndex::nearby`.
- Chokepoint anti-blocking keeps passage triggers, arrival spawn pads, Casa da Montaria yard, and disconnected grace characters deadlock-free.
- Multi-ring dismount landing tests 8 directions across 2 rings for both static walkability and live body clearance.
- **Simultaneous Mounted Dual Combat (`EntityAction::DualAttack = 8`):** `region::combat::resolve_player_plan` evaluates independent `Vitals::next_melee` and `Vitals::next_attack` cooldowns so mounted players attacking inside melee reach strike with both mount and firearm simultaneously (`DualAttack`), fall back cleanly to mount bite (`Strike`) while reloading close-up, or fire ranged-only (`Shoot`) outside melee reach / while dismounted.
- Wire protocol advances from **v1.6 to v1.7**: adds `IntentKind::SelectWeapon { weapon_id }` (`0x07`), `IntentKind::SelectMount { mount_ordinal }` (`0x08`), `ACTION_DUAL_ATTACK = 8`, and per-row `EntityRow::{weapon_id: u8, action_seq: u16}`. Client maps `WireError::Version` to explicit `CloseCause::VersionMismatch`.
- Content catalog advances from **rev 6 to rev 7**: preserves public ordinals `1..=10` unchanged and appends stable mounts `carnotaurus-*` and `ankylosaurus-*` at `11..=16`.

### 4. Dino Storm HUD, Hunter's Bags, Auto-Farm, Casa da Montaria & AI-First Modularization
- Top-left compact brass-framed frontier crest (`296 px`), collapsible `[H]` controls card (hidden by default), top-center target bar (only when targeting), `GlobalZIndex(-10)` world nameplates, bottom-center Evolution/XP ribbon, bottom-left 3D Hunter's Bag icon (`[B]`) with 4-column inventory drawer (`1`/`2`/`3` or click swaps weapons authoritatively), **Auto-Farm** species radar (`game/autofarm/`, 28 m scan, up to 4 3D species portrait cards docked clear above Bag or at `left: 448, bottom: 102` when Bag opens, closing into `DualAttack` melee+ranged range), and NE Casa da Montaria proximity prompt (`[G]`) + 7-dinosaur portrait modal.
- Oversized "king files" across `tbg-world-core`, `tbg-world-server`, and `tbg-world-client` were split by responsibility per `docs/AI-FIRST-ARCHITECTURE.md` (with `//!` module docstrings).

## Consequences

- **Contract test updates:** `adr0027_riding_contract.rs` (`r3` and `r6`) increases on-foot walk ticks (`40 -> 52`, `38 -> 48`) because Space Blocking now smoothly slides the rider around their solid parked mount rather than ghosting through it. Wire contract fixtures advance to `v1_7.hex` and `p06_content_contract.rs` checks `revision == 7` and `public_definition_count == 16` while pinning `1..=10` unchanged.
- **Production deployment gate:** Wire v1.7 is intentionally incompatible with v1.6 clients; production VPS (`tupibg-vps`) serves Explorer Outpost v1.7 after Phase A Linux reference verification (`3b02e0e3`).
- **Measured Linux Reference Telemetry (RTX 4060 Vulkan, 1280×720, release build):** `236.6 FPS` average (`4.23 ms` avg frame), Two-Bone Leg + Hand IK `24.6 µs`, Aim Offset `0.3 µs`, Secondary Motion `1.3 µs`, `0` delayed server ticks.

### 5. Phase B: Gemini Audio Production Pipeline, Zero-`-dev`-Deps Engine, Full Bilingual i18n & Settings Modal
- **Audio generation & mastering pipeline:** `chatgpt-recorder` `tools/game_audio/` authored 63 48 kHz OGG Vorbis assets (`1652.7 KB` total, `<= 5.0 MB` budget) committed under `assets/audio/` + `tools/audio/origins_audio_spec.json`: 2 stereo region loops (`outpost_prehistoric.ogg`, `forest_creepy.ogg`), 27 species/mount attack/death/call SFX, 4 firearm/crossbow/reload SFX, and 30 bilingual `explorer_default` voice barks (`pt-BR` and `en-US` across `idle`, `combat`, `victory`, `mount`, `hurt`, `greeting`).
- **Zero-`-dev`-deps cross-platform engine (`game/audio/`):** Decodes `.ogg` cleanly with pure-Rust `lewton = "=0.10.2"` without enabling `bevy_audio` or `alsa-sys`; runs a 4-bus stereo 48 kHz mixer (`Master`, `Ambient`, `SFX`, `Voice`) with quadratic 28 m spatial attenuation, bounded stereo panning, 2.0 s region crossfades, ambient voice ducking (55% target), and `tanh` soft limiting over runtime-`dlopen` `libpulse-simple.so.0` (Linux), `winmm.dll` (Windows), and Web Audio `AudioContext` + `GainNode`s (`wasm32`).
- **Full bilingual i18n (`pt-BR` / `en-US`), OFL font & persistent Settings modal (`game/i18n/`, `game/settings/`):** Bundles SIL OFL `Liberation Sans` (`assets/ui/fonts/ui_sans.ttf`) for crisp Portuguese diacritics across HUD, Bag, Stable, Auto-Farm, Settings, nameplates, transport alerts, and launcher; detects OS/browser locale by default (`Auto`) and persists language + audio preferences (`settings.json` / `localStorage`) with live UI & voice switching via the `[O]` / `KeyO` modal.
- **Phase B Linux Reference Verification (RTX 4060 Vulkan, debug `--outpost-tour` `phase-b-tour` `01`–`09`):** `Loaded audio manifest (63 cues)`, `avg_fps: 35.2` (`28.44 ms`, IK `579.5 µs`, Aim `9.2 µs`, Sec `29.4 µs` debug build), clean `pt-BR` diacritics and live `en-US` Settings toggle verified across all 9 screenshots; `tbg-world-client --lib` (`47/47` including `game::audio::tests::*`, `game::i18n::tests::*`, `game::settings::tests::*`) and `adr0030_motion_loadout_contract` (`7/7`) pass cleanly.
