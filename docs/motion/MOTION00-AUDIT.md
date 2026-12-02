# MOTION00 — Technical Audit & Baseline

Branch: `phase/origins-motion-hud-arsenal` (branched from Explorer Outpost MVP `5eed4926`)
Scope: Character physics, mounted animation, saddle fit, weapon polish, authoritative Space Blocking, Dino Storm HUD, Hunter's Bags, Arsenal, and Mount Stable (`Casa da Montaria`).

## 1. Existing Architecture & Measured Baseline

### Performance Baseline (Explorer Outpost MVP `5eed4926`, Linux RTX 4060 Vulkan)
- Client frame rate (real GPU tour, 1280×720): **136.9 FPS avg** (**7.30 ms avg** frametime; 600+ frames measured in `tour-metrics.json`).
- Authoritative server (`tbg-world-server` 20 Hz): **0 delayed ticks**, **0 protocol errors**, live PostgreSQL 19.
- Asset Factory (`assets/registry.json`): 45 published assets, **0 validator findings**.

### Audited Files
- Client gameplay & animation:
  - `crates/tbg-world-client/src/game/riders.rs`
  - `crates/tbg-world-client/src/game/locomotion.rs`
  - `crates/tbg-world-client/src/game/avatar.rs`
  - `crates/tbg-world-client/src/game/effects.rs`
  - `crates/tbg-world-client/src/game/mounting.rs`
  - `crates/tbg-world-client/src/game/bodies.rs`
  - `crates/tbg-world-client/src/game/orders.rs`
  - `crates/tbg-world-client/src/game/scene.rs`
  - `crates/tbg-world-client/src/game/hud.rs`
  - `crates/tbg-world-client/src/game/sync.rs`
  - `crates/tbg-world-client/src/assets/{mod,instance,layers}.rs`
- Core authoritative simulation & navigation:
  - `crates/tbg-world-core/src/{region.rs,movement.rs,spatial.rs,entity.rs}`
  - `crates/tbg-world-core/src/region/{combat.rs,riding.rs,progression.rs}`
  - `crates/tbg-world-core/src/navigation/{pilot.rs,grid.rs,walk.rs,body.rs}`
  - `crates/tbg-world-core/src/content/{mod.rs,definition.rs}`
- Wire protocol:
  - `crates/tbg-world-protocol/src/{lib.rs,client.rs,server.rs,codec.rs}` (wire v1.6)
- Blender 4.5 authoring pipeline:
  - `tools/assets/generators/mounting.py`
  - `tools/assets/generators/humanoid/{skeleton.py,motion.py}`
  - `tools/assets/generators/theropod_sr/{__init__.py,skeleton.py}`
  - `tools/assets/generators/carnotaurus/{__init__.py,skeleton.py}`
  - `tools/assets/generators/ankylosaurus/{__init__.py,skeleton.py}`
  - `tools/assets/generators/equipment/{__init__.py,saddle.py,crossbow.py,blunderbuss.py,carbine.py}`
  - `tools/assets/factory/templates.py` & `tools/assets/validators/glb.py`

## 2. Exact Root Causes Identified

### A. Saddle Interpenetration & Hardcoded Single-Mount Assembly
1. `tools/assets/generators/equipment/saddle.py` uses `BLANKET_LIFT = 0.004` (4 mm) and `WIDTH = BARREL_HALF_WIDTH_M + 0.025`. During `Run` and `Attack`, dorsal pitching on `spine_01` and upper-thigh bulging penetrate the saddle blanket and lower leather straps.
2. Saddles do not export `socket_stirrup_left` or `socket_stirrup_right` (or `socket_seat`), so the client cannot query real stirrup world transforms for leg IK.
3. `crates/tbg-world-client/src/game/riders.rs` hardcodes `SADDLE = "raptor_saddle"`, `WEAPON = "besta_tupi"`, `SEAT = Vec3::new(-0.006, 0.835, -0.014)`, and `BASE_SEAT_M = 1.48`, making Carnotaurus, Ankylosaurus, Bacamarte de Silex, and Carabina de Explorador impossible to mount or display accurately without a declarative profile table.
4. Rider and saddle attach as independent siblings on `spine_01` instead of referencing one canonical mount profile and live saddle stirrup sockets.

### B. Static / Disconnected Riding & Unlayered Upper-Body Weapon Clips
1. `riders.rs` switches between `ride_idle` and `ride_run` without a `RideWalk` gait and drives clips from Bevy's global clock instead of synchronizing to the mount's real `stride_phase` (`locomotion.phase`).
2. `assets/layers.rs` only adds `aim`, `shoot`, `reload` to `HUMAN_UPPER_STATES` (omitting `ride_aim`, `ride_shoot`, `ride_reload`) and omits `pelvis` from `BIPED_LEGS`.
3. `riders.rs::pose` plays a single clip at a time via `AnimationTransitions::play`, so aiming, shooting, or reloading while mounted completely replaces `ride_run`, freezing lower-body stride motion and popping legs off the stirrups.
4. `riders.rs::aim_upper_body` rotates only `spine_02` (45%) and `spine_03` (55%) without quaternion smoothing, without distributing twist/pitch to `spine_01`, `neck`, or `head`, and without off-hand weapon IK to `socket_grip_left`.
5. No real-time Two-Bone Leg IK exists to lock the rider's feet into live saddle stirrups or push knees outside the mount torso exclusion volume; no spring-damper secondary motion reacts to gait impulse, acceleration, or turn banking.

