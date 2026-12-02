# CR00 — Baseline Audit of All Six Existing Creature Families

**Track:** `CREATURE-REALISM` (Artistic Refinement — Blender / Asset Factory only)  
**Date:** 2026-12-02  
**Lighting / Studio:** Neutral flat-balanced 3-point Cycles studio (AgX Medium Contrast, grey backdrop, matte neutral floor — no dramatic hiding shadows).  
**4x Asset Budget Upgrade:** Applied in `tools/assets/config/factory.json` and `docs/assets/contracts/ART-010-lod-and-performance.md` (`creature`/`character`/`environment` `asset_bytes`: 4 MiB -> 16 MiB; `equipment`: 384 KiB -> 1.5 MiB; `fixture`: 64 KiB -> 256 KiB; global `glb_bytes`: 8 MiB -> 32 MiB; `texture_edge_px`: 1024 -> 2048).

---

## Executive Diagnosis (All 6 Existing Families)

All six published creature families (`raptor_*`, `carnotaurus_*`, `ankylosaurus_*`, `capybara*`, `toxodon*`, `terror_bird*`) currently share the same procedural SDF + OpenVDB + blind QEM decimation (`DECIMATE` Collapse) + 1024 px shader-bake pipeline. While functionally sound (rigs, clips, mounting sockets, and validators pass), neutral studio inspection reveals recurring artistic bottlenecks across every family:

1. **Primitive Silhouette & Blobby Transitions:** Torso, skull, and limb masses read as smooth blended ellipsoids/cones with visible pinches at pelvis-to-tail and neck-to-skull junctions.
2. **Painted-Dot Eyes Without Orbital Anatomy:** Eyes are small spheres fused into the SDF with painted shader ovals — lacking recessed bony sockets, upper/lower eyelids, lacrimal tear-ducts, brow-ridge depth, and multi-layered cornea/iris/pupil realism.
3. **Chaotic Decimated Topology:** Blind collapse decimation scatters irregular triangles across eyes, lips, knees, ankles, and jaw hinges, causing stretching artifacts during jaw opening (`Attack`) and joint flexion.
4. **Uniform Procedural Surface Noise:** Single-frequency Voronoi/noise textures baked at 1024 px read as speckled carpet/sponge up close rather than anatomically oriented scales, scutes, fur flow, or overlapping feather layers.
5. **Artificial Keratin & Oral Cavity:** Teeth are uniform 4-sided pyramid cones aligned like a mechanical saw; open-mouth poses reveal flat pink-dotted slabs and a stretched green skin curtain across the throat; sickle claws have only 3 segments (`165 deg` curl -> sharp kinked origami bend).

---

## Per-Family Audit Summary

