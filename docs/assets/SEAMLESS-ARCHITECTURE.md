# Seamless Frontier architecture kits

Stream A of [Seamless Frontier stage 2](../phases/SEAMLESS-FRONTIER-02-PLAN.md):
the Ancestral Arena coliseum kit (`arena_*`, 32 pieces) and the outlaw
organization kit (`outlaw_*`, 23 pieces). Both are Asset Factory environment
assets with recipes in `asset_source/environment/`, published LODs in
`assets/environment/<id>/` and entries in `assets/registry.json`.

| Kit | Template | Generator | Layout helper |
| --- | --- | --- | --- |
| Ancestral Arena | `env_arena_kit_v1` | `tools/assets/generators/ancestral_arena/` | `tools/world/arena_kit_layout.py` |
| Outlaw organizations | `env_outlaw_kit_v1` | `tools/assets/generators/outlaw_kit/` | `tools/world/outlaw_kit_layout.py` |

The recipe's `shape.design` index selects the piece (`catalog.py` keeps the
order). Both generators are self-exporting Blender builders registered in
`tools/assets/generators/blender_entry.py`; the arena plan geometry
(`ancestral_arena/plan.py`) and both layout helpers are pure Python.

## Conventions

- **Units and scale.** Metres, `scale_pct` 100. The arena ring pieces are cut
  to the plan's ellipse and must stay at 100; props and outlaw pieces tolerate
  90–110 for variety.
- **Axes.** Game frame: x east, y up, z north at yaw 0. A piece's front looks
  along local +z (doors, open sides, banner faces, gate approaches). Arena ring
  pieces are authored in the north-east quadrant with their pivot on the plan
  (see below), so their local +z is the region's north at yaw 0.
- **Yaw.** Bevy rotation about +y in degrees: local (x, z) maps to
  (x cos θ + z sin θ, −x sin θ + z cos θ); forward is (sin θ, cos θ).
  Yaw 90 turns the front to the east.
- **Pivot.** On finished grade (y = 0) at the footprint centre for free-standing
  pieces; on the plan point for arena ring pieces. Footings continue below
  grade (arena −0.6 m, outlaw −0.4 m) so gentle relief never shows a gap.
- **Mirrors.** `_m` pieces are the same model with local x negated. Gate halves
  share one yaw: the plain half goes on the left post (seen from outside), the
  `_m` half on the right post; centre ornaments (keystone skull, lintel bone)
  live only in the plain half, so the two halves meet without doubling.
- **Materials.** One material per piece over the kit's shared 1024 px atlas
  (colour, normal, ORM, emission); far LODs reuse the same regions at a coarser
  tiling. Fire bowls and torch heads use emissive regions only: no dynamic
  lights.
- **LODs.** Ring and gate pieces ship four levels, large props three, small
  props two; the client draws a piece whose lod0 has at most 1000 triangles with
  that single level at every distance.

## Ancestral Arena

### Plan (region `ancestral-arena`, centre (0, 400) cm)

| Band | Geometry (semi-axes, m) |
| --- | --- |
| Field (sand) | 44 × 36; barrier 1.0 m thick, 1.2 m high, centred on the edge |
| Barrier gates | four 6 m openings on the axes; posts 1.4 m square from 3.6 m off-axis |
| Walkway | field edge to 48 × 40 |
| Stands | plinth face at 48.6 × 40.6 (0.6 m clearance), seating to 56 × 48, top 8 m |
| Outer wall | 56 × 48 to 57.5 × 49.5, 11 m, pointed fang arcade |
| Monumental gates N/S | 9.2 m physical opening (8 m tunnel + 0.6 m each side), towers to |x| 11.6, from s −6 to +2 |
| Preparation halls E/W | 13.2 m physical opening (12 m cut + 0.6 m each side), piers to |z| 10.2 |
| Towers | eight: four at 45°/135°/225°/315° (radius 4.2 m, on the wall line) and the four great-gate towers |

