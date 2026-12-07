"""Creature Realism pipeline entry for Parasaurolophus ("Coroa Ancestral", young/adult/alpha).

Runs either through the official Asset Factory (`parasaurolophus.build`) or standalone
from Blender for fast clay/textured experimental iteration:
    blender --background --factory-startup --python __init__.py -- <recipe.json> <out_dir> [--clay <blend>]
"""

import json
import sys
from pathlib import Path

if str(Path(__file__).resolve().parents[3]) not in sys.path:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from generators import parasaurolophus_family as p_family  # noqa: E402
from generators.creature_realism.herbivores import cage_ops, eyes_and_keratin, pipeline  # noqa: E402
from generators.creature_realism.parasaurolophus import (  # noqa: E402
    rig_and_weights,
    sculpt_detail,
    shading,
    topology,
)
from generators.parasaurolophus.forms import FORMS  # noqa: E402
from generators.parasaurolophus.strikes import STRIKES  # noqa: E402


class _ParasaurolophusOps:
    @staticmethod
    def build_cage(frame, stage, name):
        return topology.build_cage(frame, stage, name=name)

    @staticmethod
    def sculpt_highpoly(cage_obj, landmarks, stage, subsurf_levels, include_tertiary, name):
        return sculpt_detail.sculpt_highpoly(
            cage_obj, landmarks, stage,
            subsurf_levels=subsurf_levels,
            include_tertiary=include_tertiary,
            name=name,
        )

    @staticmethod
    def build_accessories(landmarks, stage, high_poly):
        return eyes_and_keratin.build_herbivore_accessories(
            landmarks["tongue_stations"],
            landmarks["tongue_tip"],
            landmarks["hoof_entries"],
            high_poly=high_poly,
            name_prefix=f"ParasaurolophusS{stage}",
        )

    @staticmethod
    def tag_highpoly_zones(hp_obj, landmarks, stage):
        shading.tag_highpoly_zones(hp_obj, landmarks, stage)

    @staticmethod
    def skin_material(appearance, landmarks, stage, seed):
        return shading.skin_material(appearance, landmarks, stage, seed=seed)

    @staticmethod
    def eye_config():
        # Expressive warm golden-hazel herbivore eye with calm horizontal-oval pupil
        return {
            "pupil_rx": 0.145,
            "pupil_ry": 0.095,
            "iris_r": 0.340,
            "warm_tint": (1.06, 0.92, 0.74),
        }

    @staticmethod
    def compute_body_weights(obj, bones, landmarks, stage):
        return rig_and_weights.compute_body_weights(obj, bones, landmarks, stage)

    @staticmethod
    def uv_splits(landmarks):
        return landmarks["neck_split_y"], landmarks["tail_split_y"], 1.58

    @staticmethod
    def extra_shrinkwrap_protected():
        return (cage_ops.REGION_CREST_RIM, cage_ops.REGION_BEAK_UPPER, cage_ops.REGION_BEAK_LOWER)


def build(recipe, out_dir=None, source_dir=None, clay_only_path=None):
    """Build one Parasaurolophus stage (`young`, `adult`, or `alpha`) through Creature Realism."""
    return pipeline.build_herbivore_cr(
        recipe,
        out_dir,
        p_family,
        FORMS,
        STRIKES,
        _ParasaurolophusOps,
        source_dir=source_dir,
        clay_only_path=clay_only_path,
    )


def _main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    recipe_path = Path(argv[0])
    out_dir = Path(argv[1])
    out_dir.mkdir(parents=True, exist_ok=True)
    raw = json.loads(recipe_path.read_text(encoding="ascii"))
    recipe = raw if "sections" in raw else {
        **raw,
        "sections": {"anatomy": raw["anatomy"], "appearance": raw["appearance"]},
    }
    clay = argv[argv.index("--clay") + 1] if "--clay" in argv else None
    src = argv[argv.index("--source") + 1] if "--source" in argv else None
    build(recipe, out_dir=None if clay else out_dir, source_dir=src, clay_only_path=clay)


if __name__ == "__main__":
    _main()
