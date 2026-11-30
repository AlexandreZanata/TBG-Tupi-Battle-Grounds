# Authoring and inspecting Origins models

Use Blender 4.5 LTS with the bundled glTF exporter. The factory detects
`blender` on PATH. Set `TBG_BLENDER` to select a different local executable.

```sh
python3 tools/assets/cli.py doctor
python3 tools/assets/cli.py build raptor_forest
python3 tools/assets/cli.py validate raptor_forest
python3 tools/assets/cli.py preview raptor_forest
python3 tools/assets/cli.py preview raptor_forest --view wireframe
```

Recipes live under [asset_source](../../asset_source/) and select an existing
template by stable name. The AF03 family uses named cross sections in
[anatomy.py](../../tools/assets/generators/theropod/anatomy.py). The builder
lofts a closed body and welds the two front and two rear limbs to openings
in the collar and hip. Each knee, ankle, elbow and wrist has a center and
flanking loops. The ground offset and height are applied once across the
whole shape. Blender faces `-Y` and uses `+Z` for up. The GLB import
maps those to `+Z` and `+Y`.

The texture builder writes one 512-pixel base color PNG. The UV tiles,
welded connectivity and fixed triangulation stay stable across proportions.
A validator reads the finished GLB, checks the atlas for overlapping
interiors, and compares the UV and connectivity signature to the pinned
family profile. New topology needs a new family version. Edit the
[declared ranges](../../tools/assets/factory/templates.py) only with the
corresponding ART-002 contract decision.

Use the Asset Lab from the repository root. It reads the published registry
at startup. Up/Down selects a model and mouse drag and wheel control the
camera. V shows the first static subject's wireframe. For a repeatable
reference capture, supply both output paths and allow the renderer to settle.

```sh
flock -n -E 75 "/tmp/tbg-validation-$(id -u).lock" env CARGO_BUILD_JOBS=2 \
  cargo run --locked -p tbg-world-client -- --asset-lab --asset raptor_forest \
  --capture /tmp/origins-raptor.png --report /tmp/origins-raptor.json --capture-after 6
```

The registry identifies all three raptors as placeholders. The forest
pilot exports the Game Rig and Idle, Walk and Attack through the
\`theropod_light_pilot_v1\` template and is used by the offline prototype.
The other two presets remain static. The family-wide rigging, weight
and animation gates remain open.
[Asset roadmap](ROADMAP.md) · [Prototype report](../phases/RAPTOR-PROTOTYPE-01-REPORT.md)