Ring points use P(θ, s) = ((A + s) cos θ, (B + s) sin θ) with A × B the walkway
(48 × 40), so the stand and wall bands keep one depth all round. Each quadrant
holds three stand sectors split at θ 30° and 60° (`flank` from the hall cut to
30°, `curve` 30°–60°, `axis` 60° to the tunnel cut). Quadrant NE uses the plain
pieces at yaw 0, SW the plain pieces at yaw 180, NW and SE the `_m` pieces at
yaw 0 and 180.

### Pieces

W × D is the bounding box at yaw 0 and H the top above the pivot (wall-crown pieces
stand on the 11 m wall). The footprint is the bounding rectangle at yaw 0 in cm around
the pivot; ring pieces collide through the layout helper's stepped boxes instead, and the
forecourt pieces through `forecourt_pieces()`. MiB is all LODs together.

| Asset | Role | W × H × D (m) | Footprint x0, z0, x1, z1 (cm) | Triangles lod0 / … | MiB |
| --- | --- | --- | --- | --- | ---: |
| `arena_stands_flank` | stand sector, hall cut to θ30 | 15.2 × 13.2 × 19.2 | -771, -891, 754, 1030 | 4284 / 3204 / 1368 / 224 | 2.7 |
| `arena_stands_flank_m` | stand sector, hall cut to θ30 (mirror) | 15.3 × 13.2 × 19.2 | -755, -891, 771, 1030 | 4284 / 3204 / 1368 / 224 | 2.7 |
| `arena_stands_curve` | stand sector, θ30–60 | 26.1 × 13.2 × 22.9 | -1300, -1134, 1310, 1157 | 5124 / 3768 / 1628 / 252 | 2.8 |
| `arena_stands_curve_m` | stand sector, θ30–60 (mirror) | 26.1 × 13.2 × 22.9 | -1310, -1134, 1300, 1157 | 5124 / 3768 / 1628 / 252 | 2.8 |
| `arena_stands_axis` | stand sector, θ60 to tunnel cut | 25.6 × 13.2 × 14.5 | -1202, -752, 1363, 698 | 5260 / 3904 / 1716 / 276 | 2.9 |
| `arena_stands_axis_m` | stand sector, θ60 to tunnel cut (mirror) | 25.6 × 13.2 × 14.5 | -1363, -752, 1202, 698 | 5260 / 3904 / 1716 / 276 | 2.9 |
| `arena_barrier_quarter` | field barrier, one quarter between gates | 40.6 × 2.2 × 32.7 | -2683, -2174, 1377, 1097 | 1784 / 856 / 332 / 44 | 2.1 |
| `arena_barrier_quarter_m` | field barrier, one quarter between gates (mirror) | 40.6 × 2.2 × 32.7 | -1377, -2174, 2683, 1097 | 1784 / 856 / 332 / 44 | 2.1 |
| `arena_field_gate` | barrier gate half (post, tusk, banner) | 5.8 × 7.8 × 1.8 | -70, -92, 512, 92 | 456 / 300 / 88 | 1.8 |
| `arena_field_gate_m` | barrier gate half (post, tusk, banner) (mirror) | 5.1 × 7.8 × 1.8 | -443, -92, 70, 92 | 368 / 224 / 88 | 1.8 |
| `arena_great_gate` | monumental gate half: tower, pointed arch | 13.7 × 20.1 × 17.8 | -375, -1200, 993, 579 | 2230 / 1692 / 520 / 140 | 2.3 |
| `arena_great_gate_m` | monumental gate half: tower, pointed arch (mirror) | 11.9 × 20.1 × 17.6 | -811, -1200, 375, 559 | 1950 / 1500 / 488 / 140 | 2.2 |
| `arena_hall_gate` | preparation-hall gate half: pier, lintel | 12.0 × 17.7 × 7.5 | -205, -375, 999, 375 | 1034 / 824 / 192 / 76 | 2.0 |
| `arena_hall_gate_m` | preparation-hall gate half: pier, lintel (mirror) | 10.5 × 17.7 × 7.5 | -841, -375, 205, 375 | 850 / 700 / 168 / 76 | 2.0 |
| `arena_tower` | ring tower (45° points) | 9.1 × 17.7 × 9.5 | -455, -455, 455, 497 | 1074 / 692 / 356 / 84 | 2.0 |
| `arena_wall_standard` | wall-crown banner standard | 1.6 × 18.6 × 0.7 | -82, -35, 83, 35 | 148 / 72 | 0.6 |
| `arena_wall_brazier` | wall-crown fire bowl | 1.3 × 13.0 × 1.3 | -63, -63, 63, 63 | 274 / 160 | 0.6 |
| `arena_barrier_totem` | barrier totem (sealed mode) | 1.7 × 4.2 × 1.1 | -86, -66, 86, 40 | 272 / 88 | 0.6 |
| `arena_column` | carved column | 2.2 × 8.9 × 2.2 | -110, -110, 110, 110 | 578 / 384 / 112 | 0.7 |
| `arena_statue_rex` | tyrant sculpture on plinth | 8.5 × 8.3 × 3.7 | -444, -183, 410, 183 | 1408 / 752 / 284 | 2.0 |
| `arena_statue_titan` | long-necked titan sculpture | 11.8 × 11.1 × 4.1 | -685, -203, 493, 203 | 1680 / 882 / 314 | 2.0 |
| `arena_statue_horned` | horned frill-beast sculpture | 8.3 × 5.8 × 3.7 | -374, -183, 458, 186 | 1224 / 794 / 326 | 2.0 |
| `arena_banner_standard` | free banner standard | 1.9 × 8.9 × 1.2 | -97, -60, 98, 60 | 156 / 136 / 48 | 0.7 |
| `arena_brazier` | small brazier | 1.1 × 2.2 × 1.1 | -52, -52, 53, 53 | 358 / 168 | 0.7 |
| `arena_brazier_great` | great brazier | 3.4 × 6.5 × 3.4 | -170, -170, 170, 170 | 678 / 356 / 196 | 0.8 |
| `arena_prep_pavilion` | preparation pavilion | 9.2 × 5.6 × 8.2 | -460, -401, 460, 415 | 1812 / 952 / 252 | 2.0 |
| `arena_weapon_rack` | weapon rack | 2.6 × 2.6 × 1.3 | -115, -51, 145, 82 | 380 / 196 | 0.6 |
| `arena_master_booth` | Arena Master booth | 6.8 × 5.5 × 6.1 | -342, -270, 343, 336 | 1224 / 928 / 216 | 2.0 |
| `arena_bone_arch` | bone arch half | 5.9 × 9.9 × 2.7 | -70, -146, 519, 126 | 716 / 372 / 64 | 1.9 |
| `arena_bone_arch_m` | bone arch half (mirror) | 4.9 × 8.3 × 2.2 | -416, -146, 70, 70 | 292 / 148 / 40 | 1.8 |
| `arena_skull_trophy` | skull trophy post | 2.1 × 3.1 × 1.8 | -103, -85, 103, 92 | 280 / 96 | 0.6 |
| `arena_mount_post` | mount tether post | 2.6 × 2.6 × 1.4 | -130, -16, 130, 120 | 264 / 84 | 0.6 |

