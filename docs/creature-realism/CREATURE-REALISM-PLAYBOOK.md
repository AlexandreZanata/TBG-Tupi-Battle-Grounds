# TBG Origins — `CREATURE-REALISM` Technical & Artistic Production Playbook

> **Canonical Reference Species:** `raptor_forest` (`tools/assets/generators/creature_realism/raptor/`)
> **Target Artistic Standard:** `Prehistoric Creature Realism` (ARK: Survival Ascended anatomical & material fidelity)
> **Blender Version Verified:** Blender 4.5.17 LTS (Headless Python / `bpy` + `bmesh` + Cycles OptiX GPU / CPU fallback)
> **Budget Ceiling (`ART-010`, 4× Owner Rule 2026-12-02):** `creature <= 16 MiB` (`16,777,216 bytes`), `<= 10,000 tris`, `<= 3` materials, `<= 2048 px` textures, `0` findings in `validators.glb`.

This playbook records **every single step, Blender technique, data structure, shader graph, baking parameter, skinning rule, socket alignment formula, verification check, and defect fix** used to produce the validated CR01–CR03 Raptor pilot, so any artist or agent can reproduce `raptor_forest_cr.glb` bit-for-bit and replicate the exact architecture across **CR04 (Carnotaurus)**, **CR05 (Ankylosaurus)**, **CR06 (Capybara)**, **CR07 (Toxodon)**, **CR08 (Terror Bird)**, and future species.

---

## 1. End-to-End Pipeline Architecture

Unlike the legacy SDF / marching-cubes / QEM-decimation pipeline, `CREATURE-REALISM` treats **controlled anatomical quad-flow topology** as the single source of truth for **both** the high-poly digital sculpt and the final game-ready skinned mesh.

```mermaid
flowchart TD
    A["Stage 0: Baseline Audit (CR00)<br/>Neutral Cycles Studio + Defect Matrix"] --> B["Stage 1: Anatomical Blueprint<br/>anatomy.py (Exact Rig Coords, Landmarks, Cross-Sections)"]
    B --> C["Stage 2: Closed Quad-Flow Cage (BMesh)<br/>topology.py (32-ring spine, 24-ring skull/jaw, 16-leg, 10-arm, cr_region IDs)"]
    C --> D["Stage 3: 3-Level Digital Sculpt (CR01)<br/>sculpt_detail.py (Catmull-Clark L3 -> ~172k quads -> Pass 1/2/3)"]
    D --> E{"Neutral Matte Gray Clay Gate<br/>build_clay_pass.py + studio --mode clay"}
    E -- "Iterate proportions/silhouette" --> B
    E -- "Clay Approved" --> F["Stage 4: Closed Anatomical Sub-Shells<br/>accessories.py (3D Eyeballs, Heterodont Teeth, Grooved Claws, Tongue)"]
    F --> G["Stage 5: Silhouette Projection<br/>Shrinkwrap Cage -> L2 HP (Vertex-Group Collar Protection)"]
    F --> H["Stage 6: Multi-Zone Biological Shaders (CR02)<br/>shading.py (CR_Zones Vertex Color -> 7 Skin Zones + 512px Wet Eye PBR)"]
    G --> I["Stage 7: Semantic Skin Weights (Pre-Join)<br/>rig_and_weights.py (Region-Isolated Softmax, <=4 influences)"]
    H --> J["Stage 8: Save Editable raptor_highpoly.blend"]
    I --> K["Stage 9: Clamshell UV Unwrap + Adaptive Bake Cage<br/>__init__.py (Head 1.55x Boost, Open-Disk Limb Seams)"]
    K --> L["Stage 10: 2048px Cycles Bake (OptiX GPU)<br/>Normal 2048, Albedo 2048, ORM 1024 (Eyes Hidden!)"]
    L --> M["Stage 11: Join Wet Eyes (Mat #2), Triangulate, Rig & Sockets (CR03)<br/>28 Exact Bones + Unit-Scale Sockets + 7 Clips + Export GLB"]
    M --> N["Stage 12: Automated Gates & 16-Shot Evidence Pack<br/>validators.glb (0 findings) + verify_deformations.py + studio --mode evidence"]
```

### Module Responsibility Map (Copy-and-Adapt Template)

Every creature family lives under `tools/assets/generators/creature_realism/<species>/` with identical module boundaries:

| File | Single Responsibility | Species-Specific vs Reusable |
|---|---|---|
| `anatomy.py` | Coordinate convention (`+Z` up, `-Y` forward, `+X` left), exact legacy rig bone coordinates, landmarks, saddle/mount clearance limits, parametric cross-section profile tables (`AXIAL_STATIONS`, `leg_stations`, `arm_stations`). | **Rewrite per species** (always query existing legacy skeleton so 100% of clips/sockets stay compatible). |
| `topology.py` | Pure `bmesh` closed manifold quad-flow cage builder + semantic integer face layer `cr_region` (15 anatomical IDs). Zero triangles on deforming rings; dedicated joint edge loops (3 loops per knee/ankle/elbow), recessed 3D eye sockets & nostrils, split skull/palate/mandible/pharynx. | **Adapt per body plan** (biped theropod, armored tank quadruped, hoofed/rodent quadruped, avian biped). |
| `accessories.py` | Closed manifold rigid/semi-rigid sub-shells with per-vertex `cr_bone_id` and per-face `cr_acc_kind`: multi-layer 3D eyeballs (cornea dome + centered azimuthal iris UV), curved heterodont teeth/beaks/tusks, multi-segment grooved claws/hooves/osteoderms/tail-club, sculpted tongue. | **Adapt per species** (keep `_add_swept_tube`, `build_eyeballs`, `_grooved_claw_rings`). |
| `sculpt_detail.py` | Catmull-Clark Level 3 (`SUBSURF`) subdivision preserving `cr_region`, followed by vectorized NumPy 3-pass sculpting: Pass 1 cranial osteology, Pass 2 functional myology (`_gauss3`, `_capsule_falloff`), Pass 3 tertiary micro-sculpt (scutes, wrinkles, rugosity, scars) + exact floor grounding (`min_z = 0`). | **Adapt landmark coordinates per species** (reuse `_apply_subsurf`, `_gauss3`, `_capsule_falloff`, `_vertex_regions`). |
| `shading.py` | Converts `cr_region` into smoothed RGBA vertex color attribute `CR_Zones` (sharp oral lip border, 6-ring Laplacian feathered eyelid/foot borders), builds 7-zone procedural Cycles skin/fur/feather shader (zero uniform Voronoi, calibrated biological roughness, zero baked directional shadows), accessories shader, and NumPy 512 px wet Eye PBR generator. | **Adapt palettes/surface biology** (scales vs armor plates vs fur clumps vs feathers vs wet skin). |
| `rig_and_weights.py` | Builds exact legacy armature hierarchy (`rigging.create`), computes region-isolated semantic weights (`<= 4` influences, `>= 0.015` threshold), attaches exact unit-scale sockets (`matrix_world = Matrix.Translation(point)` after `parent_type="BONE"`), and bakes all canonical clips. | **Reuse pattern 100%** — swap `PARENTS`, `sr_motion.bake`, and bone names for the target family's rig. |
| `__init__.py` | Orchestrator: builds cage -> L2/L3 HP -> Shrinkwrap with fine-collar protection -> saves `*_highpoly.blend` -> computes weights -> joins body+accessories -> clamshell UV unwrap -> adaptive bake cage -> 2048 px Cycles OptiX bake -> joins Material #2 eyes -> triangulates (`FIXED`) -> rigs/animates -> saves `*_canonical_gameready.blend` -> exports `*_cr.glb` with MikkTSpace tangents. | **Reuse pattern ~95%**. |
| `build_clay_pass.py` | Fast standalone CR01 clay sculpt builder (`--tertiary` optional) for silhouette/anatomy review before any shader or UV work. | **Reuse 100%**. |
| `verify_deformations.py` | Loads exported GLB, steps through Rest + every registered clip's extreme poses, verifies `0` degenerate tris, unit-scale sockets, jaw opening angle, AABB ground contact. | **Reuse 95%** (update clip/frame list & socket names per rig). |
| `extract_textures.py` | Extracts embedded PNG maps directly from GLB binary chunks for inspection. | **Reuse 100%**. |
| `tools/assets/previews/creature_realism_studio.py` | Shared neutral Cycles 3-point studio (`AgX Medium Contrast`) supporting `--mode baseline-all`, `--mode clay`, `--mode evidence` (all 16 mandatory views + camera-perpendicular Before/After comparisons). | **Shared across all species**. |

---

## 2. Detailed Stage-by-Stage Execution Guide

### Stage 0 (CR00): Neutral Studio Baseline & Defect Audit
1. **Never evaluate assets under dramatic game shaders.** Build a neutral flat-balanced studio (`creature_realism_studio.py`):
   - **Renderer:** Cycles (`OPTIX` GPU with automatic CPU fallback), `AgX`, `Medium Contrast`, `exposure = 0.0`, `denoising = True`.
   - **Neutral Environment:** Matte mid-gray cyclorama floor (`(0.24, 0.24, 0.24)`, `roughness = 0.85`), neutral world background (`(0.28, 0.28, 0.28)`).
   - **3-Point Balanced Lights:** Soft Area Key (`front-left-high`, warm-neutral `1.0, 0.98, 0.95`), Area Fill (`front-right`, cool-neutral `0.92, 0.96, 1.0`), Area Rim (`back-top` for silhouette separation), subtle UnderBounce (`z = -0.2`) so ventral anatomy and mouth cavities read clearly without harsh black crushes.
2. Render all existing species baselines BEFORE writing any generator code and write a concrete anatomical defect table (`docs/creature-realism/CR00-BASELINE-AUDIT.md`).
3. **Preserve all published `assets/creatures/<id>/lod0.glb` and `assets/registry.json` untouched** until explicit owner approval.

---

### Stage 1: Anatomical Blueprint & Exact Rig Alignment (`anatomy.py`)
1. **Coordinate Convention (TBG / Blender glTF standard):**
   - `+Z` = Up, `-Y` = Forward (snout), `+X` = Animal's Left, units = `METRIC` (`scale_length = 1.0`).
2. **Anchor strictly to the existing rig contract:**
   - Query the existing skeleton generator (`generators.theropod_sr.skeleton.bones(DEFAULT_ANATOMY)`) and transform every bone `(head, tail)` using the exact published baseline scale & ground offset (`REF_SCALE = 1.0558`, `REF_GROUND_Z = 0.0086`, keeping `root` pinned at `(0, 0, 0)`).
   - **Mounting / Saddle Constraint:** Measure exact saddle clearance before defining torso stations (`y = +0.1605`, dorsal back top `<= 1.425 m`, torso half-width `<= 0.242 m` so `raptor_saddle` inner width `0.284 m` clears with zero clipping).
3. **Shaped Anatomical Cross-Sections (`shaped_ring_offset`):**
   - Never loft raw ellipses/cylinders. Parameterize every cross-section ring with 6 organic anatomical modifiers:
     - `rz_top` vs `rz_bot` (asymmetric dorsal arch vs ventral belly/keel)
     - `top_keel` / `bot_keel` (dorsal spine crest & ventral sternum/chevron keel)
     - `dorsal_groove` (twin epaxial muscle swells flanking a subtle spinal midline valley)
     - `upper_shelf` (epaxial / iliac / brow lateral shelf)
     - `flank_bulge` (ribcage fullness)
     - `lower_tuck` (athletic abdominal undercut)
   - Author 30 axial stations (`AXIAL_STATIONS`: 13 tail rings -> 5 pelvis/saddle rings -> 5 ribcage/chest rings -> 6 S-curve neck rings -> 1 occiput ring), 15 hindlimb stations (`leg_stations`: 3 rings around knee, 3 rings around ankle), and 9 forelimb stations (`arm_stations`: 3 rings around elbow).

---

### Stage 2: Controlled Closed Quad-Flow Cage in BMesh (`topology.py`)

**Key Blender APIs:** `bmesh.new()`, `bm.faces.layers.int.new("cr_region")`, `bmesh.ops.delete(..., context="FACES_ONLY")`, `bmesh.ops.inset_region(...)`, `bmesh.ops.extrude_face_region(...)`, `bmesh.ops.smooth_vert(...)`, `bmesh.ops.recalc_face_normals(...)`.

1. **Semantic Face Layer (`cr_region`):**
   - Assign one of 15 integer IDs (`REGION_BODY = 0` .. `REGION_TAIL = 14`) to **every single face at creation time**.
   - Catmull-Clark `SUBSURF` (`preserve_all_data_layers=True`) inherits `cr_region` automatically onto all ~172k high-poly faces! This single design choice gives **razor-sharp, zero-heuristic boundaries** across sculpting, UV seams, shader masks, and skin weights.
