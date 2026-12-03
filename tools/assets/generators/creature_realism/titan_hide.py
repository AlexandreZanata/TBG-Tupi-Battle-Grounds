"""Pigmentation, scale relief, joint wrinkles and direct UV bakes for the tyrannosaur."""

import bpy
import bmesh
import numpy as np
from . import common


def material(name, color, roughness):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = (*color, 1)
    bsdf.inputs["Roughness"].default_value = roughness
    return mat


def unwrap(obj, head_y):
    """Give the skull and oral tissues more texels than the long axial silhouette."""
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    for front in (False, True):
        bm = bmesh.from_edit_mesh(obj.data)
        for f in bm.faces:
            f.select_set((f.calc_center_median().y < head_y) == front)
        bmesh.update_edit_mesh(obj.data)
        bpy.ops.uv.smart_project(
            angle_limit=1.20,
            area_weight=0.45,
            island_margin=0.0005,
            scale_to_bounds=False,
        )
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.average_islands_scale()
    bm = bmesh.from_edit_mesh(obj.data)
    uv = bm.loops.layers.uv.active
    for f in bm.faces:
        if f.calc_center_median().y < head_y:
            for lp in f.loops:
                lp[uv].uv *= 3.0
    bmesh.update_edit_mesh(obj.data)
    bpy.ops.uv.pack_islands(
        margin=0.002, rotate=True, shape_method="CONCAVE", scale=True
    )
    bpy.ops.object.mode_set(mode="OBJECT")