| Family | Rig | Current LOD0 (Bytes / Tris) | Primary Anatomical & Artistic Defects Observed in Neutral Baseline | Refinement Priority |
| --- | --- | ---: | --- | --- |
| **Raptor** (`raptor_forest`, `_a`, `_c`) | `theropod_light_v1` (28 bones) | 4.00 MB / 7,400+ tris | Rounded tube snout with no antorbital fenestra or temporal arch; flat painted yellow eye with no eyelids; mechanical uniform saw teeth; pink cheek bleed & stretched green throat curtain when mouth opens; 3-segment kinked paperclip sickle claws; sharp vertical crease at pelvis-to-tail root; straight uniform cone tail; mossy noisy sponge skin; chaotic decimated wireframe. **Preserve:** clean `raptor_saddle` + `human_base` + `besta_tupi` mount fit. | **CR01–CR03 (FIRST — Pilot Standard)** |
| **Carnotaurus** (`_forest`, `_crimson`, `_obsidian`) | `carnotaurus_heavy_v1` | 3.88–4.01 MB / 7,244 tris | Rounded smooth skull lacks sharp abelisaurid facial rugosity, deep fenestrae, and recessed orbital brows; horn bases transition abruptly onto rounded forehead; uniform tiny saw teeth; pinched pelvis-tail junction; uniform stippled noise instead of characteristic abelisaurid mosaic scales + spaced conical feature scales. | CR04 (after Raptor approval) |
| **Ankylosaurus** (`_moss`, `_ember`, `_iron`) | `ankylosaurus_tank_v1` | 3.33–3.41 MB / 6,500 tris | Pyramidal spikes look pasted onto a smooth rounded body; dorsal carapace lacks organic skin-to-osteoderm integration and natural size/orientation variation; flat painted circular yellow eyes; featureless cylindrical legs; tail club reads like a painted cracked potato rather than fused heavy bone lobes. | CR05 |
| **Capybara** (`capybara`, `capybara_elder`, juvenile) | `rodent_quadruped_v1` | 3.76–3.81 MB / 7,424 tris | Barrel reads as a uniform potato/capsule on 4 thin smooth limbs; lacks skull cheek-bone/jaw definition, fleshy nasal philtrum, recessed dark rodent eyes with eyelids, rounded cupped ear interior, and directional coarse coat flow (currently uniform grainy noise). | CR06 |
| **Toxodon** (`toxodon`, `toxodon_ancestral`) | `ungulate_quadruped_v1` | 3.40 MB / ~7,400 tris | Excessively rounded sausage trunk; artificial concentric zebra-ring procedural skin folds wrapping down legs; tiny pinhead painted eyes; spherical stump hooves lacking 3-toed ungulate definition; skull lacks fossil *Toxodon platensis* angular nasal bridge, wide flaring zygomatic arches, and heavy squared mandibular profile. | CR07 |
| **Terror Bird** (`terror_bird`, `terror_bird_alpha`) | `terror_bird_v1` | 3.81–3.93 MB / 6,704 tris | Smooth blob chest with noisy fur-like speckle instead of layered overlapping feather tracts (mantle, scapulars, wing coverts, tail rectrices); blocky beak lacks sharp hooked rhamphotheca keratin ridge and cere/nostril boundary; legs lack clean bird tarsal scute plates and muscular drumstick-to-tendon transition. | CR08 |

---

## Pilot Focus: `raptor_forest` (CR01 -> CR02 -> CR03)

All published assets in `assets/creatures/` remain untouched. Work proceeds exclusively on `raptor_forest` as an experimental canonical production asset (`CREATURE-REALISM` pilot) until owner visual approval:

- **CR01:** True anatomical high-poly sculpture evaluated strictly in neutral gray clay (cranial osteology, antorbital fenestra, orbital rims & eyelids, nostrils, openable jaw + gums + palate + tongue, ribcage/gastralia, sculpted shoulder/pelvis/thigh/calf muscles + Achilles tendon, robust tapering muscular tail root, arched avian hands, digitigrade feet with plantar pads and smooth curved multi-segment sickle claws).
- **CR02:** Natural non-uniform curved dromaeosaurid teeth, multi-layered expressive eyes (recessed wet cornea, striated amber iris, crisp vertical slit pupil, dark limbal ring), anatomically oriented region-specific reptilian scales (fine snout/eyelid scales, larger keeled dorsal scutes & osteoderms, transverse belly plates, flexible joint creases — no single Voronoi soup), and 2048 px Albedo + 2048 px Normal + 1024 px ORM Cycles bakes.
- **CR03:** Controlled-topology Game Ready mesh (`<= 10,000` tris) with clean deformation edge loops around jaw, eyes, neck, shoulders, hips, knees, ankles, toes, tail root, and saddle contact; exact `theropod_light_v1` 28-bone skeleton, 7 clips (`Idle`, `Walk`, `Run`, `Attack`, `AttackLow`, `Hit`, `Death`), unit-scale `socket_saddle` / `socket_rider`, verified mounted compatibility with `raptor_saddle` + `human_base` + `besta_tupi`, and all 16 mandatory neutral-studio visual evidence renders.
