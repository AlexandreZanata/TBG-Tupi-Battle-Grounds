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
flock /tmp/tbg-blender.lock python3 tools/assets/cli.py build ancestral_brontosaurus tyrannosaurus_rex
python3 tools/assets/world_surfaces/bake.py
```

The checked-in GLBs contain color, tangent normals and packed occlusion, roughness and metallic maps. Both species use a 2048 px close-range color and normal atlas, followed by 512, 256 and 128 px on successive LODs. Their wet-eye materials have separate 512 px close-range color and normal maps. Rest-space bounds and per-level triangle counts are in the validation reports produced by the Factory. The two contact files use animation frames at 30 Hz. [Brontosaurus contacts](../../assets/creatures/ancestral_brontosaurus/contacts.json) · [Tyrannosaurus contacts](../../assets/creatures/tyrannosaurus_rex/contacts.json)

To reproduce the study images, run the preview script with `brontosaurus`, `tyrannosaurus`, `scale`, `movie` or `variants` as the mode followed by an output directory. The scale study uses the production Relic Scout and forest Raptor. The motion reel uses the original GLBs, actor motion and terrain dressing in Blender.

```sh
flock /tmp/tbg-blender.lock blender -b -t 2 --python-exit-code 1 --python tools/assets/previews/titan_study.py -- scale /tmp/titan-study
flock /tmp/tbg-blender.lock blender -b -t 2 --python-exit-code 1 --python tools/assets/previews/titan_study.py -- movie /tmp/titan-frames
python3 tools/assets/previews/titan_reel.py /tmp/titan-frames /tmp/titan-motion.mp4
```

## Original export measurements

| Species | LOD0–3 triangles | LOD0–3 file bytes | Materials | Joints | Clips |
|---|---|---|---:|---:|---:|
| Ancestral Brontosaurus | 5,368 / 3,500 / 1,726 / 440 | 2,664,688 / 1,432,112 / 1,114,256 / 947,008 | 2 | 40 | 18 |
| Tyrannosaurus rex | 9,622 / 4,978 / 1,646 / 480 | 4,556,796 / 1,986,000 / 1,048,204 / 813,028 | 1 | 36 | 20 |

These figures describe the first wild exports. Authored lengths are measured across the mesh in its rest pose. Each LOD carries the full animation library. The comparison reel samples twelve poses from each clip, and its cuts compress time. Client FPS and frame timing belong to the playtest measurements.

## Playable mounts and coats

The mount and wild variants use the same anatomical cage and high-poly
generator for each species. The mount recipes keep the proposed 7.40 m
Tyrannosaurus and 12.60 m Brontosaurus lengths for the playable forms.
The saddle and rider sockets stay on their corresponding spine joints.

The six market coats use the canonical mount's baked albedo as their input.
Each named coat in `asset_source/creatures/` sets a three-tone palette.
The derived GLBs preserve every geometry, animation, skinning, eye, normal
and ORM buffer. Their provenance records the exact source GLB digests.
The build for a derived coat uses NumPy and Pillow. The registry check has
no dependency on either package.

Brontosaurus body faces carry a distinct tag from teeth, so distant levels
retain the full tail, torso and neck when tiny mouth parts are discarded.
The lower-level cleanup drops isolated decimation remnants with fewer than
four triangles. The closed-shell check still runs on all exported meshes.

The finished Brontosaurus withers use a separate local measure for the
tread height, where the barrel narrows. The revised stirrups are 14 cm
higher and 10.8 cm closer to the centerline per side. The Tyrannosaurus
stirrups are 3 cm higher. Saddle and rider attachment names and seat
offsets preserve the gameplay socket contract.

Build the canonical meshes before deriving the coats.

```sh
flock /tmp/tbg-blender.lock python3 tools/assets/cli.py build \
  tyrannosaurus_mount brontosaurus_mount tyrannosaurus_rex ancestral_brontosaurus \
  tyrannosaurus_saddle brontosaurus_saddle --force
python3 tools/assets/cli.py build \
  tyrannosaurus_forest tyrannosaurus_russet tyrannosaurus_obsidian \
  brontosaurus_fern brontosaurus_clay brontosaurus_stoneback --force
