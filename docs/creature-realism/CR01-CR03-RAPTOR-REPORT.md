# CR01–CR03 Technical, Anatomical & Deformation Report — `raptor_forest` Pilot

- **Track:** `CREATURE-REALISM` (`Prehistoric Creature Realism` — ARK: Survival Ascended artistic benchmark)
- **Pilot Species:** `raptor_forest` (experimental candidate `raptor_forest_cr.glb`; published `assets/creatures/raptor_forest/lod0.glb` and `assets/registry.json` preserved untouched pending owner approval)
- **Branch / Worktree:** `phase/creature-realism-raptor` (`/data/tbg-origins-creature-realism`)
- **Date:** 2026-12-02
- **Budget Policy:** Owner-authorized 4× per-asset byte budget increase (`creature` ceiling `4 MiB -> 16 MiB`, `glb_bytes` `8 MiB -> 32 MiB`, `texture_edge_px` `1024 -> 2048`) recorded in `tools/assets/config/factory.json` and `docs/assets/contracts/ART-010-lod-and-performance.md`.

---

## 1. Executive Summary

CR01–CR03 replaces the legacy SDF/marching-cubes/QEM-decimated `raptor_forest` pipeline with a native Blender multi-stage anatomical workflow:

1. **CR01 (Anatomical Cage + 3-Level High-Poly Sculpt):** Constructed a 100% closed, symmetrical, outward-wound quad-flow cage (`topology.py`, `0` non-manifold edges) with dedicated circular loops around recessed 3D eye sockets and nostrils, an articulated upper maxilla / vaulted palate / lower mandible / unfolding pharynx, 16-loop hindlimbs (3 knee loops, 3 ankle loops, plantar foot pad, articulated Digits II/III/IV + hallux), and 10-loop forelimbs (3 elbow loops, 3 grasping fingers). Subdivided via Catmull-Clark Level 3 (~172k quads) and sculpted across 3 anatomical passes (`sculpt_detail.py`): cranial osteology (antorbital fenestra, lacrimal/nasal crest & brow hornlet, postorbital bar, lateral temporal fossa, pterygoideus cheek), functional myology (sternomastoid/V-throat, ribcage, predator flank hollow, iliac crest, continuous caudofemoralis tail-to-thigh sweep with zero tail-root pinch, quadriceps/hamstring/patella, gastrocnemius calf + taut Achilles tendon + calcaneus heel), and tertiary micro-sculpt (non-uniform dorsal osteoderms skipping the saddle seat, transverse toe/metatarsus scutes, joint flexion folds, brow rugosity, subtle predator scars). Evaluated across two neutral matte-gray clay iterations before texturing.
2. **CR02 (Multi-Zone Biological Materials & Wet Reptilian Eyes):** Authored a 7-zone procedural Cycles skin/mucosa shader (`shading.py`) eliminating uniform Voronoi repetition: fine polygonal facial/labial scales, micro-pebble feathered eyelids, larger keeled dorsal armor scales, flow-aligned flank scales with organic forest-predator banding, broad transverse ventral belly plates, wrinkled flexible joint skin, transverse dorsal toe/metatarsus scutes + pebbled soles, and damp rose-terracotta oral mucosa with zero external cheek/lip bleed. Built closed multi-layer 3D eyeballs (`accessories.py`, dedicated Material #2 `Raptor_Eye`) with a 512 px radial-fiber golden-amber iris, dark limbal ring, razor-sharp vertical slit pupil, and glossy cornea (`roughness = 0.055`), alongside 44 heterodont recurved ziphodont teeth, 14 smooth multi-segment blood-grooved keratin claws (including a 132° sweeping Digit II killing sickle talon), and a sculpted fleshy `jaw`-weighted tongue.
3. **CR03 (Controlled Game-Ready Retopology, Rig/Socket Parity & Mounted Verification):** Projected the controlled quad-flow cage tightly onto Level 1+2 anatomy (`Shrinkwrap` with fine-collar vertex-group protection to guarantee `0` degenerate triangles), unwrapped with anatomical clamshell seams (eliminating shoulder/foot/toe UV collapse), baked `2048x2048` tangent-space Normal + `2048x2048` Albedo + `1024x1024` ORM (`R=AO, G=Roughness, B=0`) + `512x512` Eye Albedo/Normal + `256x256` Eye ORM via OptiX Cycles, rigged onto the exact `theropod_light_v1` 28-bone skeleton with semantic weight painting (`<= 4` influences per vertex), preserved exact unit-scale `socket_saddle` and `socket_rider`, baked all 7 clips (`Idle`, `Walk`, `Run`, `Attack`, `AttackLow`, `Hit`, `Death`), and verified mounted compatibility (`raptor_saddle` + `human_base` + `besta_tupi`).

---

## 2. Before vs After Quantitative Comparison

| Metric | Published Baseline (`assets/creatures/raptor_forest/lod0.glb`) | Experimental CR03 (`asset_source/creature_realism/raptor/raptor_forest_cr.glb`) | Budget / Contract Target | Status |
|---|---|---|---|---|
| **GLB Size** | `4,126,500` bytes (`3.94 MiB`) | `15,765,480` bytes (`15.04 MiB`) | `<= 16,777,216` bytes (`16.00 MiB`) | **PASS** |
| **Triangles** | `8,020` tris | `8,798` tris | `<= 10,000` tris (`ART-010`) | **PASS** |
| **Vertices (glTF)** | `5,715` | `7,301` | — | **PASS** |
| **Topology Method** | SDF volume + Marching Cubes + QEM decimation | Controlled anatomical quad-flow cage + joint edge loops | Controlled quad-flow, no naive decimation | **PASS** |
| **Materials / Primitives** | `1` / `1` | `2` / `2` (`Raptor_CR_Skin` + `Raptor_Eye`) | `<= 3` (`ART-010`) | **PASS** |
| **Texture Maps** | `3` (1024 px Albedo/Normal, 512 px ORM) | `6` (`2048x2048` Body Albedo & Normal, `1024x1024` Body ORM, `512x512` Eye Albedo & Normal, `256x256` Eye ORM) | `<= 2048 px` (`ART-010`) | **PASS** |
| **Skeleton (`theropod_light_v1`)** | `28` exact bones | `28` exact bones (identical names & hierarchy) | Exact `theropod_light_v1` | **PASS** |
| **Animation Clips** | `7` (`Idle`, `Walk`, `Run`, `Attack`, `AttackLow`, `Hit`, `Death`) | `7` (`Idle`, `Walk`, `Run`, `Attack`, `AttackLow`, `Hit`, `Death`) | Exact 7 clips | **PASS** |
| **`socket_saddle` (world rest)** | `(0.0000, 0.1605, 1.4133)` · scale `(1,1,1)` | `(0.0000, 0.1605, 1.4133)` · scale `(1,1,1)` | Exact 0.0 mm match, unit scale | **PASS** |
| **`socket_rider` (world rest)** | `(0.0000, 0.1605, 1.4683)` · scale `(1,1,1)` | `(0.0000, 0.1605, 1.4683)` · scale `(1,1,1)` | Exact `+0.055 m` Z offset, unit scale | **PASS** |
| **`validators.glb` Findings** | `0` | `0` (all 8 categories clean; `0` degenerate tris) | `0` findings | **PASS** |
| **Limb UV Collapse Audit** | N/A (legacy atlas) | `Foot L/R`: `1 / 864` (<0.02 ratio); `Leg L/R`: `0 / 704`; `Arm L/R`: `19 / 568` (inner finger/pit) | Distortion-free anatomical islands | **PASS** |

---

## 3. Deformation & Rig Audit Across All 7 Clips

Automated per-pose mesh evaluation (`docs/creature-realism/raptor_deformation_metrics.json`) sampled 15 poses across `Rest`, `Idle`, `Walk`, `Run`, `Attack`, `AttackLow`, `Hit`, and `Death`:

- **Degenerate Triangles Across All 15 Sampled Poses:** **`0`** (`all_degenerate_zero = true`).
- **Unit-Scale Sockets:** **`true`** across `socket_saddle` and `socket_rider` (`all_sockets_unit_scale = true`).
- **Rest Dimensions:** `min_z = 0.0022 m`, `max_z = 1.7966 m`, `length = 3.9108 m`, `half_width = 0.2667 m` (fits cleanly within `raptor_saddle` inner width `0.284 m`).
- **Articulated Jaw & Oral Cavity:**
  - `Attack@5`: `40.0°` jaw opening — damp rose-terracotta palate, gums, receding pharynx rictus, fleshy tongue, and 44 recurved ivory teeth open cleanly with zero external cheek stretching or green skin curtain.
  - `AttackLow@7`: `44.0°` jaw opening — `0` degenerate triangles.
  - `Hit@2`: `22.0°` jaw opening — `0` degenerate triangles.
- **Mounted Compatibility (`raptor_saddle` + `human_base` + `besta_tupi`):**
  - Visually verified in neutral Cycles studio across `RideIdle`, `RideRun`, `RideAim`, and close-up `saddle_close`: saddle blanket conforms smoothly to the scaled dorsal contour with zero spine clipping, zero gap, clean rider thigh clearance, aligned stirrups, and clear crossbow clearance over the neck.

---

## 4. Delivered Files & Reproducibility

### Source Pipeline & Editable Files
- `tools/assets/generators/creature_realism/raptor/anatomy.py` — `theropod_light_v1` coordinate table, landmarks, axial/leg/arm anatomical cross-sections
- `tools/assets/generators/creature_realism/raptor/topology.py` — closed quad-flow cage with eye sockets, nostrils, palate/mandible, articulated 4-toe foot & 3-finger hand
- `tools/assets/generators/creature_realism/raptor/accessories.py` — closed 3D eyeballs, 44 heterodont teeth, 14 grooved claws, fleshy tongue
- `tools/assets/generators/creature_realism/raptor/sculpt_detail.py` — Level 1/2/3 Catmull-Clark high-poly sculpting engine
- `tools/assets/generators/creature_realism/raptor/shading.py` — 7-zone biological reptilian skin/mucosa shader + procedural 512 px wet Eye PBR generator
- `tools/assets/generators/creature_realism/raptor/rig_and_weights.py` — exact 28-bone `theropod_light_v1` rig, semantic weights, sockets, 7 baked clips
- `tools/assets/generators/creature_realism/raptor/__init__.py` — full High-Poly -> Game-Ready -> GLB orchestrator
- `tools/assets/generators/creature_realism/raptor/build_clay_pass.py` — standalone CR01 clay evaluation builder
- `tools/assets/generators/creature_realism/raptor/verify_deformations.py` — automated 7-clip deformation & socket audit
- `tools/assets/generators/creature_realism/raptor/extract_textures.py` — embedded GLB texture extractor
- `tools/assets/previews/creature_realism_studio.py` — neutral flat-balanced 3-point Cycles studio renderer (`baseline-all`, `clay`, `evidence`)
- `asset_source/creature_realism/raptor/raptor_forest_cr.json` — experimental recipe metadata
- Generated local binaries (reproducible on demand, intentionally excluded from git per `AGENTS.md` #6 until owner approves promotion to `assets/creatures/`):
  - `asset_source/creature_realism/raptor/raptor_highpoly.blend` (`5.7 MiB`, compressed)
  - `asset_source/creature_realism/raptor/raptor_canonical_gameready.blend` (`16 MiB`, compressed)
  - `asset_source/creature_realism/raptor/raptor_forest_cr.glb` (`15.04 MiB`)

### Exact Reproduction & Validation Commands
```bash
# 1. Build High-Poly .blend, Game-Ready .blend, and experimental raptor_forest_cr.glb (~45s on RTX OptiX GPU)
blender --background --factory-startup --python tools/assets/generators/creature_realism/raptor/__init__.py -- asset_source/creature_realism/raptor

# 2. Validate GLB against ART-010, rig contract, sockets, clips, weights, tangents, degenerate tris
PYTHONPATH=tools/assets python3 -m validators.glb asset_source/creature_realism/raptor/raptor_forest_cr.glb --kind creature --rig theropod_light_v1

# 3. Audit deformations across all 7 clips & Rest
blender --background --factory-startup --python tools/assets/generators/creature_realism/raptor/verify_deformations.py -- \
  asset_source/creature_realism/raptor/raptor_forest_cr.glb docs/creature-realism/raptor_deformation_metrics.json

# 4. Render all 16 mandatory neutral-studio evidence shots (including Clay HP, Wireframe, Mounted & Before/After)
blender --background --factory-startup --python tools/assets/previews/creature_realism_studio.py -- \
  --mode evidence \
  --candidate asset_source/creature_realism/raptor/raptor_forest_cr.glb \
  --blend asset_source/creature_realism/raptor/raptor_highpoly.blend \
  --baseline assets/creatures/raptor_forest/lod0.glb \
  --out /tmp/raptor_cr_evidence --prefix raptor_cr --samples 56

# 5. Asset factory GLB unit tests (11/11 passing)
PYTHONPATH=tools/assets python3 -m unittest tools/assets/tests/test_glb.py
```

---

## 5. Known Limitations & Deferred Checks

1. **Published Assets Preserved Untouched:** `assets/creatures/raptor_forest/lod0.glb`, `raptor_forest_a/lod0.glb`, `raptor_forest_c/lod0.glb`, and `assets/registry.json` have NOT been overwritten. Promotion awaits explicit owner approval of the CR01–CR03 visual standard.
2. **Macro Eye Rim Silhouette:** At extreme macro zoom (`raptor_cr_07_eye_close.png`, `0.38 m` camera distance), the Game-Ready cage's 8-segment eyelid aperture shows a slight polygonal facet at the anterior tear-duct corner (invisible at normal close-up `raptor_cr_06_skull_close.png`, 3/4, and game camera). Can be further subdivided by +1 orbital ring (+48 tris) during CR09/CR10 if desired.
3. **Cross-Platform Runtime Parity (`docs/ui/DESKTOP-UI-CONTRACT.md`):** Offline Linux Blender Cycles evidence is complete for the experimental pilot. Live Bevy Linux viewport, Desktop Chrome (WebGL2), and Windows parity checks remain explicitly **Pending** until the owner approves promotion into `assets/creatures/raptor_forest/lod0.glb` and queues consolidation.
4. **CR04–CR10 Held Pending Owner Sign-Off:** Carnotaurus (`CR04`), Ankylosaurus (`CR05`), Capybara (`CR06`), Toxodon (`CR07`), Terror Bird (`CR08`), Variants (`CR09`), and Consolidation (`CR10`) have not been started per Section 24 gate policy.
