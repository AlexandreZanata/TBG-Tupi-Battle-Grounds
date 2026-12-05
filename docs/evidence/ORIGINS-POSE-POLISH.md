# Origins Pose Polish (Phase A)

Branch `phase/origins-pose-polish`, stacked on
`phase/origins-rider-rest-diagnosis` (PR #150, `d1e61cf1`). Linux is the visual
reference. Client presentation only: no server logic, combat math, range,
cadence, or wire protocol was altered.

## Scope Completed (Commits)

1. **`ef03dda3`** `fix(client): eliminate 1-frame attachment and camera lag and add pose-timeline probes`
   - Ordered `AssetSystems::BindAttachments.after(riders::equip)` so attached weapons bind to the current frame's socket.
   - Ordered `camera_mode::view::place` in `PostUpdate` after `PoseChainSet` and before `TransformSystems::Propagate` so first-person eyes read this frame's solved head joint.
   - Added `pose_order::pose_chain()` and `pose_order::tests` (schedule-graph ordering verification) plus `--timeline` and `--trace-frames` in Pose Lab.
   - Masked first-person `Look.blend > 0.75` head geometry cleanly.
2. **`c2a9c1e1`** `fix(assets): clear free left hand from left thigh across all six humanoid clips`
   - Updated `tools/assets/humanoid/motion.py` and rebuilt/validated all six humanoid GLBs (`human_base`, `frontier_soldier`, `relic_scout`, `farmer_carter`, `farmer_grower`, `farmer_storekeeper`) so the free left arm clears the thigh cleanly across rest clips.
3. **`5ce44b33`** `fix(ik): unify primary-arm and pelvis-anchored handover transitions`
   - Unified primary-arm fading (`PALM_FADE_JOINTS`), pelvis-anchored handover curves, and added `tools/assets/previews/transition_probe.py` alongside `ik` transition-clock unit tests.
4. **`9110857d`** `fix(presentation): clear standing low-port, ankylosaurus mount and transition snaps`
   - Added `MountProfile::upper_torso_capsule()` for Ankylosaurus (`(0, -0.38, -0.24)..(0, -0.36, 0.24), r=0.405`) so arms/weapons clear the dorsal carapace while legs preserve `torso_capsule()` (`r=0.475`).
   - Removed `.filter(|_| stroke.is_none())` in `hand_ik::forend()`, increased `HANDOVER_S` and `CARRY_IN_S` to `0.45 s`, updated `SADDLE_ELBOW_POLE` to `(0.72, -0.52, -0.45)`, tightened `Thorax | Abdomen` allowance (`0.03 -> 0.024`), and tuned standing low-port / bow carries (`bow.support_elbow = [-0.86, 0.18, -0.48]`, `arco-longo-ipe.overrides.rest.mounted.idle` restored to forward-limb clearance).
   - Closed shoulder-cut boundaries in `tools/assets/previews/rest_clearance.py` (`cap_boundary`) so 3-ray parity stays exact (`open_parts == 0`).

## Measured Verification

All QA artifacts live outside the repository under `~/tbg-qa/phase-a/`:

- **Standing rest sweep (`~/tbg-qa/phase-a/v3-rest/standing-summary.json`, 81 reports):**
  All six humanoids unarmed plus all three playable explorers (`human_base`, `relic_scout`, `frontier_soldier`) across all seven weapons (`idle`, `walk`, `run`):
  - **0 arm violations** (`> 15 mm`); worst arm depth across all 81 reports: `9.4 mm` (`farmer_carter` unarmed idle left upper arm).
  - Minimum weapon-to-head gap: `0.203 m` (`>= 0.15 m`).
  - Known minor weapon-to-grip edge touches (`frontier_soldier` standing): `bacamarte_silex` `8.2 mm` (idle) / `8.8 mm` (walk) into `arm_l`, `besta_tupi` `10.3 mm` (idle) into `arm_r`.
- **Seated rest sweep (`~/tbg-qa/phase-a/v3-rest/seated-summary.json`, 216 reports + 2-pose `arco_longo_ipe` spot check):**
  Three playable explorers × 3 mounts (`raptor_forest`, `carnotaurus_forest`, `ankylosaurus_moss`) × 7 weapons + unarmed:
  - `human_base` (72 reports): max arm body depth `5.0 mm`, max arm mount depth `0.0 mm`; non-`arco_longo_ipe` weapon max `1.2 mm` body / `0.0 mm` mount.
  - `relic_scout` (72 reports): max arm body depth `0.0 mm`, max arm mount depth `0.0 mm`; non-`arco_longo_ipe` weapon max `1.9 mm` body / `0.0 mm` mount.
  - **`arco_longo_ipe` post-fix spot check (`~/tbg-qa/phase-a/arco-spot/summary_left.md`, `--attach weapon_left=arco_longo_ipe --animation ride_idle`):**
    - `human_base` on `raptor_forest`: `arm_l = 0.0 mm`, `arm_r = 0.0 mm`, `weapon = 0.1 mm` body, `mount = 0.0 mm`.
    - `human_base` on `ankylosaurus_moss`: `arm_l = 0.0 mm`, `arm_r = 0.0 mm`, `weapon = 0.1 mm` body, `mount = 0.0 mm`.
  - **Known residual (`frontier_soldier` seated):** `arm_l` on `SaddleHorn` measures `14.9–19.0 mm` upper-arm overlap against forward chest armor because the soldier's `proxies.json` `chest_l` capsule sits behind the front cuirass bulge; all mount depths on `frontier_soldier` (excluding the pre-fix `arco_longo_ipe` entry) are `0.0 mm` and weapon depths are `<= 1.4 mm`.
- **Transition sweep (`~/tbg-qa/phase-a/v3-transitions/summary.json`, 144 transitions):**
  Three explorers × 4 weapon families × standing & seated (`rest_to_aim`, `aim_to_shot`, `shot_to_reload`, `reload_to_rest`, `rest_to_run`, `run_to_rest`):
  - `mount_depth_mm_max = 0.0 mm` across all 144 transitions.
  - Across all 108 non-`carabina_explorador` transitions: `weapon_palm_gap_mm_max <= 1.93 mm` (during `carabina_explorador` reload, the primary hand intentionally releases the stock to pouch/ramrod).
  - Known transient residual during handover blends: `arco_longo_ipe`, `pistola_silex_dupla`, and `besta_tupi` show `15.4–58.4 mm` transient `arm_depth_mm_max_out_of_stroke`.

## Automated Validation

- Formatted and built Linux release binary under shared validation lock:
  `flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-fidelity-target cargo build --release -p tbg-world-client --bin tbg-world-client` (exit 0).
- Targeted release unit-test suite after final edit:
  ```bash
  flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" \
    env CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=/data/tbg-origins-fidelity-target \
    cargo test --release -p tbg-world-client --lib -- \
    game::ik:: game::presentation:: game::living:: game::pose_order:: game::camera_mode:: game::riders::
  ```
  Result: **66 passed, 0 failed, 0 warnings** (`146 filtered out`).
- Deferred per owner direction (`2026-12-03` desktop milestone + request to finalize without further Pose Lab sweeps): Windows parity verification, web/WASM phase, full 216-case seated rerun after `arco-longo-ipe` one-line fix (covered by the 2-pose `raptor_forest` + `ankylosaurus_moss` spot check), and live gameplay video capture loops.
