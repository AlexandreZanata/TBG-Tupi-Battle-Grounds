"""Bake a padded, deterministic base-color atlas for the organic mesh (ART-009)."""

from array import array
from math import cos, isqrt
from tempfile import TemporaryDirectory
from pathlib import Path

import bpy

SIZE = 512
# Eight pixels between UV islands gives four pixels at a 2x downsample.
PADDING = 4


def _tile_count(face_count):
    root = isqrt(face_count)
    return root if root * root == face_count else root + 1


def atlas(mesh, color_at_vertex):
    """Assign one padded UV island per polygon and bake interpolated corners.

    Fixed tiles are geometry independent, so all proportion presets share UVs.
    Edge pixels extend the surface color into the gutter for bilinear sampling.
    """
    uv = mesh.loops.layers.uv.verify()
    span = SIZE // _tile_count(len(mesh.faces))
    if span <= 2 * PADDING + 1:
        raise ValueError("the declared atlas cannot provide the required UV padding")
    pixels = array("f", [0, 0, 0, 1]) * (SIZE * SIZE)
    columns = SIZE // span
    interior = span - 2 * PADDING
    factors = [min(1.0, max(0.0, (step - PADDING) / (interior - 1)))
               for step in range(span)]
    corners = [(0, 0), (1, 0), (1, 1), (0, 1)]

    for index, face in enumerate(mesh.faces):
        x, y = (index % columns) * span, (index // columns) * span
        colors = []
        for loop, (u, v) in zip(face.loops, corners):
            loop[uv].uv = ((x + PADDING + u * (interior - 1) + .5) / SIZE,
                           (y + PADDING + v * (interior - 1) + .5) / SIZE)
            colors.append(color_at_vertex(face, loop.vert))
        if len(colors) == 3:
            colors.append(colors[0])
        _paint_tile(pixels, x, y, span, factors, colors)

    image = bpy.data.images.new("Theropod base color", width=SIZE, height=SIZE, alpha=False)
    image.pixels.foreach_set(pixels)
    image.file_format = "PNG"
    with TemporaryDirectory() as temporary:
        image.filepath_raw = str(Path(temporary) / "theropod-base-color.png")
        image.save()
        image.pack()
    return image


def _paint_tile(pixels, x, y, span, factors, colors):
    for row, v in enumerate(factors):
        offset = 4 * ((y + row) * SIZE + x)
        for col, u in enumerate(factors):
            weights = ((1 - u) * (1 - v), u * (1 - v), u * v, (1 - u) * v)
            for channel in range(3):
                pixels[offset + col * 4 + channel] = sum(
                    weight * color[channel] for weight, color in zip(weights, colors)
                )


def color_sampler(appearance, height, seed):
    """Use a broad ventral fade and repeated dorsal markings, with rigid accents."""
    skin = tuple(appearance[channel] for channel in ("red", "green", "blue"))
    accents = {1: (.70, .70, .36), 2: (.018, .014, .012), 3: (.56, .46, .31)}

    def shade(face, vertex):
        if face.material_index:
            return accents[face.material_index]
        _, y, z = vertex.co
        stripe = max(0, cos((y / height + seed % 29 * .012) * 20))
        back = max(0.0, face.normal.z)
        throat = max(0.0, -face.normal.z)
        return tuple(
            min(.95, c * (.87 - .50 * stripe * back) + component * throat * .24)
            for c, component in zip(skin, (.63, .52, .33))
        )

    return shade


def material(image):
    material = bpy.data.materials.new("Theropod skin, baked")
    material.use_nodes = True
    material.use_backface_culling = True
    nodes = material.node_tree.nodes
    shader = nodes.get("Principled BSDF")
    shader.inputs["Roughness"].default_value = .86
    shader.inputs["Metallic"].default_value = 0.0
    texture = nodes.new("ShaderNodeTexImage")
    texture.image = image
    material.node_tree.links.new(texture.outputs["Color"], shader.inputs["Base Color"])
    return material