### Assembly

`tools/world/arena_kit_layout.py` emits the whole coliseum for
`tools/world/generate_arena.py`:

```python
coliseum(center=(0, 400), mode="open", footprints="box") -> {"structures": [...], "obstacles": [...]}
forecourt_pieces() -> [(asset_id, footprint_w_cm, footprint_d_cm), ...]
check(center=(0, 400), mode="open", footprints="box") -> list of passed checks (raises on failure)
```

Structures carry `{id, asset_id, kind, x_cm, z_cm, yaw_deg, scale_pct, footprint?}`
(ids start `arena_`, kinds `building`, `fence`, `gate`); obstacles and footprints are
integer `{min_x_cm, min_z_cm, max_x_cm, max_z_cm}`. CLI:
`python3 tools/world/arena_kit_layout.py --check [--mode sealed] [--footprints span] [--json out.json] [--svg out.svg]`.

Every obstacle box holds the pivot of the piece drawn on it, so the client never fills
a coliseum box with rocks or trees, and no box is thinner than 60 cm. Ring and barrier
pieces carry a `footprint`:

- `box` (default): the obstacle box that holds the piece's pivot. Map roofs and pick
  walls then follow the stepped ring exactly.
- `span`: the bounding rectangle of every box the piece draws (a whole stand sector, a
  whole barrier quarter, which then becomes `building`). These rectangles reach over the
  walkway and the field, so the map roofs and the pick walls cover those too.

