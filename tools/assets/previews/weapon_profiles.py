"""Render two-slot equipment profiles from the actual production GLBs in Blender.

Run blender -b -t 2 --python-exit-code 1 -P tools/assets/previews/weapon_profiles.py [-- --only ID ...].
"""

import sys
from pathlib import Path
from math import atan2

import bpy
import numpy as np
from mathutils import Quaternion, Vector

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / 'assets/ui/weapon_profiles'
# Show the bow limbs and the twin barrels obliquely; long guns read best in profile.
VIEWS = {
    'besta_tupi': (.53, -.35, .85),
    'bacamarte_silex': (.95, -.20, .28),
    'carabina_explorador': (.97, -.12, .23),
    'pistola_silex_dupla': (.68, -.18, .72),
    'arco_longo_ipe': (.85, -.45, .23),
    'arco_explorador': (.85, -.45, .23),
    'mosquete_cacador_alfa': (.91, -.14, .38),
    'besta_aprendiz': (.53, -.35, .85),
    'bacamarte_aprendiz': (.95, -.20, .28),
}


def render(name, direction):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    bpy.ops.import_scene.gltf(filepath=str(ROOT / 'assets/equipment' / name / 'lod0.glb'))
    # visible_get() skips the importer's hidden bone-shape mesh of skinned (ART-015) weapons.
    meshes = [ob for ob in scene.objects if ob.type == 'MESH' and ob.visible_get() and not ob.hide_render]
    points = np.asarray([list(ob.matrix_world @ v.co) for ob in meshes for v in ob.data.vertices])
    normal = Vector(direction).normalized()
    camera_rotation = (-normal).to_track_quat('-Z', 'Y')
    right = camera_rotation @ Vector((1, 0, 0))
    up = camera_rotation @ Vector((0, 1, 0))
    xy = points @ np.array([list(right), list(up)]).T
    _, axes = np.linalg.eigh(np.cov(xy.T))
    x, y = axes[:, -1]
    if x < 0:
        x, y = -x, -y
    rotation = camera_rotation @ Quaternion((0, 0, 1), atan2(y, x) - .08)
    right, up = rotation @ Vector((1, 0, 0)), rotation @ Vector((0, 1, 0))
    basis = np.array([list(right), list(up), list(normal)])
    local = points @ basis.T
    low, high = local.min(axis=0), local.max(axis=0)
    center = Vector((.5 * (low + high)) @ basis)
    camera = bpy.data.objects.new('Profile camera', bpy.data.cameras.new('Profile lens'))
    scene.collection.objects.link(camera)
    camera.data.type = 'ORTHO'
    camera.data.ortho_scale = max(high[0]-low[0], 2.8*(high[1]-low[1])) * 1.075
    camera.location = center + normal * 6
    camera.rotation_euler = rotation.to_euler()
    scene.camera = camera
    for label, offset, energy, color in (
        ('Key', normal*2+up*2-right, 310, (1.,.90,.75)),
        ('Fill', normal+right*2, 170, (.78,.89,1.)),
        ('Rim', -normal+right+up*2, 370, (1.,.82,.58)),
    ):
        light = bpy.data.lights.new(label, 'AREA')
        light.energy, light.shape, light.size, light.color = energy, 'DISK', 2., color
        ob = bpy.data.objects.new(label, light)
        scene.collection.objects.link(ob)
        ob.location = center + offset
        ob.rotation_euler = (-offset).to_track_quat('-Z','Y').to_euler()
    scene.world = bpy.data.worlds.new('Softbox')
    scene.world.color = (.32,.32,.32)
    scene.render.engine = 'CYCLES'
    scene.cycles.samples = 12
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = 560, 200
    scene.render.image_settings.color_mode = 'RGBA'
    scene.render.filepath = str(OUT / (name+'.png'))
    bpy.ops.render.render(write_still=True)


OUT.mkdir(parents=True, exist_ok=True)
# `-- --only ID ...` re-renders just those profiles, leaving the other PNGs untouched.
ARGS = sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else []
ONLY = set(ARGS[ARGS.index('--only') + 1:]) if '--only' in ARGS else set()
if ONLY - set(VIEWS):
    raise ValueError(f'unknown weapon profile: {sorted(ONLY - set(VIEWS))}')
for item, angle in VIEWS.items():
    if not ONLY or item in ONLY:
        render(item, angle)
