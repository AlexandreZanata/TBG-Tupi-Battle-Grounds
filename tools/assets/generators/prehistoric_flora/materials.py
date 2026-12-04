"""Single-sided glTF materials for plants: OPAQUE wood and MASK canopy, with ENV03 extras.

Custom properties on the material become glTF material extras (`export_extras`):
`tbg_parts`, `tbg_wind` and, on the woody material of plants taller than 2 m,
`tbg_trunk_radius_m` / `tbg_trunk_height_m` for the client's camera capsule.
"""

import bpy

from generators.sculpt.bake import Nodes, _gltf_output_group

from .textures import CUTOFF


def _textured(material, images, cutout):
    material.use_nodes = True
    material.use_backface_culling = True
    n = Nodes(material)
    shader = n.nodes["Principled BSDF"]
    color = n.new("ShaderNodeTexImage")
    color.image = images["color"]
    n.link(color.outputs["Color"], shader.inputs["Base Color"])
    if cutout:
        if hasattr(material, "blend_method"):
            material.blend_method = "CLIP"
        clip = n.new("ShaderNodeMath")
        clip.operation = "GREATER_THAN"
        clip.inputs[1].default_value = CUTOFF
        n.link(color.outputs["Alpha"], clip.inputs[0])
        n.link(clip.outputs["Value"], shader.inputs["Alpha"])
    normal_image = n.new("ShaderNodeTexImage")
    normal_image.image = images["normal"]
    normal_map = n.new("ShaderNodeNormalMap")
    n.link(normal_image.outputs["Color"], normal_map.inputs["Color"])
    n.link(normal_map.outputs["Normal"], shader.inputs["Normal"])
    orm = n.new("ShaderNodeTexImage")
    orm.image = images["orm"]
    channels = n.new("ShaderNodeSeparateColor")
    n.link(orm.outputs["Color"], channels.inputs["Color"])
    n.link(channels.outputs["Green"], shader.inputs["Roughness"])
    # The ORM blue channel is painted 0 everywhere: plants stay dielectric.
    n.link(channels.outputs["Blue"], shader.inputs["Metallic"])
    output = n.nodes.new("ShaderNodeGroup")
    output.node_tree = _gltf_output_group()
    n.link(channels.outputs["Red"], output.inputs["Occlusion"])


def plant_material(name, images, parts, wind, cutout, trunk=None):
    """Create the material and stamp the vegetation metadata as custom properties."""
    material = bpy.data.materials.new(name)
    _textured(material, images, cutout)
    material["tbg_parts"] = ",".join(parts)
    material["tbg_wind"] = wind
    if trunk is not None:
        material["tbg_trunk_radius_m"] = round(float(trunk[0]), 3)
        material["tbg_trunk_height_m"] = round(float(trunk[1]), 3)
    return material
