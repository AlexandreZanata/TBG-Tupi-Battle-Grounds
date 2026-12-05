# Human skeleton, muscle and skin study

This offline Blender study uses the BodyParts3D 4.0 skeletal, muscle and exterior meshes in one native coordinate frame. The skin is the atlas surface with transferred MPFB weights. The MPFB GameEngine rig was fitted to atlas bone endpoints and retains its joint names and hierarchy. The skeleton uses rigid bindings, and the muscles and skin use blended weights. The three render states share the same camera and lighting.

The exterior preview adds removable charcoal shorts and the atlas sclera and iris surfaces. Disable both the garment and the skin's preview mask to restore the complete atlas skin. Layers are organized as separate collections to let artists inspect the internal anatomy.

## Reproduction

Download the PART-OF and IS-A OBJ archives and their element tables from the official archive. Build the pinned MPFB source extension and install it in the local Blender repository. A dedicated Blender profile keeps the artist's regular preferences separate. [BodyParts3D downloads](https://dbarchive.biosciencedbc.jp/en/bodyparts3d/download.html) · [MPFB v2.0.17](https://github.com/makehumancommunity/mpfb2/tree/v2.0.17)

```bash
anatomy_inputs=/tmp/tbg-human-anatomy-inputs
anatomy_output=/tmp/tbg-human-anatomy-review
export XDG_CONFIG_HOME="$anatomy_inputs/config"
export BLENDER_USER_CONFIG="$anatomy_inputs/config"
export BLENDER_USER_EXTENSIONS="$anatomy_inputs/extensions"
blender -b --command extension build \
  --source-dir "$anatomy_inputs/mpfb2-2.0.17/src/mpfb" \
  --output-filepath "$anatomy_inputs/mpfb-2.0.17.zip"
blender -b --command extension install-file -r user_default -e "$anatomy_inputs/mpfb-2.0.17.zip"
blender -b -t 6 --python-exit-code 1 --python tools/assets/previews/human_anatomy/build.py -- \
  --atlas "$anatomy_inputs/bodyparts3d.zip" "$anatomy_inputs/elements.txt" \
  --atlas "$anatomy_inputs/bodyparts3d-isa.zip" "$anatomy_inputs/isa-elements.txt" \
  --out "$anatomy_output"
```

## Scope

The anatomy is a curated surface study. Muscle weights are approximated from the fitted donor and do not represent physiological contraction. The preview is separate from game character recipes and registry entries. Runtime animation, rig integration and desktop correspondence are pending.

[Source credits and provenance](HUMAN-BODYPARTS3D-PROVENANCE.json)

## Blender evidence

Blender 4.5.17 LTS rendered all three states from the same 760 × 1120 studio camera.
The editable file contains 214 skeletal objects including cartilage, 70 muscle
objects and a 53-bone MPFB armature. The atlas exterior has 102,467 vertices,
all with joint weights. A headless check reopened the written Blender file
and rotated the left elbow by 30°. The skin kept its topology and 13,575
vertices moved by more than 1 mm. The three renders were inspected for layer
alignment and visible garment clipping.
