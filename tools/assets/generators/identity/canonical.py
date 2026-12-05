"""Build the neutral survivor once and finish it as the `identity_human` canonical (ART-016).

The neutral recipe runs through the survivor pilot unchanged except for outfit 6 (bald, bare face, plain
starter garment). The finished mesh is renamed `body`, gains the overlay UV map (`TEXCOORD_1`) and a skin
weight bake for the tint mask.
"""

import numpy as np

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from generators import humanoid, identity_family
from generators.humanoid import shading
from generators.humanoid.survivor.patches import TILES
from generators.sculpt import bake as baking

from . import overlay_uv

# The survivor's reference pelvis height (skeleton.MIDLINE); the grounded rig sits `ground` lower.
PELVIS_Z = 0.965
HEAD_TILES = ("face", "vermilion", "oral_cavity")
ARM_JOINTS = ("upperarm", "forearm", "hand", "thumb", "index", "middle", "ring", "pinky")
TORSO_JOINTS = ("pelvis", "spine_01", "spine_02", "spine_03", "clavicle")
# The body's neck top hides inside the head patch; behind the ears it crosses out of the head surface
# where its hidden (dark) top begins. Tuck it this far under the head surface, fully above TUCK_Z[1].
TUCK_DEPTH_M = 0.003
TUCK_Z = (1.545, 1.585)


def survivor_recipe(recipe):
    """The humanoid pilot recipe of the neutral canonical, from the identity recipe's colours."""
    appearance = dict(recipe["sections"]["appearance"])
    appearance["outfit"] = float(identity_family.OUTFIT)
    # The survivor shader reads a paint colour; outfit 6 paints none on the skin.
    appearance.update({f"paint_{channel}": 0.0 for channel in "rgb"})
    return {**recipe, "template": "humanoid_base_v1",
            "sections": {"anatomy": dict(identity_family.NEUTRAL_ANATOMY), "appearance": appearance}}


def bake_skin_weight(store):
    """A `humanoid.build` hook: bake 1 on skin and 0 on cloth and leather from the sculpt's paint."""
    def hook(body, sculpt, cage, marks):
        appearance = store["appearance"]
        material = shading.skin_material(appearance, marks, store["seed"], skin_weight=True)
        original = sculpt.data.materials[0]
        sculpt.data.materials[0] = material
        image = baking.new_image("skin_weight", shading.COLOR_SIZE, "Non-Color")
        baking.bake(body, [sculpt], cage, [(image, "DIFFUSE", {"COLOR"}, 4, True)])
        nodes = body.active_material.node_tree.nodes
        nodes.remove(nodes["bake_target"])
        store["skin"] = baking.pixels(image)[..., 0].copy()
        sculpt.data.materials[0] = original
        bpy.data.images.remove(image)
    return hook


def ground_offset(armature):
    return PELVIS_Z - armature.data.bones["pelvis"].head_local.z


def _dominant_joints(body):
    names = {group.index: group.name for group in body.vertex_groups}
    dominant = []
    for vertex in body.data.vertices:
        best = max(vertex.groups, key=lambda item: item.weight, default=None)
        dominant.append(names[best.group] if best else "root")
    return dominant


def _tile(u, v):
    if u < 0.5:
        return "body"
    for name, (x0, y0, x1, y1) in TILES.items():
        if x0 <= u <= x1 and y0 <= v <= y1:
            return name
    return "gap"


def _chart(tile, joints, center_z):
    """Which overlay chart a face uses: head, arm_l, arm_r, torso or dead."""
    if tile in HEAD_TILES:
        return "head"
    if tile not in ("body", "skin"):
        return "dead"
    votes = {}
    for joint in joints:
        prefix = joint.split("_")[0]
        if joint in ("head", "neck"):
            kind = "head"
        elif prefix in ARM_JOINTS:
            kind = "arm_" + joint[-1]
        elif prefix in TORSO_JOINTS and center_z >= overlay_uv.TORSO_LOW_Z - 0.02:
            kind = "torso"
        else:
            kind = "dead"
        votes[kind] = votes.get(kind, 0) + 1
    return max(sorted(votes), key=votes.get)


def _wrap(angles):
    """Keep one face on one side of a chart seam at +-pi."""
    if angles.max() - angles.min() <= np.pi:
        return angles
    side = 1.0 if (angles > 0).sum() >= (angles < 0).sum() else -1.0
    return np.where(np.sign(angles) == side, angles, side * np.pi)


def _face_tiles(mesh, atlas):
    """Per polygon atlas tile from the mean of its loop UVs."""
    return [_tile(*atlas[list(polygon.loop_indices)].mean(axis=0)) for polygon in mesh.polygons]


