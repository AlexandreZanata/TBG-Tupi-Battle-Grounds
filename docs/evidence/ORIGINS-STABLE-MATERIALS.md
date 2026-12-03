# Mount Stable materials

The outpost now uses broader bundles of thatch, softer wood grain and continuous plank grooves. The six kit pieces share these changes. In the lodge, four pairs of coplanar triangles on the undersides of a leather drape and its wooden rail overlapped by a summed 0.1032 m². Raising the drape and reducing its thickness removed all four pairs. A scan of all six final meshes found zero same-facing pairs with more than 0.5 cm² of shared area on planes rounded to five decimal places.

## Base-mip sampling

The following values compare the original GLBs in `0cdeebde` with the refined assets. The RMS columns give the difference between each shaded texel and its 7 × 7 neighbourhood mean. Lower values indicate less variation at this sampling footprint. The normal angle is the 90th percentile of the deviation from the tangent-space surface normal.

| Material | RMS before | RMS after | Reduction | Normal angle before → after | Median roughness before → after |
|---|---:|---:|---:|---:|---:|
| Stable timber | 0.01627 | 0.00680 | 58.2% | 69.16° → 25.26° | 0.835 → 0.843 |
| Stable planks | 0.01938 | 0.00685 | 64.7% | 40.15° → 24.26° | 0.796 → 0.847 |
| Stable thatch | 0.07081 | 0.00947 | 86.6% | 70.58° → 12.07° | 0.894 → 0.894 |
| Lodge timber | 0.01604 | 0.00686 | 57.2% | 69.54° → 25.02° | 0.835 → 0.839 |
| Lodge planks | 0.01930 | 0.00679 | 64.8% | 40.71° → 24.28° | 0.796 → 0.847 |
| Lodge thatch | 0.07072 | 0.00942 | 86.7% | 70.58° → 11.68° | 0.894 → 0.898 |
| Forest raptor skin | 0.05193 | 0.02575 | 50.4% | 47.09° → 19.79° | 0.626 → 0.711 |
| Forest raptor A skin | 0.05758 | 0.02790 | 51.5% | 47.48° → 20.00° | 0.626 → 0.711 |
| Forest raptor C skin | 0.05341 | 0.02705 | 49.4% | 47.29° → 19.86° | 0.626 → 0.711 |

The offline probe reads the embedded base colour, tangent normal and packed roughness. A fixed oblique light and a small roughness-weighted highlight expose fine variations. The building samples stay inside each material's trim. Raptor samples stay three texels inside rasterized UV islands and use the same baseline roughness mask (≥ 0.42) for both versions, yielding 2.339–2.340 million samples per skin. Motion, shadows and renderer AA are evaluated separately in the game.

To reproduce the table from the refined checkout, run the [probe](../../tools/assets/world_surfaces/measure_stable.py) with Python, NumPy, OpenCV and Pillow.

```sh
OPENBLAS_NUM_THREADS=1 python3 tools/assets/world_surfaces/measure_stable.py --baseline 0cdeebde
```

## Protected geometry and tissue

Each of the three raptors retains 8,798 triangles, 28 joints and seven clips. The Blender finish used the original baked images and the same dry-skin filter now present in the generator. In each GLB, only the three skin PNG buffer views changed. All 192 other buffer views matched byte for byte, including vertex attributes, UVs, weights, tangents, inverse bind matrices, animation samples and the eye textures. Pixels with original roughness ≤ 0.40 matched exactly in all three skin maps. Ambient occlusion and metallic channels matched across the entire atlas. The mean dry-skin colour shift stayed below 0.003 of one 8-bit step in every channel for every variant.

The building generator extends each material's own border into a gutter of 32 colour texels and 16 normal/ORM texels on the main buildings, or 16 and 8 respectively on the smaller props. The raptor UV layout retains its original 20-texel bake extension. The main raptor has 461 rasterized islands with a minimum inter-island spacing of 11 texels at 2048². The Asset Factory passed structural and budget checks for all nine assets.