2. **Axial Spine Loft (`SPINE_SIDES = 32`):**
   - Index `0` = dorsal midline, `1..15` = left (`+X`), `16` = ventral midline, `17..31` = right (`-X`).
   - Rotate each ring slightly around `+X` by `pitch_deg` so edge loops stay perpendicular to the curved S-neck and arched spine.
   - Close tail tip with symmetric quad pairs (`_cap_tail_tip`) — never an ugly N-gon or star pole.
3. **Closed Manifold Occiput -> Upper Skull (24) & Lower Jaw (24) Split (`_build_skull_and_jaw`):**
   - Never model the jaw as a separate intersecting floating box!
   - Take the 32-vert occiput ring (`k=0..31`) and bridge **7 internal pharynx vertices (`p1..p7`)** across the back of the mouth between left mouth corner (`k=8`) and right mouth corner (`k=24`):
     - **Upper skull loop (24 verts):** `occiput[0..8]` (9) + `pharynx[0..6]` (7) + `occiput[24..31]` (8).
     - **Lower jaw loop (24 verts):** `pharynx[3..0]` (4) + `occiput[8..24]` (17) + `pharynx[6..4]` (3).
   - Every shared pharynx edge has exact valence 2 -> **100% closed manifold** that unfolds cleanly when the jaw opens 44°!
   - Loft 12 upper skull rings (sculpting vaulted hard palate + inner gingival walls + antorbital hollow + lacrimal brow arch) and 9 lower mandible rings (sculpting oral floor + tongue trough + mandibular gum crest).
4. **Recessed 3D Eye Sockets & Teardrop Nostrils:**
   - **CRITICAL RULE:** Call `bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))` **BEFORE** any `inset_region` call so positive `depth` pushes outward and negative `depth` pushes inward!
   - **Eye Socket:** Select a `2 x 2` quad orbital patch (`r in (2,3)`, `cols (3,4)` left / `(19,20)` right), center its shared middle vertex directly onto `eye_center`, shape its 8-vert outer orbital ring, then run **3 concentric `inset_region` passes**:
     1. Pass 1 (`thickness=0.0075, depth=+0.0048`): fleshy outer eyelid fold — explicitly round its 8 vertices into an oval around `eye_center` to avoid rectangular creases.
     2. Pass 2 (`thickness=0.0065, depth=-0.0030`): inner eyelid lip margin shaped into a fierce predatory teardrop-almond (`scowl` dip forward, `tear_taper` at front corner).
     3. Pass 3 (`thickness=0.005, depth=-0.016`): deep dark orbital socket cup tucked cleanly behind the eyeball (`x = eye_center.x - side * 0.016`).
   - **Nostril:** Select 1 nasal quad (`(9, 3)` / `(9, 20)`), inset proud fleshy hood rim (`depth=+0.0018`), inset recessed nostril pit (`depth=0.0`), and pull floor vertices explicitly inward (`v.co.x *= 0.36`, `v.co.y += 0.010`).
5. **Stitched Limb Patch Extraction (`_extract_patch_loop`):**
   - Delete a rectangular quad patch from the torso grid (`4x4` patch = **16-vert hip loop**; `2x3` patch = **10-vert shoulder loop**), delete orphaned interior vertices, walk the ordered perimeter loop, and align each subsequent lofted limb ring via minimum squared-distance cyclic shift (`_align_loop_to_ring`) to guarantee **zero twist**.
6. **Articulated 4-Toe Foot Pad & 3-Finger Hand (`_extrude_toe`):**
   - Close the 16-vert foot sole with a structured `5 x 5` perimeter grid (`9` interior plantar pad vertices) and the 10-vert palm with a `4 x 3` grid (`2` interior vertices -> 3 side-by-side finger quad rows).
   - **CRITICAL BMESH RULE for `_extrude_toe`:** Always pass **`faces + edges + verts`** into `bmesh.ops.extrude_face_region(bm, geom=geom_in)` so Blender automatically removes internal bulkhead faces (guaranteeing `0` non-manifold edges). Never run redundant `inset_region(use_boundary=True)` on flat plantar edges (creates 0-area degenerate sliver quads!).
7. **Localized Socket Smoothing & Manifold Assertion:**
   - Apply targeted `bmesh.ops.smooth_vert` on ankle/instep, rear knee fold, and 3 iterations on shoulder/hip socket loops so limb transitions flow like stretched living skin.
   - Finalize with `bmesh.ops.recalc_face_normals` and assert `len([e for e in bm.edges if not e.is_manifold]) == 0` — fail loudly immediately if any topology error occurs.

---

### Stage 3 (CR01): 3-Level High-Poly Digital Sculpt & Neutral Clay Gate (`sculpt_detail.py` + `build_clay_pass.py`)

**Key Blender APIs:** `SUBSURF` (`CATMULL_CLARK`, `levels=3`), `bpy.data.meshes.new_from_object(ev, preserve_all_data_layers=True)`, vectorized `foreach_get("co"/"normal")` / `foreach_set("co")` in NumPy.

1. **Why Dual-Resolution Sculpt (`hp_l2` vs `hp_body`)?**
   - Subdivide the clean quad cage via Catmull-Clark Level 3 (~`172,000` quads).
   - **Pass 1 (Cranial Osteology):** Carve antorbital fenestra, raise nasal/lacrimal crest & brow hornlet, postorbital bar, recessed lateral temporal fossa, pterygoideus cheek bulge, maxillary labial ridge, mandibular angular ridge, chin symphysis, sagittal nasal valley.
   - **Pass 2 (Functional Myology):** Vectorized 3D anisotropic Gaussians (`_gauss3`) and tapered anatomical muscle capsules (`_capsule_falloff`, weighted by `sin(pi * t)^0.65` from origin to insertion) sculpting:
     - Neck sternomastoid, dorsal nape, lateral cervical hollow, ventral trachea cord, pectoral cleavage.
     - Scapula ridge, pectoralis swell, 5 subtle thoracic rib arcs, sunken predator flank hollow ahead of the hip, prominent iliac crest.
     - Massive **caudofemoralis longus** uniting proximal tail seamlessly into rear thigh (eliminates the classic pinched tail-root step!).
     - Hindlimb quadriceps ridge, lateral intermuscular septum groove, patella knee cap, gastrocnemius calf, taut Achilles tendon flanked by two concave hollows, calcaneus heel knob, deltoid/triceps, lateral tail myoseptum.
     - **Protection Masks:** `outer_mask` locks inner mouth mucosa & recessed eye sockets (`0.0` displacement); `saddle_guard` suppresses dorsal bulging across `y in [0.02..0.28], z > 1.22` so the saddle stays flush.
   - **Pass 3 (Tertiary Physical Micro-Sculpt — `include_tertiary=True`):**
     - 22 non-uniform sculpted 3D dorsal osteoderm scutes (deliberately skipping the saddle seat `y in [0.02..0.28]`).
     - Physical transverse scute ridges along dorsal toes and front of metatarsus + convex plantar foot pad cushions.
     - Flexion skin folds at throat curve, groin, and armpits; brow rugosity; subtle asymmetric predator scars (snout cheek + opposite thigh).
   - Re-ground the high-poly mesh to exact `Z = 0.000` (`min_z`) and apply the exact same `-min_z` vertical shift to the base cage, accessories, eyeballs, landmarks, and non-root bones!
