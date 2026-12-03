# Colossal dinosaur masters

The public gameplay IDs are `ancestral-brontosaurus` and `tyrannosaurus-rex`. Their respective Asset Factory IDs are `ancestral_brontosaurus` and `tyrannosaurus_rex`. Both skins, skeletons, motions and all paint maps are original project work.

The diplodocid reference is the specimen-level redescription of Apatosaurinae. The model uses a low shoulder, a deep rib cage, six muscular cervical segments, an eight-segment tapered tail, columnar forefeet with medial thumb claws and broader hind feet. The 29.83 m length is an artistic scale for the encounter. [Tschopp, Mateus & Benson, PeerJ 857](https://doi.org/10.7717/peerj.857)

The tyrannosaur skull narrows ahead of the orbit. Its deeper posterior jaw, paired nasal ridges, raised counterbalancing tail, two-fingered hands and digitigrade hind limbs were developed against the museum reference skeletons. The 13.04 m length, soft tissues and pigmentation are artistic choices. [AMNH 5027](https://www.amnh.org/exhibitions/permanent/saurischian-dinosaurs/tyrannosaurus-rex) · [SUE, Field Museum](https://www.fieldmuseum.org/collection-item-iconic/sue)

## Editable files

| Species | Sculpt | Rig, UVs, materials and baked actions | Authored height |
|---|---|---|---|
| Brontosaurus | [Sculpt](brontosaurus/brontosaurus_highpoly.blend) | [Game master](brontosaurus/brontosaurus_canonical_gameready.blend) | [Height](brontosaurus/ancestral_brontosaurus_height.png) |
| Tyrannosaurus | [Sculpt](tyrannosaurus/tyrannosaurus_highpoly.blend) | [Game master](tyrannosaurus/tyrannosaurus_canonical_gameready.blend) | [Height](tyrannosaurus/tyrannosaurus_rex_height.png) |

The Blender sources open at metric scale. The game master contains all four skinned levels in one scene. Isolate the desired mesh in the Outliner for inspection. The Factory selects a single mesh and the rig for each GLB. The runtime receives baked FK curves and shares geometry, materials and rigging across its three paint schemes. [Skin manifest](../../assets/creatures/titan_skins.json)

## Rebuild

From the repository root, use Blender 4.5 LTS and the existing Asset Factory.

```sh
python3 tools/assets/cli.py build ancestral_brontosaurus tyrannosaurus_rex
python3 tools/assets/world_surfaces/bake.py
```

The checked-in GLBs contain color, tangent normals and packed occlusion, roughness and metallic maps. Both species use a 1024 px close-range color/normal atlas, followed by 512, 256 and 128 px on successive LODs. The Brontosaurus has a separate wet-eye material. Rest-space bounds and per-level triangle counts are in the validation reports produced by the Factory. The two contact files use animation frames at 30 Hz. [Brontosaurus contacts](../../assets/creatures/ancestral_brontosaurus/contacts.json) · [Tyrannosaurus contacts](../../assets/creatures/tyrannosaurus_rex/contacts.json)

To reproduce the study images, run the preview script with `brontosaurus`, `tyrannosaurus`, `scale`, `movie` or `variants` as the mode followed by an output directory. The scale study uses the production Relic Scout and forest Raptor. The motion reel uses the original GLBs, actor motion and terrain dressing in Blender.

```sh
blender -b -t 2 --python-exit-code 1 --python tools/assets/previews/titan_study.py -- scale /tmp/titan-study
blender -b -t 2 --python-exit-code 1 --python tools/assets/previews/titan_study.py -- movie /tmp/titan-frames
python3 tools/assets/previews/titan_reel.py /tmp/titan-frames /tmp/titan-motion.mp4
```

## Export measurements

| Species | LOD0–3 triangles | LOD0–3 file bytes | Materials | Joints | Clips |
|---|---|---|---:|---:|---:|
| Ancestral Brontosaurus | 5,368 / 3,500 / 1,726 / 440 | 2,664,688 / 1,432,112 / 1,114,256 / 947,008 | 2 | 40 | 18 |
| Tyrannosaurus rex | 9,622 / 4,978 / 1,646 / 480 | 4,556,796 / 1,986,000 / 1,048,204 / 813,028 | 1 | 36 | 20 |

The authored lengths are measured across the mesh in its rest pose. Each LOD carries the full animation library. The comparison reel samples twelve poses from each clip, and its cuts compress time. Client FPS and frame timing belong to the playtest measurements.