def _atlas(mesh):
    atlas = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers[0].data.foreach_get("uv", atlas)
    return atlas.reshape(-1, 2)


def tuck_neck(body, ground):
    """Move the body's neck top under the head patch (all shape keys alike); return the moved count."""
    mesh = body.data
    tiles = _face_tiles(mesh, _atlas(mesh))
    points = np.array([vertex.co[:] for vertex in mesh.vertices])
    head = [list(polygon.vertices) for polygon, tile in zip(mesh.polygons, tiles) if tile == "face"]
    tree = BVHTree.FromPolygons([Vector(point) for point in points], head)
    body_vertices = sorted({i for polygon, tile in zip(mesh.polygons, tiles) if tile == "body"
                            for i in polygon.vertices})
    delta = np.zeros_like(points)
    for index in body_vertices:
        z = points[index, 2] + ground
        weight = np.clip((z - TUCK_Z[0]) / (TUCK_Z[1] - TUCK_Z[0]), 0.0, 1.0)
        if weight <= 0:
            continue
        location, normal, _, _ = tree.find_nearest(Vector(points[index]))
        if location is None:
            continue
        outside = (Vector(points[index]) - location).dot(normal)
        if outside > -TUCK_DEPTH_M:
            weight = weight * weight * (3 - 2 * weight)
            delta[index] = -np.array(normal) * (outside + TUCK_DEPTH_M) * weight
    moved = np.linalg.norm(delta, axis=1) > 0
    keys = mesh.shape_keys.key_blocks if mesh.shape_keys else []
    for block in keys:
        co = np.empty(len(points) * 3, dtype=np.float32)
        block.data.foreach_get("co", co)
        block.data.foreach_set("co", (co.reshape(-1, 3) + delta).ravel())
    mesh.vertices.foreach_set("co", (points + delta).ravel())
    mesh.update()
    return int(moved.sum())


def overlay_uvs(body, ground):
    """Add the `overlay` UV map (exported as TEXCOORD_1) from the canonical positions."""
    mesh = body.data
    points = np.array([vertex.co[:] for vertex in mesh.vertices])
    points[:, 2] += ground
    dominant = _dominant_joints(body)
    atlas_name = mesh.uv_layers[0].name
    # Read the atlas UVs before adding a layer: `uv_layers.new` reallocates the loop data.
    atlas = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers[0].data.foreach_get("uv", atlas)
    atlas = atlas.reshape(-1, 2)
    overlay = np.zeros_like(atlas)
    for polygon in mesh.polygons:
        loops = list(polygon.loop_indices)
        ids = list(polygon.vertices)
        chart = _chart(_tile(*atlas[loops].mean(axis=0)), [dominant[i] for i in ids], points[ids, 2].mean())
        p = points[ids]
        if chart == "head":
            u, v = overlay_uv.head_uv(_wrap(overlay_uv.head_angle(p[:, 0], p[:, 1])), p[:, 2])
        elif chart.startswith("arm"):
            side = 1.0 if chart.endswith("l") else -1.0
            mirrored = p * np.array((side, 1.0, 1.0))
            phi, s = overlay_uv.arm_coordinates(mirrored)
            u, v = overlay_uv.arm_uv(_wrap(phi), s, side)
        else:
            u, v = overlay_uv.torso_uv(_wrap(overlay_uv.torso_angle(p[:, 0], p[:, 1])), p[:, 2]) \
                if chart == "torso" else (np.full(len(ids), overlay_uv.DEAD[0]), np.full(len(ids), overlay_uv.DEAD[1]))
        # Blender stores v upward; glTF and the layer rows grow downward.
        overlay[loops, 0], overlay[loops, 1] = u, 1.0 - np.asarray(v)
    layer = mesh.uv_layers.new(name="overlay")
    layer.data.foreach_set("uv", overlay.ravel())
    mesh.uv_layers[atlas_name].active = True
    mesh.uv_layers[atlas_name].active_render = True


def build_survivor(recipe):
    """Build the neutral survivor (scene objects `human_body` and `rig`); return the skin-weight bake."""
    survivor = survivor_recipe(recipe)
    store = {"appearance": survivor["sections"]["appearance"], "seed": recipe["seed"]}
    humanoid.build(survivor, baked=bake_skin_weight(store))
    return store["skin"]


def finish():
    """Rename the survivor mesh `body` and add the overlay UVs; return (body, armature, ground)."""
    body = bpy.data.objects["human_body"]
    armature = bpy.data.objects["rig"]
    body.name = "body"
    body.data.name = "body"
    ground = ground_offset(armature)
    tuck_neck(body, ground)
    overlay_uvs(body, ground)
    return body, armature, ground
