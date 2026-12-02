# Raptor anatomy refinement

Experimental asset review for `raptor_forest`. The published v0.4.1 asset and registry are still the approved game assets on this base. The comparison uses the closer v0.5 Raptor candidate, which is byte-identical to the original CR03 export (Git blob `f9826e3d807de65670ba98d46774c028e97eaf94`) and incorporates the first quad-cage sculpt. See the [CR03 pilot report](CR01-CR03-RAPTOR-REPORT.md).

The existing audit covers all six families. This pass regenerates Raptor evidence and uses the experimental recipe with the SR rig contract. [CR00 baseline audit](CR00-BASELINE-AUDIT.md)

## Anatomical decisions

- The nasal bridge runs into a broader blunt premaxilla. The brow steps gradually into the upper jaw and the adductor gives the rear cheek more depth. The tapered lids follow the eye and the oval nostril recess is part of the surface.
- The mandible has a heavier heel and rounds off into a longer dentary. Shorter upper crowns and the inset lower row reduce exposed teeth at rest while the original jaw animation opens both rows on attack.
- The ribs, throat, pelvis and tail have linked volumes. The proximal tail carries the greatest mass and tapers into a flattened distal section. The calf, hock and wrist have more differentiated profiles around their existing joints.
- The palette follows the generated studies with shaded olive on the back, irregular charcoal mottling and a pale jaw and throat. The scales transition from finer snout pebbles to broader cheek scales, and the cornea and skin use distinct roughness. The generated studies guided the sculpt and materials by eye. [ART-014](../assets/contracts/ART-014-licensing-and-provenance.md)
- The proportions use the dromaeosaurid range of cranial profiles and the jugal, lacrimal and calcaneum landmarks from Deinonychus fossils. The scaled skin follows the fantasy mount's established identity. [Dromaeosaurid cranial research](https://pmc.ncbi.nlm.nih.gov/articles/PMC11020771/) · [Turner et al., figure 36](https://zenodo.org/records/5399652)

## Regeneration

Run from the worktree root. Supply the previous CR03 candidate for a matched comparison. The studio script uses the same rest pose, world-space camera, lighting and resolution for both GLBs.

```bash
raptor_out=asset_source/creature_realism/raptor
raptor_tool=tools/assets/generators/creature_realism/raptor
blender -b -t 6 --factory-startup --python-exit-code 1 --python "$raptor_tool/build_clay_pass.py" -- "$raptor_out/raptor_clay.blend"
blender -b -t 10 --factory-startup --python-exit-code 1 --python "$raptor_tool/__init__.py" -- "$raptor_out" --recipe "$raptor_out/raptor_forest_cr.json"
blender -b -t 4 --factory-startup --python-exit-code 1 --python "$raptor_tool/verify_deformations.py" -- "$raptor_out/raptor_forest_cr.glb" "$raptor_out/deformations.json"
python3 "$raptor_tool/extract_textures.py" "$raptor_out/raptor_forest_cr.glb" "$raptor_out/textures"
blender -b -t 4 --factory-startup --python-exit-code 1 --python tools/assets/previews/raptor_anatomy_comparison.py -- /path/to/prior/raptor_forest_cr.glb "$raptor_out/renders/before"
blender -b -t 4 --factory-startup --python-exit-code 1 --python tools/assets/previews/raptor_anatomy_comparison.py -- "$raptor_out/raptor_forest_cr.glb" "$raptor_out/renders/after"
```

Validate the experimental GLB by passing the Asset Factory's rigged SR template to its inspector. The similarly named `theropod_light_v1` template is the unrigged blockout template.

```bash
PYTHONPATH=tools/assets python3 - "$raptor_out/raptor_forest_cr.glb" <<'PYTHON'
import json
from pathlib import Path
import sys

from factory.paths import CONFIG, LIMITS
from factory.templates import expectation
from generators.theropod_family import SR_TEMPLATE
from validators.glb import inspect

data = Path(sys.argv[1]).read_bytes()
budget = CONFIG["budgets"]["creature"]
metrics, findings, checks = inspect(data, expectation(SR_TEMPLATE), budget, LIMITS)
print(json.dumps({"metrics": metrics, "findings": findings, "checks": checks}, indent=2))
sys.exit(bool(findings) or len(data) > budget["asset_bytes"])
PYTHON
```

## Verification

Blender 4.5.17 LTS produced a neutral clay sculpt with 167,328 body faces. The clay body measures 1.789 m high in rest pose. The shaded high-poly head and flank were also inspected under the studio lights. The lip seam retains a visible rear opening in the close-up. The extreme eye macro shows slight faceting around the upper eyelid. The attack macro shows a few pale texels around the inner gum near the hinge.

The first textured review exposed a flat patch where the angle-based unwrap pinched the shoulder collar. The Game Ready UV pass now projects those folded faces by surface angle independently of the torso and forearm. The corrected dry atlas had one shoulder triangle under one texel out of 372 examined across both sides. The re-baked final GLB removes the angular shoulder patch in the same studio view and fits the existing texture and material budgets.

- Final GLB inspection returned zero findings across all eight categories. The export is 14,217,496 bytes and contains 8,814 triangles, 7,287 exported vertices, 2 materials and 6 embedded textures. Color and normal maps are 2048 px for the body and 512 px for the eyes. Packed ORM maps are 1024 and 256 px.
- The candidate reused the v0.5 asset's 28-joint hierarchy, two sockets and exact animation sample times for seven clips. The largest absolute rest world-matrix component delta was `1.56e-6`.
- The Blender deformation report sampled 15 poses and found zero degenerate triangles and both sockets at unit scale. Jaw opening measured 40° in `Attack@5` and 44° in `AttackLow@7`.

## Studio evidence

The matched plates show the prior v0.5 Raptor and the final experimental GLB at rest. Supplementary views cover the front, rear, game-style top angle, eye, open mouth, feet, surface detail, wireframe, walk, attack and mounted poses. The mounted stills use the base worktree's published `raptor_saddle`, `human_base` and `besta_tupi`. The near blanket edge and rider thigh read separately in the inspected saddle close-up.

## Pending review

Promotion, variant migration and the other creature families follow the owner's visual approval. The game checks for Linux, Windows and desktop web remain pending, including mounted motion with equipment in the client. The experimental GLB and authoring artifacts are local review deliverables.
