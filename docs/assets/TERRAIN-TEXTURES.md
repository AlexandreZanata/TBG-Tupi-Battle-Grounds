# Terrain textures — Semi-Realistic Forest Terrain

Seamless PBR layers for the ground of the online regions, produced offline
by the Asset Factory (Blender 4.5 headless plus numpy) and blended in the
client by a splat material. Nothing here runs at gameplay time and the server
never loads a texture.

## Art direction

A natural tropical forest floor with a prehistoric-fantasy identity, readable
from the game camera (about 13 m away, 40 degrees down). Detail lives in the
textures, never in extra geometry. Avoid saturated green, plastic sheen, blur,
obvious repeats, artificial noise and harsh contrast. Base color carries no
directional light or shadow; occlusion is a separate channel.

| Layer | Look | Height (A channel) |
| --- | --- | --- |
| 0 `grass` | Short blades in six directions grouped into leaning clumps, greens with dry yellowish blades, small exposed soil | 0.45–1.00 (highest: grass overgrows path edges) |
| 1 `forest_soil` | Dark organic soil, overlapping dry leaves in four orientations, crumbs and twigs | 0.30–0.66 |
| 2 `dirt_path` | Compacted earth, mottling, faint drying cracks, half-buried pebbles and gravel | 0.24–0.82 (pebbles high) |
| 3 `wet_soil` | Damp dark mud for banks: clods, silt ripples, glossier puddles, a few stones | 0.04–0.36 (lowest) |

The last two array layers come from the shared geological library. Bedded
rock uses folded mineral bands and 4.7 cm of source relief. Nest gravel
combines chipped pebbles with ochre loam and 3.6 cm of relief. Both repeat
at 2.75 m. The den uses a dark mineral tint on exposed beds.

## Proposals

Same pipeline, only recipe parameters differ (`asset_source/terrain/proposal_*.json`):

- **A — Tropical Natural** (default; owner-approved 2026-12-01): natural greens, brown soil, dull dry leaves.
- **B — Dense Ancestral Forest**: darker greens, rich humid soil, more litter, wetter banks.
- **C — Golden Wildlands**: olive grass with more dry blades, ochre earth, a savanna feel.

## Contract with the client

Per proposal `P` in `assets/terrain/<P>/`, three PNG files, each the four
1024×1024 layers stacked vertically in layer order (layer 0 at the top, so each
file is 1024×4096, downsampled cleanly in linear light from 2048×2048 Cycles 3D bakes):

| File | Format | Content |
| --- | --- | --- |
| `albedo_height.png` | RGBA8; RGB sRGB, A linear | base color; height 0..1 |
| `normal.png` | RGB8 linear | tangent-space normal `n * 0.5 + 0.5`, OpenGL convention: +X image right, +Y image top (green up), +Z out |
| `orm.png` | RGB8 linear | R ambient occlusion, G roughness, B metallic (always 0) |

`assets/terrain/manifest.json` lists the files with SHA-256 and byte sizes,
the layer order, recommended tiling per layer in meters per repeat (grass
3.0, forest soil 3.5, dirt path 2.5, wet soil 3.0), the height ranges, the
blend constants, the recipe hash, the seed and the Blender version.

The three files in `assets/terrain/STONE/` hold two shared 1024×1024 layers
each (`bedded_rock`, `nest_gravel`). Their manifest records the seed, layer order and content hashes.

Client guidance:

- Join the selected four soil layers and two geological layers in three
  six-layer GPU arrays. Load `albedo_height` as
  sRGB (alpha stays linear in sRGB formats) and the other two as linear.
- Generate mipmaps when loading (the PNGs carry only level 0) and sample
  with repeat addressing, linear filtering and anisotropy where supported.
- Rotate each soil layer in world space and warp the sample position with
  continuous low-frequency noise across chunk borders.
- Height blending with per-vertex weights `w_i` (summing to 1):
  `s_i = h_i * height_scale + w_i` for layers with `w_i > 0`,
  `b_i = max(s_i - (max_j s_j - depth), 0)`, normalized; the manifest's
  defaults are `height_scale = 0.55`, `depth = 0.18`. This gives the
  crisp, natural grass-over-path edges of the previews instead of a blur.
- Macro variation (large tonal changes across the map) belongs to the
  client in world space, for example a low-frequency tint, so a tile never
  carries a recognizable large blotch.

The selected proposal with the shared geology occupies 72 MiB in three
1024×1024×6 RGBA8 arrays at mip level zero, approximately 96 MiB with mipmaps.

## How the layers are made

`tools/assets/terrain/cycles_3d_bake.py` constructs genuine 3D periodic
botanical and geological ground patches in Blender 4.5 Cycles (OptiX GPU):
~5,000 arched V-fold 3D grass blades & ground herbs (`grass`), ~960 curled
tropical leaves, crooked twigs & buried stones (`forest_soil`), compacted earth
with drying micro-cracks & angular faceted trail shards (`dirt_path`), muddy
bank silt with flat mirror-wet standing puddles (`wet_soil`), stepped fractured
sedimentary shelves (`bedded_rock`), and arid clay-loam with multi-scale angular
scree (`nest_gravel`). Every 3D scatter instance wraps deterministically across
`[0, tile]^2` and combines with per-pixel 4D-toroidal procedural micro-detail
inside a padded interior Cycles bake (`2176 px` cropped to `2048 px`, then
2× linear-box-downsampled to `1024 px`). On the host, `build.py` and `stone.py`
stretch height into each layer's documented range, blend physical 3D tangent
normals with macro slope normals, fuse raytraced Cycles AO with multi-radius
cavity AO, and write deterministic maximally compressed PNGs.

## Commands

```sh
python3 tools/assets/cli.py terrain build                 # all proposals; about 1 min each with 2 Blender threads
python3 tools/assets/cli.py terrain build --proposal A
python3 tools/assets/cli.py terrain preview --proposal A  # tile sheet and game-camera render in .local/asset-factory/terrain/
PYTHONPATH=tools/assets python3 -m terrain.stone          # rebuild the shared geological layers alone
PYTHONPATH=tools/assets python3 -m unittest discover -s tools/assets/terrain/tests
```

The same recipe and seed rebuild byte-identical PNGs on the same machine
(checked by rebuilding all three proposals and comparing hashes). A new
ground variation needs only a new recipe file; no Rust changes.

## Review images

`.local/asset-factory/terrain/` (not committed): `<p>-tiles.png` shows each
layer tiled 3×3 (flat, lit, height) to expose seams and repetition;
`<p>-game-view.png` is a 24 m patch rendered from the game camera with the
raptor for scale, mixing the four layers with the client's height blending
on 1 m vertex weights.

## Known limitations

- Within one tile some mid-scale tone variation can still repeat over large
  open areas; the client's world-space macro variation is expected to hide it.
- No GPU texture compression yet (KTX2/BC7 are not enabled in the client);
  the budget above is uncompressed.
- The previews are offline Cycles renders, not captures from the Bevy
  client; client captures and frame-time measurements belong to the
  integration step.
