# Character creator polish: live restyle, look history and one skin (2026-12-05)

**Scope** — The character creator's live preview and the parametric body's look on Linux, the visual
reference ([ADR-0047](../decisions/ADR-0047-living-identity.md), [ART-016](../assets/contracts/ART-016-parametric-human.md)).
No game rule, attribute, slider range or catalog value changes. Windows is not verified. Nothing is
deployed.

## What was wrong

| Symptom | Cause |
| --- | --- |
| Every slider, chip or swatch change made the portrait flash with its arms open | A changed look despawned the body scene and spawned it again; the new scene showed its bind pose until the idle clip bound, and the hair and beard blinked off. |
| A look built in the creator could be lost with one click | No history: the only way back was Restore (the preset) or a single Compare snapshot. |
| Heavy bodies carried a lean neck under a broad jaw | The neck target moved only with its own slider; mass, fat and muscle widened the trunk alone. |
| A jagged edge under the jaw and at the nape with the neck slider above about 75, and under the feminine frame | The head patch's skirt runs on hidden inside the neck below the seam. `neck+` and `frame+` moved it through the head model, faster than the neck around it: up to 14 mm out at full `neck+`, 10 mm at full `frame+`. |
| Dry shoulder blades, rib lines and abdominal grooves on fat bodies, and heavy dark patches on their tank top | The atlas bakes the lean canonical's relief into its normals and occlusion; a fat body showed the same relief stretched over soft tissue. |
| The head read as another skin set on the body | The head patch is a painted tile and the body a Cycles bake: shinier (roughness 0.60 against 0.66), twice as grainy and blotchier above the neck. |

## What changed

| Change | Files |
| --- | --- |
| A changed look re-poses the bound body in place: the joints keep their entities and clip, the skins point at the look's inverse binds, aim and IK limb lengths are measured again, the mesh is baked again from the canonical body, and the hair and beard stay until their replacements spawn. A body whose rig data is not loaded yet respawns as before. The creator stage keeps its first look hidden until it is dressed (at most 180 frames). | `appearance/bind.rs`, `appearance/dress.rs`, `appearance/modules.rs`, `menu_scene/mod.rs`, `menu_scene/creator_view.rs` |
| Undo and redo through up to 64 looks: arrows above the view buttons and Ctrl+Z, Ctrl+Shift+Z and Ctrl+Y. A choice is one step; one slider's drag, held arrow key or run of − and + presses is one step. | `launcher/onboarding/creator/{state,action,slider_input,refresh}.rs`, `launcher/onboarding/creator/view/mod.rs` |
| The neck follows the trunk: mass (0.45), fat (0.55) and muscle (0.30) add to the neck slider's weight, which is then clamped to −1…1.3 (the slider alone reaches ±1). Slight trunks keep the slider's neck. | `appearance/shape.rs` |
| Under every body target the head's hidden skirt takes the neck's motion below the seam, blending back to the head's own over 15 mm above it. | `tools/assets/generators/identity/skirt.py`, `identity/body_targets.py`, the rebuilt `identity.bin` |
| Soft bodies fade the baked relief: softness from fat (0.60), mass (0.30) and belly (0.20) above neutral, less muscle (0.35), fades the normal map by up to 60 % and the baked occlusion by up to 50 %, on skin and on the garment over it. | `appearance/material.rs`, `assets/shaders/human_skin.wesl` |
| One skin from scalp to toes: the patch tiles take the body's roughness and grain, the head's blotches fade outside the face, thin occlusion lines on the head close. | `tools/assets/generators/identity/skin.py`, `identity/publish.py`, the rebuilt `assets/characters/identity_human/` |