- **`open` (default)**: 72 structures, 88 obstacles. The barrier is visual
  (the server walks non-entrants off the sand, ARENA-I13); only the four
  gate-post pairs and one block per barrier quarter are solid. The stand ring
  is 72 stepped rectangles hugging the 0.6 m clearance line, with notches that
  reach 2.2 m into the podium terrace.
- **`sealed`**: 88 structures, 88 obstacles. The barrier is a ±2 m band of
  rectangles with 36 barrier totems as their pivots; the ring uses coarser
  notches.

Self-checks (`--check`): obstacle budget ≤ 90 inside ±7000 cm; unique `arena_`
ids; every pivot inside an obstacle and every obstacle holding a pivot (the
client fills obstacles with neither a pivot nor a footprint over them with trees
and rocks); no box under 60 cm; every footprint holding its pivot; the field, walkway,
barrier gates, N/S tunnels (|x| ≤ 400 cm), E/W hall cuts (z −200…1000 cm) clear
by 60 cm; nothing within 3 m of the preparation points (±5200, 400); nothing
south of z −4600 cm; a raster flood fill proves the ring is sealed except
through the four gates. Wall standards and wall braziers stand on the 11 m wall
crown and serve as pivots for the ring rectangles that hold no larger piece.

Forecourt and surroundings (south of z −4600 and outside the wall) belong to
`generate_arena.py`; `forecourt_pieces()` gives the footprints of the booth,
pavilion, statues, great brazier, banner standard, weapon rack, mount post,
column, brazier, skull trophy and bone arch.

## Outlaw organizations

| Organization | Key | Palette | Emblem | Character |
| --- | --- | --- | --- | --- |
| Garra de Cinza | `ash_claw` | ash grey, charcoal, ember orange | three claw slashes | raider camp: conical soot tents, lean-to, cheval-de-frise |
| Dente de Ferro | `iron_fang` | rust iron, dark red | iron fang | forge camp: ridge tents, plated barricades, forge |
| Coroa de Geada | `frost_crown` | frost blue, white, black | crown of ice spikes | citadel: dressed frost-stone wall, square command pavilions |

Shared pieces (walls, towers, gates, buildings, ruins, cart, hearth) carry the
neutral timber/stone/iron atlas; org pieces (`banner_*`, `tent_*`,
`barricade_*`) use the org canvas and banner regions of the same atlas, so a
quarter is one texture set.

### Pieces

The footprint is the solid rectangle used by `outlaw_kit_layout.FOOTPRINTS` (cm around
the pivot at yaw 0; roofs, platforms and banner cloth may overhang above head height).

