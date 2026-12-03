"""Packed iris and wet corneal material for the diplodocid eyes."""

import bpy
import numpy as np


def build_eye_runtime_material(appearance, px=512):
    """Build procedural 512px wet eye material (`Brontosaurus_Eye`, packed ORM + Color)."""
    img_col = bpy.data.images.new("eye_color", width=px, height=px, alpha=False)
    img_col.colorspace_settings.name = "sRGB"
    img_orm = bpy.data.images.new("eye_orm", width=px, height=px, alpha=False)
    img_orm.colorspace_settings.name = "Non-Color"

    yy, xx = np.mgrid[0:px, 0:px]
    u = (xx + 0.5) / px * 2.0 - 1.0
    v = (yy + 0.5) / px * 2.0 - 1.0
    r = np.sqrt(u * u + v * v)
    ang = np.arctan2(v, u)

    iris_rgb = np.array(
        [appearance["eye_r"], appearance["eye_g"], appearance["eye_b"]],
        dtype=np.float32,
    )
    sclera = np.array([0.18, 0.12, 0.065], dtype=np.float32)
    pupil = np.array([0.025, 0.025, 0.030], dtype=np.float32)

    fibers = 0.85 + 0.15 * np.sin(ang * 38.0 + r * 14.0) * np.cos(ang * 19.0)
    col = np.empty((px, px, 4), dtype=np.float32)
    iris_mask = r < 0.76
    # Calm sauropod broad-oval pupil
    r_pup = np.sqrt((u / 0.31) ** 2 + (v / 0.26) ** 2)
    pup_mask = r_pup < 1.0
    limbus = np.exp(-((r - 0.74) ** 2) / (2.0 * 0.055**2))

    for c in range(3):
        base = sclera[c] * (1.0 - 0.15 * np.clip(r - 0.72, 0.0, 1.0))
        iris_shaded = np.clip(
            iris_rgb[c] * 0.42 * fibers * (1.0 - 0.45 * limbus), 0.0, 1.0
        )
        ch = np.where(iris_mask, iris_shaded, base)
        ch = np.where(pup_mask, pupil[c], ch)
        col[:, :, c] = np.clip(ch, 0.0, 1.0)
    col[:, :, 3] = 1.0

    orm = np.empty((px, px, 4), dtype=np.float32)
    orm[:, :, 0] = 1.0  # AO
    orm[:, :, 1] = 0.075  # Wet cornea glossiness (`0.06-0.10`)
    orm[:, :, 2] = 0.0
    orm[:, :, 3] = 1.0

    img_col.pixels[:] = col.ravel()
    img_orm.pixels[:] = orm.ravel()
    img_col.pack()
    img_orm.pack()

    mat = bpy.data.materials.new("Brontosaurus_Eye")
    mat.use_backface_culling = True
    mat.use_nodes = True
    tree = mat.node_tree
    nodes = tree.nodes
    links = tree.links
    nodes.clear()

    out = nodes.new("ShaderNodeOutputMaterial")
    bsdf = nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["IOR"].default_value = 1.48

    n_c = nodes.new("ShaderNodeTexImage")
    n_c.image = img_col
    n_o = nodes.new("ShaderNodeTexImage")
    n_o.image = img_orm
    sep = nodes.new("ShaderNodeSeparateColor")

    gltf_out = nodes.new("ShaderNodeGroup")
    group_name = "glTF Material Output"
    if group_name not in bpy.data.node_groups:
        ng = bpy.data.node_groups.new(group_name, "ShaderNodeTree")
        ng.interface.new_socket(
            name="Occlusion", in_out="INPUT", socket_type="NodeSocketFloat"
        )
    gltf_out.node_tree = bpy.data.node_groups[group_name]

    links.new(n_c.outputs["Color"], bsdf.inputs["Base Color"])
    links.new(n_o.outputs["Color"], sep.inputs["Color"])
    links.new(sep.outputs["Red"], gltf_out.inputs["Occlusion"])
    links.new(sep.outputs["Green"], bsdf.inputs["Roughness"])
    links.new(sep.outputs["Blue"], bsdf.inputs["Metallic"])
    links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])
    return mat