2. **Mandatory Clay Gate (CR01):**
   - Run `build_clay_pass.py` and render all 9 views in matte gray clay (`creature_realism_studio.py --mode clay`) **BEFORE writing any material code**. Inspect silhouette, proportions, nostrils, eye depth, jaw profile, claws, and knees; iterate until clay alone looks alive and convincing.

---

### Stage 4: Closed Anatomical Sub-Shells (`accessories.py`)

Build separate 100% closed, outward-wound sub-shells (low-poly for game-ready, higher-segment for high-poly baking):
1. **Multi-Layer 3D Eyeballs (`build_eyeballs`, Material #2):**
   - Latitude-longitude sphere oriented along each eye's predatory binocular gaze vector (`(±0.90, -0.42, 0.04)`), with a physical `+7.5%` corneal apex dome (`theta < 0.65`) so specular catchlights gleam naturally.
   - Dedicated azimuthal iris UV centered at `(0.5, 0.5)` (`front hemisphere -> [0.05..0.95]`, `back sclera -> corners`).
2. **Natural Varied Curved Teeth (44 total: 12 upper + 10 lower per side):**
   - Laterally compressed ziphodont predator blades (`r_ap * 1.18`, `r_lat * 0.72`) with parabolic backward recurve (`recurve = 0.14..0.28`), seated 5 mm inside the gums, with heterodont rhythm (small premaxillary front -> dominant mid-maxillary fangs -> tapering rear) plus deterministic organic size/tilt variation (`sin`/`cos`). Lower arcade sits cleanly medial of upper arcade so jaws interlock with zero lip clipping.
   - Tagged `cr_bone_id = "head"` (upper) and `"jaw"` (lower), `cr_acc_kind = 1`.
3. **Smooth Multi-Segment Grooved Keratin Claws (14 total):**
   - Swept elliptical tubes with dorsal/ventral keel ridges and bilateral longitudinal blood grooves (`groove = 1.0 - 0.16 * ...`), curled via quaternion stepping (`+curl_deg` around `+X` curls `-Y` forward downward toward `-Z`).
   - Digit II killing sickle talon (`132°` sweep, `length = 0.142 m`, `9` game-ready / `12` high-poly segments), Digits III & IV running claws (`62°`/`58°`), rear hallux dewclaw, and 3 inward-curling avian hand claws.
   - Tagged `toe_l/r`, `foot_l/r`, `hand_l/r`, `cr_acc_kind = 2`.
4. **Sculpted Fleshy Tongue:**
   - 7-station swept tapered tube with dorsal medial sulcus groove, nestled cleanly on the mandibular oral floor.
   - Tagged `cr_bone_id = "jaw"`, `cr_acc_kind = 3`.

---

### Stage 5: Silhouette Projection onto High-Poly (`_project_cage_to_highpoly`)

**Key Blender API:** `SHRINKWRAP` modifier (`wrap_method="NEAREST_SURFACEPOINT"`, `wrap_mode="ON_SURFACE"`).

- Project the clean quad-flow Game-Ready cage onto **`hp_l2` (Level 1+2 anatomy, WITHOUT tertiary micro-bumps)** so the low-poly silhouette captures all cranial crests, ribcage, iliac crest, flank hollow, caudofemoralis, and calf curves cleanly while tertiary osteoderms and scales bake purely into the 2048 px Normal map.
- **CRITICAL DEGENERATE-TRI PROTECTION:** Create a vertex group `CR_Shrinkwrap_Mask` assigning weight `0.0` to vertices with `min_edge_len < 9 mm` (or `< 14 mm` inside tight collars: feet/toes, eyelids, nostrils, arms/hands), ramping smoothly to `1.0` at `16 mm`. This prevents `Shrinkwrap` from collapsing two tight collar vertices onto the same point, guaranteeing **`0` degenerate triangles**!

---

### Stage 6 (CR02): Multi-Zone Biological PBR Shaders & Wet Eye Synthesis (`shading.py`)

1. **Exact Semantic Zone Color Attribute (`CR_Zones`):**
   - Write per-loop RGBA color attribute `CR_Zones` directly from the high-poly mesh's inherited `cr_region` face IDs:
     - `R` = Oral cavity mucosa (`REGION_ORAL_*`) — kept **100% crisp** (zero blur) so pink gum color NEVER bleeds onto green outer cheeks/lips!
     - `G` = Eyelids & nostrils (`REGION_EYELID`, `REGION_NOSTRIL`) — feathered across **6 high-poly edge rings** via vectorized NumPy graph Laplacian smoothing (`vg = 0.35*vg + 0.65*neighbor_avg`) for invisible skin transitions!
     - `B` = Foot/metatarsus/toes (`REGION_FOOT_L/R`) — feathered across **6 rings**.
     - `A` = Flexible joint creases (Gaussian proximity to 9 joint centers: throat, armpits, groins, knees, ankles).
2. **7-Zone Reptilian Skin Graph (`skin_material` — ZERO Uniform Voronoi):**
   - Apply subtle 3D organic warp (`ShaderNodeTexNoise`, `Scale=9.5`, amplitude `14 mm`) to `Object` coordinates before sampling scales so rows never look mechanical.
   - Blend 7 anatomically distinct scale/skin generators via `CR_Zones` + `Normal.Z` + `Y`:
     1. **Facial/Labial Scales:** Voronoi `DISTANCE_TO_EDGE` + `F1`, `Scale=175`, anisotropic `(1.0, 0.78, 1.15)`, `Randomness=0.68`.
     2. **Dorsal Armor Scales:** `Scale=88`, elongated `(1.15, 0.68, 1.0)`, `Randomness=0.80`.
     3. **Flank Scales:** `Scale=132`, `(1.0, 0.74, 1.08)`, `Randomness=0.84`.
     4. **Transverse Belly Plates:** `ShaderNodeTexWave` (`BANDS`, `Y`, `Scale=34`, `Distortion=2.4`), masked off head (`1.0 - head_mask`).
     5. **Joint & Eyelid Skin:** Fine micro-pebble Voronoi (`Scale=265`) + wrinkled `Wave` (`Z`, `Scale=46`, `Distortion=5.5`).
     6. **Avian Foot Scutes:** `Wave` (`Y`, `Scale=46`) on dorsal toes + `Wave` (`Z`, `Scale=42`) on anterior metatarsus + fine pebbled plantar soles (`sole_mask`).
     7. **Dorsal Osteoderm Caps + Micro-Pores:** Coarse Voronoi (`Scale=44`) on spine ridge + high-frequency micro-grain (`Scale=340`) so zero pixels look plastic.
   - **Oral Mucosa:** Smooth damp noise (`Scale=48`, zero scales), deep burgundy pharynx graduating to rose-terracotta gums/palate (`Roughness = 0.34`).
   - **Natural Pigmentation (Zero Baked Directional Lighting):** Recipe-driven dorsal/flank/belly gradient + warped forest stripes (`Wave` + `Noise`) + subtle flank rosette mottling + golden-ochre brow/flank accent + per-scale Voronoi `F1` luminance jitter (`±8%`) + subtle inter-scale crevice darkening (`0.36`) + weathered foot dust near `Z = 0`.
   - **Calibrated Biological Roughness (`Metallic = 0.0`):** Inter-scale crevices `0.76` (matte), scale domes `0.58` (leathery-satin), dorsal armor `0.52`, dusty soles `0.80`, oral mucosa `0.34`, claws `0.35`, ivory teeth `0.26`, wet tongue `0.24`.
3. **Procedural Wet Multi-Layer Reptilian Eye PBR (`build_eye_runtime_material`, 512 px):**
   - Synthesized directly in NumPy (zero baking rays needed!):
     - Multi-frequency radial iris stroma fibers (`38`, `79`, `141` angular harmonics modulated by radial waves) + dark organic pigment crypt flecks.
     - Tapered vertical slit velvet-black pupil (`half_w = 0.044 * (1 - (|v|/0.225)^2)^1.35`).
     - Burnt-amber inner collarette ring, dark outer limbal ring (`r = 0.255..0.310`), dark smoky sclera (`r > 0.320`).
     - Subtle iris-fiber normal map (`512x512`) + ORM (`256x256`: `R=AO ~0.94`, `G=ultra-glossy wet cornea roughness 0.055`, `B=0.0`).
   - **IMPORTANT COLOR SPACE RULE:** Convert synthesized linear RGB -> display sRGB (`_to_srgb`) before writing into Blender sRGB image buffers via `store()` + `pack()`.

---

### Stage 7: Save Editable High-Poly `.blend` & Pre-Compute Semantic Skin Weights

1. Hide Game-Ready objects (`cage`, `gr_acc`, `gr_eyes`) and save compressed `raptor_highpoly.blend` (`compress=True`, ~5.7 MiB) so the entire ~172k-quad sculpt + base cage + procedural Cycles shaders remain 100% editable in Blender forever.
2. **Compute Skin Weights BEFORE Joining Accessories/Eyes (`rig_and_weights.py`):**
   - Extract per-vertex region ID (`_vertex_region_ids`) using strict anatomical priority (`ORAL_THROAT > ORAL_LOWER/UPPER > EYELID/NOSTRIL > JAW > HEAD > FOOT > LEG/ARM > TAIL > BODY`).
   - Compute region-isolated weights using bone-segment distance softmax (`_softmax_bones`):
     - `HEAD/EYELID/NOSTRIL/ORAL_UPPER` -> rigid `head` (blending softly to `neck_02` only behind occiput `y > -0.80`; palate stays 100% rigid `head`).
     - `JAW/ORAL_LOWER` -> rigid `jaw` (blending softly to `neck_02` behind jaw hinge `y > -0.835`).
     - `ORAL_THROAT` -> vertical `z_frac` hinge blend between `head` and `jaw` so the cheek rictus unfolds cleanly at 44° jaw opening!
     - `BODY` -> axial spine/neck chain (`spread=0.115`) — never steals legs or arms.
     - `TAIL` -> `pelvis` + `tail_01..06` (`spread=0.135`).
     - `LEG_L/R` -> strictly ipsilateral `thigh/shin/foot` (`spread=0.072`) + soft top-of-thigh hip blend into `pelvis` + `tail_01` (caudofemoralis!).
     - `FOOT_L/R` -> `shin/foot/toe` (`spread=0.048`), locking all forward digits (`y < 0.295`) cleanly to `toe_l/r`.
     - `ARM_L/R` -> strictly ipsilateral `arm/forearm/hand` (`spread=0.045`) + soft glenoid shoulder blend into `spine_02`.
     - Accessories (`gr_acc`) -> 100% rigid per-vertex weight from `cr_bone_id`; Eyeballs (`gr_eyes`) -> 100% rigid `head`.
   - Normalize strictly to `<= 4` influences per vertex, prune `< 0.015`, re-normalize sum to `1.0000`.

---

### Stage 8 (CR03): Anatomical Clamshell UV Unwrap, Adaptive Bake Cage & 2048 px Cycles Bake (`__init__.py`)

1. Join Game-Ready `cage` + `gr_acc` into `theropod_body` (keeping `gr_eyes` separate and `hide_render = True` so eyeballs never cast AO shadows onto the inner eyelid socket during baking!).
2. **Clamshell Open-Disk UV Strategy (`_unwrap_gameready`) — Prevents UV Collapse:**
   - **CRITICAL RULE:** Closed branching tubes (3-fingered hands, 4-toed feet) and un-cut cylindrical rings (shoulder collars) collapse to `0.0` UV area under `ANGLE_BASED` unwrap! Always split every region into **topological open disks**:
     - `torso_l/r`, `neck_l/r`, `tail_root_l/r`, `tail_tip_l/r`, `head_l/r`, `jaw_l/r` (split cleanly along `X = 0` midline).
     - `eyelid_l/r`, `nostril_l/r`, `oral_3/4/5` (clean isolated seams along lip/orbital/nostril borders).
     - `leg_l/r`: continuous inner medial seam (`n_avg.x * inward > 0.62`).
     - `foot_l/r`: **dorsal/ventral clamshell** (`f.normal.z >= -0.08` top vs `< -0.08` sole) + medial ankle cuff seam (`z > 0.055`). Drops collapsed foot faces from `427 -> 1`!
     - `arm_l/r`: **upper arm/shoulder anterior-posterior split** (`c.z > 0.88`, `f.normal.y < 0` front vs `>= 0` back — avoids closed shoulder annulus!) + **forearm/hand/3-finger lateral-medial clamshell** (`c.z <= 0.88`, `f.normal.x * s_arm >= 0` outer vs `< 0` palm). Drops collapsed shoulder/arm faces from `169 -> 19` (tiny finger crotches only)!
   - Run `uv.unwrap(method="ANGLE_BASED", fill_holes=True, correct_aspect=True)` on body faces, `uv.smart_project` on keratin shells, `uv.average_islands_scale()`, then boost Head/Jaw/Eyelid/Nostril/Oral UV scale by **`1.55×`** and Teeth/Claws/Tongue by **`1.35×`**, and pack via `uv.pack_islands(margin=0.0035, rotate=True, shape_method="CONCAVE", scale=True)`.
3. **Per-Region Adaptive Bake Cage (`_build_bake_cage`):**
   - Duplicate `theropod_body` and extrude vertices outward along vertex normals with tight anatomical tolerances so bake rays NEVER cross opposite lips, nostrils, or adjacent teeth:
     - Accessories (teeth, claws, tongue): **`1.8 mm`**
     - Oral cavity, eyelids, nostrils: **`2.8 mm`**
     - Feet & arms/hands: **`11.5 mm`**
     - Main body, neck, tail, legs, outer skull: **`15.5 mm`**
4. **2048 px Cycles OptiX Bake (`_bake_2048_maps`):**
   - Engine: `CYCLES`, device: `OPTIX` GPU (auto CPU fallback), `margin = 20 px`, `margin_type = "EXTEND"`, `use_cage = True`, `max_ray_distance = 0.0`, `world.light_settings.distance = 0.24`.
   - Bake passes:
     1. `NORMAL` (`TANGENT`, `2048x2048`, `8 samples`, selected-to-active from `[hp_body, hp_acc]`)
     2. `DIFFUSE` (`pass_filter={"COLOR"}` ONLY — zero lighting!, `2048x2048`, `8 samples`)
     3. `ROUGHNESS` (`2048x2048`, `8 samples`, downsampled into ORM green channel)
     4. `AO` (`1024x1024`, `32 samples`, self-occlusion into ORM red channel)
   - Pack `R=AO, G=Roughness, B=0.0` into `1024x1024` ORM (`baking.finish`), pack all images internally (`baking.pack`).

---

### Stage 9: Join Wet Eyes, Triangulate, Rig, Unit-Scale Sockets & Export (`__init__.py` + `rig_and_weights.py`)

1. Remove temporary `hp_body`, `hp_acc`, `hp_eyes`, `bake_cage` from the Game-Ready scene.
2. Join `gr_eyes` (Material #2 `Raptor_Eye`) into `theropod_body` (`all_weights = skin_weights_0 + eye_weights`) -> **2 materials, 2 glTF primitives**, preserving both 2048 px skin UVs and 512 px wet eye UVs cleanly!
3. Triangulate deterministically (`bmesh.ops.triangulate(..., quad_method="FIXED", ngon_method="EAR_CLIP")`) + `recalc_face_normals` + smooth shading so MikkTSpace tangents match Cycles normal bake 1:1.
4. Create `asset_root`, build exact `theropod_light_v1` 28-bone rig (`rigging.create` + `rigging.bind`), and bake all 7 clips (`sr_motion.bake`).
5. **CRITICAL UNIT-SCALE SOCKET FORMULA (`place_sockets`):**
   - Measure exact dorsal surface height `top` at `station = hip + (chest - hip) * mounting.SEAT_ALONG`.
   - Create empty sockets (`socket_saddle` at `(0, station.y, top)`, `socket_rider` at `(0, station.y, top + mounting.SADDLE_SEAT_M)`):
     ```python
     sock.parent = armature
     sock.parent_type = "BONE"
     sock.parent_bone = "spine_01"
     bpy.context.view_layer.update()
     sock.matrix_world = Matrix.Translation(point)
     bpy.context.view_layer.update()
     ```
   - **Never compute bone-relative matrix manually from bone head!** Blender bone-parenting anchors at the bone **tail**; setting `sock.matrix_world = Matrix.Translation(point)` after `view_layer.update()` lets Blender compute the exact tail-relative transform while guaranteeing strictly `(1.0, 1.0, 1.0)` world scale in glTF!
6. Purge orphans (`bpy.ops.outliner.orphans_purge`), save compressed `raptor_canonical_gameready.blend`, and export `raptor_forest_cr.glb` via `export_glb(glb_path, {"export_tangents": True})`.

---

### Stage 10: Mandatory Automated Quality Gates & 16-View Evidence Pack

Every creature MUST pass all 5 automated checks before owner visual review:

1. **Contract Validator (`0` findings required):**
   ```bash
   PYTHONPATH=tools/assets python3 -m validators.glb <candidate.glb> --kind creature --rig <rig_id>
   ```
2. **UV Texel Collapse Audit (`0` collapsed body/limb faces):** Verify `|uv_area| / 3d_area >= 0.02` across every visible anatomical region.
3. **All-Clip Deformation & Socket Audit (`all_degenerate_zero = true`, `all_sockets_unit_scale = true`):**
   ```bash
   blender --background --factory-startup --python tools/assets/generators/creature_realism/<species>/verify_deformations.py -- <candidate.glb> <metrics.json>
   ```
4. **Embedded Texture Resolution Inspection:**
   ```bash
   python3 tools/assets/generators/creature_realism/raptor/extract_textures.py <candidate.glb> <out_tex_dir>
   ```
5. **16-Shot Neutral Studio Evidence Pack (56+ samples):**
   - Includes views `01_front`, `02_side`, `03_rear`, `04_threequarter`, `05_gamecam_top`, `06_skull_close`, `07_eye_close`, `08_mouth_open_close`, `09_feet_claws_close`, `10_skin_scales_close`, `11_highpoly_clay` (9 angles), `12_wireframe_full`, `12b_wireframe_head`, `13_compare_before_after_body`, `13b_compare_before_after_head`, `13c_compare_before_after_gamecam`, `14_pose_walk`, `15_pose_attack`, and mounted validation (`16_mounted_ride_idle`, `16b_mounted_saddle_close`, `16c_mounted_ride_run`, `16d_mounted_ride_aim` for mountable species).
   - **Side-by-side comparison camera trick:** Place `BEFORE` and `AFTER` along the **camera's horizontal right vector** (perpendicular to the view ray!) so both models sit at identical distance from the camera with equal visual scale and zero frame clipping.

---

## 3. Troubleshooting Catalog — Real Bugs Caught & Solved on the Raptor Pilot

Keep this checklist handy when building CR04–CR08 — every one of these pitfalls was caught visually or automatically during CR01–CR03 and fixed at the root:

| # | Defect Observed | Exact Root Cause | Permanent Fix |
|---|---|---|---|
| 1 | 244 non-manifold edges on extruded toes/fingers | `bmesh.ops.extrude_face_region(bm, geom=cur_faces)` left interior bulkhead faces behind. | Pass `cur_faces + edges + verts` to `extrude_face_region`, and only transform newly returned `tip_verts`. |
| 2 | Nostril pushed outward as a bump instead of inward pit | Face normals were not recalculated before `inset_region`. | Always call `bmesh.ops.recalc_face_normals` BEFORE eye/nostril `inset_region`, and explicitly pull nostril pit verts inward (`v.co.x *= 0.36`). |
| 3 | Claws curled upward instead of downward | `-curl_deg` around `+X` rotated `-Y` toward `+Z`. | Use `+curl_deg` around `+X` so forward `-Y` hooks cleanly downward `-Z`. |
| 4 | 40 degenerate triangles (`mesh.degenerate`) in GLB | Redundant `inset_region(thickness=0.003, use_boundary=True)` on flat plantar toe soles + unmasked `Shrinkwrap` on < 10 mm collars. | Remove plantar `inset_region` AND mask `< 9–14 mm` collar verts to weight `0.0` in `CR_Shrinkwrap_Mask`. |
| 5 | `socket_saddle` shifted 42 cm forward (`y = -0.26` vs `+0.16`) | Manual local matrix relative to bone head ignored Blender's bone-tail parenting anchor. | Set `sock.parent_type = "BONE"`, update view layer, then assign `sock.matrix_world = Matrix.Translation(point)`. |
| 6 | Blurry flat-olive patch on shoulder & flat olive dorsal toes | Closed branching tubes (`arm` 3 fingers, `foot` 4 toes) & uncut shoulder annulus collapsed to `UV area = 0.0` under `ANGLE_BASED` unwrap. | Split every limb into open topological disks (upper arm ant/post, forearm/hand outer/inner, foot dorsal/sole + medial ankle seam). |
| 7 | Straight vertical eyelid crease in extreme macro zoom | Pass 1 outer eyelid inset ring was left rectangular while only outer & inner rings were rounded. | Round ALL 3 concentric eyelid rings around `eye_center` + add anterior teardrop taper. |
| 8 | Eye closeup camera aimed behind head after glTF import | glTF import resets leaf bone `head` tail length to `0.10 m`. | Compute studio closeup anchors from evaluated skinned mesh AABB (selecting `max(meshes, key=len(polygons))` to ignore bone-display icospheres). |

---

## 4. Species Adaptation Matrix (Applying This Playbook to CR04–CR08)

| Phase | Family & Rig | Reuse Directly from Raptor | Species-Specific Additions |
|---|---|---|---|
| **CR04** | **Carnotaurus** (`carnotaurus_heavy_v1`, mountable) | Full biped theropod architecture (`topology`, `sculpt_detail`, `shading`, `rig_and_weights`, `mounting`). | Deep short bulldog bull-skull, twin supraorbital **horns** (sculpted keratin sheaths), ultra-vestigial stumpy arms (`arm_l/r`), thick muscular neck, heavy nodular osteoderm rows along flanks/back, heavy saddle contact check (`carnotaurus_saddle`). |
| **CR05** | **Ankylosaurus** (`ankylosaurus_tank_v1`, mountable) | Quad-flow loft, `CR_Zones`, clamshell limb UVs, adaptive bake cage, 2048 px Cycles bake, wet Eye PBR. | Broad armored quadruped torso (`4` stitched pillar legs + broad clawed/hoofed feet), fused cranial armor + squamosal/quadratojugal cheek horns + keratin beak, sculpted rows of keeled carapace osteoderms + lateral defensive spikes, stiffened handle tail + massive asymmetrical bony **tail club**, `ankylosaurus_saddle` fit. |
| **CR06** | **Capybara** (`rodent_quadruped_v1`, + juvenile scaling) | Closed quad-flow quadruped cage, `CR_Zones`, clamshell UVs, 2048 px Cycles bake, glossy wet dark mammal eye PBR. | Barrel-chested semi-aquatic rodent silhouette, blunt rectangular snout + prominent sculpted rhinarium + split upper lip + curved orange-ivory incisors, small rounded sculpted ears (`REGION_EAR`), webbed 4-front/3-rear clawed paws, **layered directional coarse bristle fur shader + sculpted fur-clump normal flow** (no fuzzy uniform noise!). |
| **CR07** | **Toxodon** (`ungulate_quadruped_v1`) | Quadruped quad-flow cage, `CR_Zones`, clamshell UVs, 2048 px bake, mammal eye PBR. | Massive sloped-shoulder prehistoric megaherbivore (rhino/hippo weight!), tall thoracic hump, broad shovel-like snout with exposed curved tusk-like incisors, thick **leathery dermal folds** at neck/shoulders/haunches, weathered hide wrinkles + mud/dust patina near sturdy 3-toed hoofed feet, subtle ancient scar wear (`toxodon_ancestral`). |
| **CR08** | **Terror Bird** (`terror_bird_v1`) | Biped hindlimb/foot/talon architecture from Raptor + wet avian eye PBR + 2048 px Cycles bake. | Huge laterally compressed **raptor-hooked keratin beak** with sculpted cere & recessed slit nares, feathered crest/neck ruff + **layered sculpted plumage cards/overlapping feather tracts** (wings, mantle, tail plumes — never smooth plastic!), scaly avian reticulated legs + heavy hooked killing talons. |

---

## 5. Unified Playable Mount Library & Consolidated Shared Modules (2026-12-06)

All **5 playable mount families** in TBG Origins now ship on the unified `CREATURE-REALISM` standard (`2048 px` LOD0 Albedo/Normal + `1024 px` ORM + `512 px` wet 3D Eyes, `2` materials, `6` textures, `LOD0–LOD2 <= 16 MiB`, `0` validator findings, preserving 100% of legacy rig hierarchies, sockets, saddles, clips, IDs, genetics, and variants):

### Consolidated Reusable Production Modules

| Module | Shared Capability | Used By |
|---|---|---|
| `tools/assets/generators/creature_realism/skin_biology.py` | Raptor-grade hyperrealistic biological skin nodes: organic 3D coordinate warp, anisotropic Voronoi scale domes/crevices, SAW-wave shingled dorsal armor, ribbed transverse ventral throat/belly scute bands, scale-fragmented diagonal pigment islands, weathered dry-keratin scale rims, `±21%` per-scale luminance life, `micro_pores`, and unified wet 3D eye PBR synthesizer (`slit` predator / `oval` herbivore). | `parasaurolophus`, `triceratops`, `carnotaurus`, `ankylosaurus` |
| `tools/assets/generators/creature_realism/herbivores/cage_ops.py` | Closed-manifold BMesh quad-flow builders (`ring_points_axial`, `cap_symmetric_ring`, `extract_patch_loop`, `smooth_limb_collar`, `carve_eye_socket`, `carve_nostril`, `extrude_digit`, `build_quadruped_foot`, `assert_manifold`) and canonical `cr_region` IDs. | `parasaurolophus`, `triceratops`, `carnotaurus`, `ankylosaurus` |
| `tools/assets/generators/creature_realism/herbivores/pipeline.py` | End-to-end LOD0–LOD2 orchestration (`_project_cage_to_highpoly`, `_unwrap_gameready`, `_build_bake_cage`, `_bake_body_maps` with Cycles OptiX + `skin_finish.finish()`, `_ensure_outward_winding`, `_triangulate_clean`, `_attach_vgroups`/`_extract_vgroups`). | `parasaurolophus`, `triceratops`, `carnotaurus`, `ankylosaurus` |
| `tools/assets/generators/creature_realism/raptor/skin_finish.py` | Post-bake temporal anti-shimmer finish on dry reptile skin (`roughness >= 0.50`) while preserving sharp specular detail on beaks, horns, teeth, claws, and wet oral mucosa (`roughness <= 0.40`). | All 5 playable mount families |

### Playable Mount Family Matrix (Published `assets/registry.json` rev. 848)

| Family | Rig & Clips | Published Mount Assets | Architecture & Shared Base |
|---|---|---|---|
| **Raptor** | `theropod_light_v1` (28 bones, 7 clips) | `raptor_forest` (+ runtime `tint_rgb` skins `ember`/`moss`) | Canonical CR01–CR03 reference (`theropod_creature_realism_v1`). |
| **Parasaurolophus** | `herbivore_mount_v1` (30 bones, 7 clips) | `parasaurolophus_young`, `parasaurolophus_adult`, `parasaurolophus_alpha` | Integrated cranial crest, keratin duckbill, wet 3D eyes, Raptor-grade `skin_biology` scales & ventral scute bands, LOD0–LOD2. |
| **Triceratops** | `herbivore_mount_v1` (30 bones, 7 clips) | `triceratops_young`, `triceratops_adult`, `triceratops_alpha` | Integrated frill with epoccipitals & 3 fluted brow/nasal horns, rosette bosses, Raptor-grade `skin_biology`, wet 3D eyes, LOD0–LOD2. |
| **Carnotaurus (CR04)** | `carnotaurus_heavy_v1` (28 bones, 7 clips) | `carnotaurus_forest`, `carnotaurus_crimson`, `carnotaurus_obsidian` | Shared bulldog skull + integrated stout curved bull horns + 36 teeth + vestigial arms + conical osteoderm rows; variant palettes/patterns only; LOD0–LOD2. |
| **Ankylosaurus (CR05)** | `ankylosaurus_tank_v1` (26 bones, 8 clips) | `ankylosaurus_moss`, `ankylosaurus_iron`, `ankylosaurus_ember` | Shared armored carapace with skin-embedded keeled osteoderms + cervical half-rings + 4 integrated skull horns + keratin beak + sculpted twin-lobed bony tail club + contoured `spine_01` saddle cradle; `Metallic = 0.0` biological variants only; LOD0–LOD2. |

### Additional Pitfalls Solved Across CR04–CR05 & Herbivores

| # | Defect Observed | Exact Root Cause | Permanent Fix |
|---|---|---|---|
| 9 | Flattened/pinched rising theropod neck on Carnotaurus | Positive `pitch_deg` around `+X` tilted dorsal rings forward along the rising `-Y/+Z` neck axis instead of perpendicular to it. | Use negative `pitch_deg` (`-12°..-40°`) on rising anterior necks and positive `pitch_deg` (`+2°..+6°`) on downward-sloping necks; align occiput ring strictly at `skull_base.y`. |
| 10 | `mesh.non_manifold` on aggressive LOD2 decimation (`1820` tris) | Decimating tiny 6-sided internal mouth teeth cones at `ratio ~ 0.25` pinched closed cones into non-manifold fins. | Strip internal mouth-only accessories (`cr_acc_kind in (1, 3)` on Carnotaurus, `3` on Ankylosaurus) prior to LOD2 `DECIMATE`, dedicating 100% of LOD2 budget to visible silhouette. |
| 11 | `mesh.inverted` negative signed volume on multi-shell armored quadrupeds | Blender's `recalc_face_normals` ray-parity heuristic occasionally flipped the main body shell when lateral spike roots penetrated the surface. | Run per-connected-component signed-volume enforcement (`_ensure_outward_winding`) in both `topology.py` and `_triangulate_clean`. |
| 12 | Smooth patch on outer shoulder cap & faint oral-pink ray bleed on Ankylosaurus brow | Joint wrinkle spheres centered on outer deltoid blurred scales; bake rays missing overhanging brows hit the internal palate. | Tuck joint wrinkle spheres medially into axilla/groin and gate `oral_mask` strictly below orbital Z height. |