| Asset | Role | W × H × D (m) | Footprint x0, z0, x1, z1 (cm) | Triangles lod0 / … | MiB |
| --- | --- | --- | --- | --- | ---: |
| `outlaw_wall` | palisade run, 6 m | 6.2 × 4.7 × 3.3 | -305, -150, 305, 75 | 964 / 440 / 180 | 1.7 |
| `outlaw_wall_corner` | corner bastion | 2.6 × 5.4 × 2.6 | -130, -130, 130, 130 | 836 / 374 / 212 | 0.7 |
| `outlaw_wall_stone` | frost-stone wall run, 6 m | 6.3 × 6.2 × 1.9 | -315, -95, 315, 95 | 312 / 168 / 88 | 1.7 |
| `outlaw_watchtower` | watchtower, 9.6 m | 6.2 × 10.6 × 6.2 | -220, -220, 220, 220 | 2816 / 1384 / 112 | 2.0 |
| `outlaw_gate` | gate half: blockhouse, lintel half, leaf | 6.6 × 6.8 × 4.9 | -170, -175, 170, 175 | 1750 / 1018 / 116 | 1.9 |
| `outlaw_gate_m` | gate half: blockhouse, lintel half, leaf (mirror) | 6.3 × 6.8 × 4.9 | -170, -175, 170, 175 | 1738 / 1006 / 116 | 1.9 |
| `outlaw_barricade_ashclaw` | org barricade, ashclaw | 4.0 × 1.4 × 1.6 | -200, -85, 200, 85 | 212 / 88 | 0.5 |
| `outlaw_barricade_ironfang` | org barricade, ironfang | 4.3 × 2.4 × 1.5 | -200, -95, 200, 50 | 204 / 168 | 0.5 |
| `outlaw_barricade_frostcrown` | org barricade, frostcrown | 4.1 × 1.9 × 0.9 | -210, -50, 210, 50 | 108 / 72 | 0.5 |
| `outlaw_shelter` | lean-to (Garra de Cinza) | 4.3 × 2.4 × 3.2 | -215, -140, 215, 140 | 124 / 112 | 0.5 |
| `outlaw_tent_ashclaw` | org tent, ashclaw | 4.4 × 4.7 × 5.2 | -220, -220, 220, 220 | 172 / 128 / 52 | 0.6 |
| `outlaw_tent_ironfang` | org tent, ironfang | 4.9 × 2.8 × 5.0 | -170, -250, 170, 250 | 160 / 80 / 44 | 0.6 |
| `outlaw_tent_frostcrown` | org tent, frostcrown | 5.9 × 5.0 × 5.9 | -200, -200, 200, 205 | 256 / 184 / 40 | 0.6 |
| `outlaw_depot` | storehouse | 6.7 × 4.8 × 5.7 | -315, -215, 315, 295 | 560 / 340 / 136 | 1.7 |
| `outlaw_stable` | open stable | 8.8 × 3.4 × 6.3 | -440, -260, 440, 260 | 432 / 416 / 136 | 1.7 |
| `outlaw_ruined_house` | dilapidated house | 6.4 × 3.1 × 5.4 | -315, -265, 315, 265 | 256 / 256 / 136 | 1.7 |
| `outlaw_ruins` | stone ruins | 7.2 × 3.2 × 5.3 | -360, -360, 340, 260 | 272 / 212 / 120 | 1.7 |
| `outlaw_cart` | abandoned cart | 5.0 × 1.8 × 3.1 | -180, -220, 340, 140 | 464 / 196 | 0.6 |
| `outlaw_banner_ashclaw` | org banner, ashclaw | 1.7 × 6.6 × 0.9 | -45, -45, 45, 45 | 150 / 52 | 0.5 |
| `outlaw_banner_ironfang` | org banner, ironfang | 1.7 × 6.7 × 0.9 | -45, -45, 45, 45 | 92 / 52 | 0.5 |
| `outlaw_banner_frostcrown` | org banner, frostcrown | 1.7 × 6.7 × 0.9 | -45, -45, 45, 45 | 132 / 52 | 0.5 |
| `outlaw_hearth` | camp hearth | 2.9 × 1.2 × 2.9 | -185, -185, 185, 185 | 344 / 164 | 0.6 |
| `outlaw_forge` | forge (Dente de Ferro) | 4.2 × 3.4 × 3.6 | -190, -150, 190, 150 | 404 / 246 / 120 | 0.6 |

### Assembly

```python
quarter(org, anchor=(0, 0), yaw_deg=0, prefix=None, approach=True)
    -> {"structures": [...], "obstacles": [...]}
FOOTPRINTS  # asset_id -> local solid rect (x0, z0, x1, z1) in metres at yaw 0
check(org, anchor=(0, 0), yaw_deg=0) -> list of passed checks
```