Measurements of the skin pass are in the [factory evidence](ORIGINS-LIVING-IDENTITY-FACTORY.md#one-skin-across-the-patch-tiles-creator-polish-2026-12-05).

## Captures

Release client, `--asset-lab --asset identity_human --animation idle --look <hex>` under Xvfb on the
RTX 4060 (stills only, never timings), 1280 × 720, the lab's neutral light. Before: the published
`identity_human` of `origin/main` 36917d48 and a client without this branch's shape, shading and skin
changes. After: this branch's client with the rebuilt family. Each sheet
puts before above after.

| Case | Evidence |
| --- | --- |
| Live look change in the lab (neutral → fat with hair): the frame of the change, then 0.02, 0.05, 0.10 and 0.30 s later. The body keeps its idle pose throughout; hair appears once loaded. Logged hands stay at 0.87 to 0.94 m every frame (a bind pose holds them at shoulder height). | [frames](media/origins-creator-polish/live-restyle-frames.jpg) |
| Neck slider at 70, 80, 90 and 100 on the neutral body, front three-quarter | [sweep](media/origins-creator-polish/neck-sweep.jpg) |
| Heavy (mass 100, fat 100, muscle 70, belly 80): neck, jaw and nape from front, side and back | [heavy](media/origins-creator-polish/heavy-neck.jpg) |
| Fat with short hair: neck, back and chest | [neck](media/origins-creator-polish/fat-neck.jpg) · [body](media/origins-creator-polish/fat-body.jpg) |
| Heavy feminine frame with a bun | [femheavy](media/origins-creator-polish/femheavy-neck.jpg) |
| Neutral, palest tone: head and neck skin | [neutral](media/origins-creator-polish/neutral-neck-skin.jpg) |
| Strong (muscle 100): the lean relief stays | [strong](media/origins-creator-polish/strong-body.jpg) |

## Base tank top

Checked on the five builds above, front, side, back and three-quarter:

- No new intersections. The skirt fix removes the jagged edge that the neck and frame targets pushed out
  at the collar line.
- Soft bodies lose the lean sculpt's dark patches on the chest, under the armholes and on the upper
  back (the occlusion and normal fade covers the garment too). Lean and muscular bodies keep them;
  there they read as the muscle under the cloth.
- Unchanged: the step in each armhole hem at the shoulder blade is geometry of the canonical, shared
  by every module's anchors. `muscle+` still folds the tunic at the belt (factory limitation).

## Validation

Work-front mode (`docs/VALIDATION.md`), Linux only, under the shared validation and GPU capture locks.

| Command | Result |
| --- | --- |
| `cargo fmt -p tbg-world-client -- --check` | clean |
| `cargo build --release --locked -p tbg-world-client` (2 jobs) | pass, no warning from the client |
| `cargo test --release --locked -p tbg-world-client --lib -- creator shape material appearance` | 22 passed, 0 failed, 1 ignored |
| `python3 tools/assets/cli.py build identity_human --force` | built (twice: skin pass, then the skirt fix) |
| `python3 tools/assets/cli.py validate identity_human` | passed, 0 findings |
| `python3 tools/assets/cli.py registry --check` | 0 findings, revision 533 |
| `python3 tools/assets/world_surfaces/bake.py` then `--check` | identity atlas tails rebaked; check passes |
| `validators.identity.inspect` on the rebuilt family | `[]` (layout hash, joints, target bounds, anchors) |
| `git diff --check` | clean |

New tests: `creator_history_undoes_and_redoes_each_action_and_folds_a_slider_gesture`,
`heavy_trunks_carry_the_neck_with_them_and_slight_ones_keep_the_slider`,
`soft_bodies_fade_the_lean_relief_and_lean_ones_keep_it`.

## Limitations and pending checks

- **Windows**: not verified. **Desktop web**: deferred with the web phase.
- **Creator screen**: the restyle path was exercised in the Asset Lab (the same `redress_on_change`
  the creator uses); the launcher's creator page was not driven end to end, and its history row has no
  capture yet.
- **Nape**: under a key light from above, the skull's shadow on the neck starts at the head patch's
  jagged edge ([factory evidence](ORIGINS-LIVING-IDENTITY-FACTORY.md#the-heads-skirt-under-body-targets-creator-polish-2026-12-05)).
- **Fat tank top**: what dark shading remains on very fat bodies comes from the shape targets' own
  folds, not the baked texture.