### C. Shooting Visuals & Duplicate Projectiles
1. `crates/tbg-world-client/src/game/effects.rs` spawns projectiles from a hardcoded formula (`1.48 * state.scale + forward * 0.55`) rather than the active weapon's live `socket_projectile_origin` after `PostUpdate` pose propagation.
2. In the baseline `04-hunting-farm-pve.png` screenshot, two crossbow bolts appear simultaneously in flight for one shot due to optimistic `local_shot` firing overlapping with server `ACTION_SHOOT` snapshot echo without a monotonic shot sequence or per-action edge guard.
3. `humanoid/motion.py` `Shoot`/`RideShoot` clips have only 4 coarse keyframes and no weapon-specific feel or muzzle flash/smoke VFX distinction across Besta Tupi, Bacamarte de Silex, and Carabina de Explorador.

### D. Missing Authoritative Space Blocking & Incomplete Dismount Validation
1. `crates/tbg-world-core/src/region.rs::integrate_movement` calls `step_movement(&self.definition, ...)`, testing static obstacles and water only; `self.spatial` is never consulted for nearby live players, parked mounts, farm fauna, or hostile creatures, allowing full interpenetration.
2. `crates/tbg-world-core/src/region/riding.rs::landing` probes only three static positions (`left`, `right`, `back`) against `is_walkable` without checking live blocking bodies, so dismounting can land directly inside another player, parked mount, or animal.

### E. HUD Obstruction & Missing Arsenal / Stable Features
1. `crates/tbg-world-client/src/game/hud.rs` renders a large 7+ line dark box at top-left displaying raw debug telemetry (`Server tick ...`) and two permanent lines of control hints over the gameplay view.
2. There is no bottom-left Hunter's Bag UI (`Bolsas de Caçador`), no 3D bag assets or studio icon renders, no weapon switcher for the 3 authored ranged weapons, and no `Casa da Montaria` stable in Explorer Outpost to swap among the 7 authored dinosaur mounts.

## 3. Target Three-Layer Architecture

1. **Authoritative Gameplay Physics (`tbg-world-core`, `tbg-world-protocol`, `tbg-world-server`)**
   - Integer centimeter deterministic Space Blocking matrix + `Sweep and Slide` controller using `SpatialIndex` broad-phase, with chokepoint anti-blocking safeguards and multi-ring occupied-body dismount landing.
   - Authoritative weapon arsenal (`besta-tupi`, `bacamarte-silex`, `carabina-explorador`) and unlocked mount stable catalog (`starter-mount` + 3 `carnotaurus` + 3 `ankylosaurus` appended after ordinal 10) synced over wire v1.7 (`IntentKind::SelectWeapon`, `IntentKind::SelectMount`, plus `weapon_id` and `action_seq` in `EntityRow`).
2. **Visual Character Physics & HUD (`tbg-world-client`)**
   - Declarative `MountProfile` table (`mount_profile.rs`), `MountMotionState` stride-phase sync (`locomotion.rs`), layered masked upper-body weapon actions (`layers.rs`), critically damped spring-damper `SecondaryMotion` (`secondary_motion.rs`), analytical Two-Bone Leg IK + Off-Hand Weapon IK (`ik.rs`), multi-bone smoothed Aim Offset (`riders.rs`), muzzle-socket weapon VFX with monotonic `action_seq` deduplication (`effects.rs`), 4-tier Animation LOD, and `F8` Diagnostic Lab overlay (`diagnostics_overlay.rs`).
   - Sleek Dino Storm-inspired HUD (`hud.rs`), bottom-left 3D-icon Hunter's Bag inventory & weapon switcher (`hunter_bag_ui.rs`), and proximity-triggered `Casa da Montaria` Mount Stable panel (`stable_ui.rs`).
3. **Asset Authoring (`tools/assets/`)**
   - Standardized unit-scale sockets on saddles (`socket_seat`, `socket_stirrup_left`, `socket_stirrup_right`) and weapons (`socket_grip_left`, `socket_grip_right`, `socket_projectile_origin`), contoured clip-free saddle geometry, `RideWalk` + refined shooting/reloading clips, 3 new modular GLB assets (`bag_hunter_satchel`, `bag_explorer_pack`, `outpost_stable_a`), and 12 studio-lit 3D PNG portrait icons (`assets/ui/icons/*.png`).
