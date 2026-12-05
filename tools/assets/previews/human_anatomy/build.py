"""Build an editable BodyParts3D anatomy study driven by the MPFB GameEngine rig."""

import argparse
import json
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from atlas import atlas_parts, bounds, normalize_layers, read_layer
from presentation import shorts_mesh
from rig import bone_name, drive, fit_rig, transfer_weights, weight_donor
from creature_realism_studio import _aim_camera, _render, _setup_neutral_studio


def material(name, color, roughness, relief=0.0):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*color, 1.0)
    mat.use_nodes = True
    nodes = mat.node_tree.nodes
    shader = nodes.get("Principled BSDF")
    shader.inputs["Base Color"].default_value = (*color, 1.0)
    shader.inputs["Roughness"].default_value = roughness
    if relief:
        shader.inputs["Subsurface Weight"].default_value = 0.085
        shader.inputs["Subsurface Radius"].default_value = (0.011, 0.005, 0.003)
        noise = nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = 230.0
        noise.inputs["Detail"].default_value = 2.0
        tex = nodes.new("ShaderNodeTexCoord")
        mat.node_tree.links.new(tex.outputs["Object"], noise.inputs["Vector"])
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.26
        bump.inputs["Distance"].default_value = relief
        mat.node_tree.links.new(noise.outputs["Fac"], bump.inputs["Height"])
        mat.node_tree.links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    return mat


def collection(scene, name):
    layer = bpy.data.collections.new(name)
    scene.collection.children.link(layer)
    return layer


def mesh_object(layer, name, part, mat):
    vertices, faces, ids = part
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.validate()
    mesh.update()
    mesh.materials.append(mat)
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    obj = bpy.data.objects.new(name, mesh)
    if ids:
        obj["BodyParts3D OBJ element IDs"] = ", ".join(ids)
        obj["Source"] = "BodyParts3D (DBCLS), CC BY 4.0"
    layer.objects.link(obj)
    return obj


def build_layers(scene, skin, bones, muscles, eyes, human_service):
    """Register the bone and muscle layers to the same bind space as the atlas skin."""
    template = human_service.create_human()
    rig = human_service.add_builtin_rig(template, "game_engine")
    bpy.context.view_layer.update()
    transforms = fit_rig(rig, bones)
    donor = weight_donor(template, rig, transforms)
    bpy.data.objects.remove(template, do_unlink=True)
    rig.name = "MPFB GameEngine • Atlas fit"
    rig.show_in_front = True
    rig["Source"] = "MakeHuman Community MPFB 2.0.17, GameEngine rig"

    bone_layer = collection(scene, "01 • BodyParts3D skeleton")
    muscle_layer = collection(scene, "02 • BodyParts3D muscles")
    skin_layer = collection(scene, "03 • BodyParts3D skin / MPFB weights")
    ivory = material("Warm ivory bone", (0.68, 0.61, 0.48), 0.53)
    cartilage = material("Costal cartilage", (0.36, 0.44, 0.45), 0.65)
    flesh = material("Matte anatomical muscle", (0.35, 0.089, 0.075), 0.58, 0.00008)
    exterior = material("Warm neutral skin study", (0.45, 0.275, 0.186), 0.52, 0.00014)

    for name, part in bones.items():
        obj = mesh_object(bone_layer, name, part, cartilage if "cartilage" in name else ivory)
        low, high = bounds(part[0])
        joint = bone_name(name, (low + high) * 0.5, rig)
        drive(obj, rig, iter([[(joint, 1.0)]] * len(part[0])))

    for name, part in muscles.items():
        obj = mesh_object(muscle_layer, name, part, flesh)
        drive(obj, rig, transfer_weights(part[0], donor))

    obj = mesh_object(skin_layer, "Human exterior • BodyParts3D", skin["skin"], exterior)
    drive(obj, rig, transfer_weights(skin["skin"][0], donor))
    exposed = obj.vertex_groups.new(name="Exposed skin • garment preview")
    exposed.add([v.index for v in obj.data.vertices
                 if not (abs(v.co.x) < 0.185 and 0.716 < v.co.z < 0.950)], 1.0, "REPLACE")
    covering = obj.modifiers.new("Hide skin under the removable preview garment", "MASK")
    covering.vertex_group = exposed.name

    ocular = material("Sclera", (0.62, 0.58, 0.49), 0.36)
    iris = material("Muted hazel iris", (0.12, 0.078, 0.036), 0.38)
    for name, part in eyes.items():
        eye = mesh_object(skin_layer, name, part, iris if "iris" in name else ocular)
        drive(eye, rig, iter([(("head", 1.0),)] * len(part[0])))

    fabric = material("Matte charcoal presentation fabric", (0.028, 0.039, 0.046), 0.82)
    points, faces = shorts_mesh()
    shorts = mesh_object(skin_layer, "Preview garment • removable", (points, faces, []), fabric)
    drive(shorts, rig, transfer_weights([Vector(p) for p in points], donor))
    shorts.modifiers.new("Smooth fabric surface", "SUBSURF").levels = 2
    return rig, (bone_layer, muscle_layer, skin_layer)


def render_review(scene, rig, layers, out, samples):
    """Render three anatomy states from the same studio camera and save the editable study."""
    camera = _setup_neutral_studio(scene, samples=samples, res=(760, 1120))
    _aim_camera(camera, Vector((0, 0.0, 0.86)), (0.39, -1.0, 0.08), 11.0, ortho_scale=1.96)
    camera.name = "Anatomy review camera"
    scene.cycles.device = "CPU"
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 6

    for title, visible in (
        ("ossada", (True, False, False)),
        ("musculos", (True, True, False)),
        ("resultado", (False, False, True)),
    ):
        for layer, show in zip(layers, visible):
            layer.hide_render = not show
        _render(scene, out / f"{title}.png")

    for layer in layers[:-1]:
        layer.hide_viewport = True
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                area.spaces.active.region_3d.view_perspective = "CAMERA"
                area.spaces.active.overlay.show_overlays = False
                area.spaces.active.shading.color_type = "MATERIAL"
    bpy.ops.object.select_all(action="DESELECT")
    bpy.context.view_layer.objects.active = rig
    scene["Attribution"] = (
        "BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International. "
        "Selected layers were translated, scaled and bound to MPFB for this study."
    )
    bpy.ops.wm.save_as_mainfile(filepath=str(out / "humano-anatomia.blend"), compress=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--atlas", nargs=2, action="append", required=True, type=Path,
                        metavar=("ZIP", "ELEMENTS_TSV"))
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--samples", type=int, default=20)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:])
    args.out.mkdir(parents=True, exist_ok=True)

    from bl_ext.user_default.mpfb.services.humanservice import HumanService
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.object.delete()
    scene = bpy.context.scene
    scene.name = "Human anatomical layers"
    scene.unit_settings.system = "METRIC"

    data, *groups = atlas_parts(args.atlas)
    skin, bones, muscles, eyes = (read_layer(data, group) for group in groups)
    normalize_layers(skin, bones, muscles, eyes)
    rig, layers = build_layers(scene, skin, bones, muscles, eyes, HumanService)
    stats = {"bones_in_rig": len(rig.data.bones), "bone_objects": len(bones),
             "muscle_objects": len(muscles), "skin_vertices": len(skin["skin"][0])}
    (args.out / "study-summary.json").write_text(json.dumps(stats, indent=2) + "\n")
    print(stats, flush=True)
    render_review(scene, rig, layers, args.out, args.samples)


if __name__ == "__main__":
    main()