def skin(appearance, sauropod=False, seed=0):
    mat = material("Titan hide", (0.20, 0.19, 0.10), 0.74)
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    bsdf = nodes["Principled BSDF"]

    def node(kind):
        return nodes.new(kind)

    def feed(source, target):
        if isinstance(source, bpy.types.NodeSocket):
            links.new(source, target)
        else:
            target.default_value = source

    def calc(op, a, b):
        n = node("ShaderNodeMath")
        n.operation = op
        feed(a, n.inputs[0])
        feed(b, n.inputs[1])
        return n.outputs[0]

    def mix(a, b, factor):
        n = node("ShaderNodeMixRGB")
        for value, slot in ((factor, 0), (a, 1), (b, 2)):
            feed(value, n.inputs[slot])
        return n.outputs[0]

    def palette(name):
        return tuple(appearance[f"{name}_{c}"] ** 1.65 for c in "rgb") + (1.0,)

    def noise(coord, scale, detail):
        n = node("ShaderNodeTexNoise")
        feed(coord, n.inputs["Vector"])
        n.inputs["Scale"].default_value = scale
        n.inputs["Detail"].default_value = detail
        return n.outputs["Fac"]

    def ramp(source, lo, hi):
        n = node("ShaderNodeValToRGB")
        n.color_ramp.elements[0].position = lo
        n.color_ramp.elements[1].position = hi
        links.new(source, n.inputs[0])
        return n.outputs[0]

    coord = node("ShaderNodeTexCoord").outputs["Object"]
    geom = node("ShaderNodeNewGeometry")
    normal = node("ShaderNodeSeparateXYZ")
    links.new(geom.outputs["Normal"], normal.inputs[0])
    pos = node("ShaderNodeSeparateXYZ")
    links.new(coord, pos.inputs[0])
    seedmap = node("ShaderNodeVectorMath")
    seedmap.operation = "ADD"
    links.new(coord, seedmap.inputs[0])
    seedmap.inputs[1].default_value = (
        seed % 19 * 0.307,
        seed % 17 * 0.213,
        seed % 13 * 0.271,
    )
    texcoord = seedmap.outputs[0]
    m = noise(texcoord, 0.48 if sauropod else 0.82, 4.2)
    belly = calc("MULTIPLY", calc("SUBTRACT", 0.07, normal.outputs["Z"]), 1.25)
    hide = mix(palette("flank"), palette("belly"), belly)
    pattern = calc(
        "ADD",
        calc("MULTIPLY", pos.outputs["Y"], 1.03 if sauropod else 3.35),
        calc("MULTIPLY", noise(coord, 0.68, 3), 8.8),
    )
    band = calc("MULTIPLY", calc("ADD", calc("SINE", pattern, 0), 1.0), 0.5)
    # Broken dorsal bars feather into a warmer lower flank and stop before the belly.
    intensity = calc(
        "MULTIPLY",
        ramp(band, 0.26, 0.91),
        calc("ADD", calc("MULTIPLY", normal.outputs["Z"], 0.79), 0.44),
    )
    hide = mix(hide, palette("dorsal"), ramp(m, 0.32, 0.66))
    hide = mix(hide, palette("pattern"), calc("MULTIPLY", intensity, 0.75))
    speckle = noise(coord, 11.0, 2.5)
    hide = mix(
        hide, palette("accent"), calc("MULTIPLY", ramp(speckle, 0.51, 0.8), 0.27)
    )
    cells = node("ShaderNodeTexVoronoi")
    cells.feature = "DISTANCE_TO_EDGE"
    links.new(coord, cells.inputs["Vector"])
    cells.inputs["Scale"].default_value = 16 if sauropod else 29
    grain = ramp(cells.outputs["Distance"], 0.015, 0.15)
    mapping = node("ShaderNodeVectorMath")
    mapping.operation = "MULTIPLY"
    links.new(coord, mapping.inputs[0])
    mapping.inputs[1].default_value = (2.5, 2.3, 18)
    folds = noise(mapping.outputs[0], 1.0, 2)
    height = calc("ADD", calc("MULTIPLY", grain, 0.32), calc("MULTIPLY", folds, 0.61))
    height.node.label = "Production height"
    bump = node("ShaderNodeBump")
    bump.inputs["Strength"].default_value = 0.34
    bump.inputs["Distance"].default_value = 0.016
    links.new(height, bump.inputs["Height"])
    links.new(bump.outputs[0], bsdf.inputs["Normal"])
    rough = calc("ADD", calc("MULTIPLY", m, 0.22), 0.63)
    links.new(rough, bsdf.inputs["Roughness"])
    hide = mix(
        hide, palette("pattern"), calc("MULTIPLY", calc("SUBTRACT", 1, grain), 0.16)
    )
    if not sauropod:
        # A warmer temporal/cheek field breaks up the dark eyebrow and skull crest.
        point = node("ShaderNodeVectorMath")
        point.operation = "MULTIPLY"
        links.new(coord, point.inputs[0])
        point.inputs[1].default_value = (0, 1, 1.5)
        dist = node("ShaderNodeVectorMath")
        dist.operation = "DISTANCE"
        links.new(point.outputs[0], dist.inputs[0])
        dist.inputs[1].default_value = (0, -3.82, 5.96)
        mask = calc(
            "MULTIPLY",
            calc("SUBTRACT", 1, calc("MULTIPLY", dist.outputs["Value"], 1.65)),
            calc("ADD", 0.18, calc("MULTIPLY", speckle, 0.39)),
        )
        hide = mix(hide, palette("accent"), mask)

    def face_field(y, z, sy, sz):
        metric = node("ShaderNodeVectorMath")
        metric.operation = "MULTIPLY"
        links.new(coord, metric.inputs[0])
        metric.inputs[1].default_value = (0, 1 / sy, 1 / sz)
        delta = node("ShaderNodeVectorMath")
        delta.operation = "DISTANCE"
        links.new(metric.outputs[0], delta.inputs[0])
        delta.inputs[1].default_value = (0, y / sy, z / sz)
        return calc("MAXIMUM", 0, calc("SUBTRACT", 1, delta.outputs["Value"]))

    if sauropod:
        eye = face_field(-11.22, 8.39, 0.27, 0.15)
        hide = mix(hide, palette("pattern"), calc("MULTIPLY", eye, 0.83))
        naris = face_field(-11.66, 8.19, 0.078, 0.035)
        hide = mix(hide, (0.016, 0.013, 0.008, 1), calc("MULTIPLY", naris, 1.75))
    else:
        eye = face_field(-3.92, 4.025, 0.28, 0.13)
        hide = mix(hide, palette("pattern"), calc("MULTIPLY", eye, 0.77))
    # Dampened transverse flexion folds transition into pebble scales above the limbs.
    flex = calc(
        "MAXIMUM", 0, calc("SUBTRACT", 1, calc("MULTIPLY", pos.outputs["Z"], 0.45))
    )
    fold = calc(
        "ADD",
        calc("MULTIPLY", pos.outputs["Z"], 32.0),
        calc("MULTIPLY", noise(coord, 3.0, 2), 7.0),
    )
    line = calc(
        "MULTIPLY",
        ramp(
            calc("ADD", calc("MULTIPLY", calc("SINE", fold, 0), 0.5), 0.5), 0.60, 0.94
        ),
        flex,
    )
    hide = mix(hide, palette("pattern"), calc("MULTIPLY", line, 0.35))
    links.new(hide, bsdf.inputs["Base Color"])
    return mat


