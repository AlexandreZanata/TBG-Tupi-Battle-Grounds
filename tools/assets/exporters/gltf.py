"""The single GLB export profile used by every template (ART-011)."""

import bpy

# Requested settings; keys unknown to the running exporter are dropped and the
# applied set is recorded in provenance so a version change stays visible.
PROFILE = {
    "export_format": "GLB",
    "export_yup": True,
    "export_apply": True,
    "use_selection": False,
    "export_cameras": False,
    "export_lights": False,
    "export_extras": False,
    "export_normals": True,
    "export_texcoords": True,
    "export_tangents": False,
    "export_materials": "EXPORT",
    "export_image_format": "AUTO",
    "export_skins": True,
    "export_def_bones": True,
    "export_all_influences": False,
    "export_morph": False,
    "export_animations": True,
    "export_animation_mode": "ACTIONS",
    "export_force_sampling": True,
    "export_frame_step": 1,
    "export_frame_range": False,
    "export_anim_single_armature": True,
    "export_optimize_animation_size": True,
    "export_optimize_animation_keep_anim_armature": False,
    "export_draco_mesh_compression_enable": False,
}


def export_glb(path, overrides=None):
    """Export the whole scene and return the settings actually applied.

    A template may override profile keys (for example tangents for normal maps).
    """
    known = {prop.identifier for prop in bpy.ops.export_scene.gltf.get_rna_type().properties}
    requested = {**PROFILE, **(overrides or {})}
    applied = {key: value for key, value in requested.items() if key in known}
    bpy.ops.export_scene.gltf(filepath=str(path), **applied)
    return applied
