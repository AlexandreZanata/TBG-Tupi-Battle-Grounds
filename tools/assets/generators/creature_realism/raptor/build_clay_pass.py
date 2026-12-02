"""Standalone CR01 clay sculpt builder: generates editable `raptor_highpoly.blend` for clay inspection.

Run via Blender:
    blender --background --factory-startup --python build_clay_pass.py -- <out.blend> [--tertiary]
"""

import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from generators.creature_realism.raptor import accessories, anatomy, sculpt_detail, topology  # noqa: E402


def build_clay_scene(include_tertiary=False):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.scale_length = 1.0

    landmarks = anatomy.reference_landmarks()
    cage = topology.build_cage("Raptor_Canonical_Cage")
    hp_body, min_z = sculpt_detail.sculpt_highpoly(
        cage, subsurf_levels=3, include_tertiary=include_tertiary, name="Raptor_HighPoly_Body"
    )
    # Hide base cage in render; keep it preserved inside the .blend as editable source!
    cage.hide_render = True
    cage.hide_viewport = True

    eyes = accessories.build_eyeballs(landmarks, name="Raptor_HighPoly_Eyes", segs=24, rings=14)
    acc, _ = accessories.build_keratin_and_tongue(landmarks, high_poly=True)

    # Shift accessories & eyes by exact same grounding offset `-min_z`!
    for obj in (eyes, acc, cage):
        for v in obj.data.vertices:
            v.co.z -= min_z
        obj.data.update()

    # Print quick geometry & anatomical fit diagnostics!
    body_polys = len(hp_body.data.polygons)
    cage_polys = len(cage.data.polygons)
    acc_tris = sum(len(p.vertices) - 2 for p in acc.data.polygons)
    eye_tris = sum(len(p.vertices) - 2 for p in eyes.data.polygons)
    zs = [v.co.z for v in hp_body.data.vertices]
    ys = [v.co.y for v in hp_body.data.vertices]
    xs = [v.co.x for v in hp_body.data.vertices]
    saddle_pts = [v.co for v in hp_body.data.vertices if 0.12 <= v.co.y <= 0.20 and v.co.z > 0.78]
    print(f"CR01 CLAY METRICS: cage_quads={cage_polys} (~{cage_polys*2} tris), hp_quads={body_polys}, acc_tris={acc_tris}, eye_tris={eye_tris}")
    print(f"  AABB X:[{min(xs):.4f}, {max(xs):.4f}] Y:[{min(ys):.4f}, {max(ys):.4f}] Z:[{min(zs):.4f}, {max(zs):.4f}]")
    if saddle_pts:
        print(f"  Saddle station Y[0.12..0.20]: X:[{min(p.x for p in saddle_pts):.4f}, {max(p.x for p in saddle_pts):.4f}] "
              f"Z:[{min(p.z for p in saddle_pts):.4f}, {max(p.z for p in saddle_pts):.4f}]")
    return cage, hp_body, eyes, acc


def main():
    argv = sys.argv[sys.argv.index("--") + 1:]
    out_blend = Path(argv[0])
    include_tertiary = "--tertiary" in argv
    out_blend.parent.mkdir(parents=True, exist_ok=True)
    build_clay_scene(include_tertiary=include_tertiary)
    bpy.ops.wm.save_as_mainfile(filepath=str(out_blend))
    print(f"Saved high-poly clay sculpt: {out_blend}")


if __name__ == "__main__":
    main()