A quarter is about 29 × 28 m (x −14.6…14.6, z −11.8…15.9 m around the anchor,
+z toward the gate): a fortified front with two 6 m wall runs, corner
bastions and 6 m side returns (`outlaw_wall_stone` for Coroa de Geada), a
gate between two gate towers (5.6 m clear at the plinths), a watchtower, a
hearth, three org tents, the depot and the stable facing the yard, one org piece
(lean-to, forge or command barricade) and, outside, two banners and two org
barricades on the approach. 20 structures and 16 obstacles; the front run
merges with its gate tower and the bastion with its side return.
`yaw_deg` should be a multiple of 90 (other angles grow the axis-aligned
obstacles). `approach=False` drops the four approach pieces.
`outlaw_ruined_house`, `outlaw_ruins` and `outlaw_cart` are scatter pieces for
the surroundings; place them with their `FOOTPRINTS`.

Self-checks: pivots inside obstacles, obstacles holding pivots, unique ids,
no overlapping obstacles, the gate passage clear, the two gate halves 9 m apart,
and a 0.2 m raster flood from the approach road (obstacles grown by the 0.6 m
mount clearance) reaching the hearth, the depot door and the stable front, for
every org at yaw 0, 90, 180 and −90.

## Integration notes

- **Draw distance.** The client ends the last LOD at 134 m from the pivot. The
  coliseum is 115 m across with pivots on the ring, so the far wall disappears
  from some viewpoints at the region edge; give `arena_*` ring pieces a longer
  `visible_until` (about 220 m) when the region renders.
- **Textures.** Every GLB embeds its kit atlas (1024 px for ring, gate, statue
  and building pieces; 512 px for props), and the client does not deduplicate
  images across GLBs. A shared-material loader for `arena_*` and `outlaw_*`
  would cut texture memory to one atlas per kit.
- **Terrain.** Pieces stand on the terrain height at their pivot. The coliseum
  needs flat ground under the ring (the wall crown pieces sit at 11 m above
  their own pivot on the wall line); footings hide up to 0.6 m of relief.
- **Map and picking.** A `building` turns its footprint (or, without one, the
  obstacle holding its pivot) into a roofed map rectangle and a pick wall;
  `fence` obstacles draw as fence bands; `gate` and `prop` pivots add no map
  shape. Buildings without a settlement service also get a porch trail goal
  1.6 m beyond their footprint's north edge when that spot is walkable.
- **Registry.** `assets/registry.json` gains the 55 entries; integration takes
  the union with the other streams and recounts the revision. This branch does
  not bake `assets/world_mips/`: run `python3 tools/assets/world_surfaces/bake.py`
  after merging (its `--check` fails until then).
- **Known limits.** Coroa de Geada fronts mix dressed frost-stone runs with the
  shared timber gatehouse, bastions and watchtower; stone variants of those
  three pieces would complete the citadel look. The sculptures are stylized
  lofted forms (about 1,200–1,700 triangles), not sculpted high-poly bakes.

## Validation

Blender runs share `flock /tmp/tbg-seamless-blender.lock`.

```sh
TBG_BLENDER=~/.local/bin/blender python3 tools/assets/cli.py build <id>     # each arena_* / outlaw_* id
python3 tools/assets/cli.py validate $(ls asset_source/environment | grep -E '^(arena|outlaw)_' | sed 's/.json//')
python3 tools/assets/cli.py registry --check
python3 tools/world/arena_kit_layout.py --check [--mode sealed] [--footprints span]
python3 tools/world/outlaw_kit_layout.py --check
(cd tools/assets && python3 -m unittest tests.test_seamless_architecture)
blender -b --factory-startup --python tools/assets/previews/kit_showcase.py -- \
    layout.json assets out/ views.json 0                                     # assembled renders
```

All 55 assets validate with no findings (`visual_review` stays `pending` for the
owner). Evidence in `docs/evidence/media/origins-seamless-architecture/`:
`arena-showcase.jpg` and `outlaw-showcase.jpg` (Cycles renders of the assembled
layouts from the published lod0 GLBs), `arena-pieces.jpg` and `outlaw-pieces.jpg`
(factory perspective previews with triangles per LOD), and `arena-asset-lab.jpg`
and `outlaw-asset-lab.jpg` (installed 0.9.4.2 client, Asset Lab, private GPU
display).