python3 tools/assets/world_surfaces/bake.py
python3 -S tools/assets/cli.py registry --check
```

Measure the mounted envelope at 30 Hz from the canonical Linux exports and
render studio plates with fixed camera, light and clip frames.

```sh
flock /tmp/tbg-blender.lock blender -b -t 2 --factory-startup --python-exit-code 1 \
  --python tools/assets/previews/titan_mount_envelope.py -- assets /tmp/titan-mount-envelope.json
flock /tmp/tbg-blender.lock blender -b -t 2 --factory-startup --python-exit-code 1 \
  --python tools/assets/previews/titan_mount_plates.py -- assets /tmp/titan-mount-plates
python3 tools/assets/previews/titan_atlas_audit.py assets /tmp/titan-atlas-audit.json
```

| Export | Triangles by LOD | Closest body color and normal |
|---|---|---|
| Tyrannosaurus mount and market coats | 7,306 / 4,500 / 1,820 | 2048 px |
| Brontosaurus mount and market coats | 5,368 / 3,424 / 1,374 | 2048 px |
| Wild Tyrannosaurus rex | 7,306 / 4,500 / 1,820 / 540 | 2048 px |
| Ancestral Brontosaurus | 5,368 / 4,494 / 1,814 / 534 | 2048 px |

The market assets add 76,211,201 uncompressed bytes across their three
levels and provenance files. The figure excludes portraits and world mips.

Straight mounted locomotion in the sampled default explorer pose reaches
3.34 m high and 1.43 m wide for Tyrannosaurus when including stops and
mounted turns. Brontosaurus reaches 3.80 m high and 2.91 m wide in
straight locomotion, and 6.64 m wide during a pivot. Its HeavyStomp peak
is 7.25 m high and its TailSweep reaches 9.91 m wide. These values are
the dimension of the sampled visual meshes in world units. The region
catalog owns collision and passage.

[Brontosaurus and Tyrannosaurus saddles in Linux Asset Lab](../../docs/evidence/media/origins-titan-mounts/saddles-asset-lab.jpg) · [Market coats in Asset Lab](../../docs/evidence/media/origins-titan-mounts/ranch-coats-asset-lab.jpg) · [Market portraits rendered in Blender](../../docs/evidence/media/origins-titan-mounts/ranch-coats-blender.jpg)

The Blender mounted check sampled 3,095 frames across the 42 mount clips.
It measures stock-explorer leg reach from the animated mount sockets and
authored riding positions. The highest measured ankle distance stayed
within the default leg chain on both sides. The separate native Asset Lab
comparison shows the fitted stirrups at rest.

The deformation audit checked 21,157 frames across all 14 published titan
LOD files. Every evaluated vertex was finite. Tyrannosaurus still has
edges falling below 10% of their bind lengths near the end of its Death
clip, especially in its two closest levels. Two such occurrences per
near LOD remain on the Brontosaurus mount during Death. The wild
Brontosaurus recorded zero such occurrences. The atlas audit found zero
normal blue-channel values below 135 and zero AO values below 55 in the
sampled LOD0 UV interiors.

The matched studio frames cover profile, head, open mouth, both distant
mount LODs and the authored seated pose. The native capture shows the
additional runtime IK applied to the boots and support hand.
[Brontosaurus studio comparison](../../docs/evidence/media/origins-titan-mounts/brontosaurus-studio-comparison.jpg) · [Tyrannosaurus studio comparison](../../docs/evidence/media/origins-titan-mounts/tyrannosaurus-studio-comparison.jpg)

The wild before and after plate shows the original accessory-only
Brontosaurus LOD2 beside the restored silhouette. The shaded and neutral
clay plates come from the editable high-poly masters. The exported
Tyrannosaurus still shows a small reddish mark behind the eye in the
close-up. [Wild comparison](../../docs/evidence/media/origins-titan-mounts/titans-wild-studio.jpg) · [High-poly and clay studies](../../docs/evidence/media/origins-titan-mounts/titans-sculpt-studio.jpg)