def bake(obj, res, height_file=None, label="Tyrannosaurus"):
    """Bake directly on the unwrapped mesh to preserve lip/teeth/eyelid boundaries."""
    scene = bpy.context.scene
    common.configure_cycles(scene, 4)
    scene.render.bake.use_selected_to_active = False
    scene.render.bake.use_cage = False
    scene.render.bake.margin = max(2, res // 128)
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    mats = list(obj.data.materials)
    texnodes = [mat.node_tree.nodes.new("ShaderNodeTexImage") for mat in mats]

    def run(name, space, kind, px, color=False):
        image = common._create_bake_image(name, px, space)
        for mat, tex in zip(mats, texnodes):
            tex.image = image
            mat.node_tree.nodes.active = tex
        if color:
            bpy.ops.object.bake(type=kind, pass_filter={"COLOR"})
        else:
            bpy.ops.object.bake(type=kind)
        return image

    albedo = run("color", "sRGB", "DIFFUSE", res, True)
    normal = run("normal", "Non-Color", "NORMAL", res)
    rough = run("roughness", "Non-Color", "ROUGHNESS", res // 2)
    ao = run("occlusion", "Non-Color", "AO", res // 2)
    if height_file:
        restore = []
        for mat in mats:
            tree = mat.node_tree
            output = next(n for n in tree.nodes if n.type == "OUTPUT_MATERIAL")
            original = output.inputs[0].links[0].from_socket
            emission = tree.nodes.new("ShaderNodeEmission")
            height = next(
                (n for n in tree.nodes if n.label == "Production height"), None
            )
            emission.inputs[0].default_value = (0.5, 0.5, 0.5, 1)
            if height:
                tree.links.new(height.outputs[0], emission.inputs[0])
            tree.links.new(emission.outputs[0], output.inputs[0])
            restore.append((tree, original, output, emission))
        h = run("height", "Non-Color", "EMIT", res)
        h.filepath_raw = str(height_file)
        h.file_format = "PNG"
        h.save()
        for tree, original, output, emission in restore:
            tree.links.new(original, output.inputs[0])
            tree.nodes.remove(emission)
        bpy.data.images.remove(h)

    def pixels(img):
        data = np.empty(len(img.pixels), np.float32)
        img.pixels.foreach_get(data)
        return data.reshape(-1, 4)

    packed = pixels(ao)
    packed[:, 0] = np.clip(packed[:, 0], 0.37, 1)
    packed[:, 1] = np.clip(pixels(rough)[:, 0], 0.085, 0.95)
    packed[:, 2] = 0
    packed[:, 3] = 1
    orm = common._create_bake_image("orm", res // 2, "Non-Color")
    orm.pixels.foreach_set(packed.ravel())
    for image in (albedo, normal, orm):
        image.pack()
    for mat, tex in zip(mats, texnodes):
        mat.node_tree.nodes.remove(tex)
    for image in (ao, rough):
        bpy.data.images.remove(image)
    return common.create_gltf_body_material(f"{label}_LOD_{res}", albedo, normal, orm)
