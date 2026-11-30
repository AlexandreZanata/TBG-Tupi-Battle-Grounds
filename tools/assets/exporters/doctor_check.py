"""Blender-side doctor probe: the bundled glTF exporter must be callable."""

import sys

import bpy

sys.exit(0 if "export_format" in {p.identifier for p in bpy.ops.export_scene.gltf.get_rna_type().properties} else 1)
