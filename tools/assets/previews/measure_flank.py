"""Print a mount's flank half-width by depth in its `socket_saddle` frame (ECO05 barding fit).

Fitted body armor follows the published body, not an assumed ellipse: this prints the
widest |x| of the mesh in slices along the body (y) and depth (z), both in metres in the
socket's own frame, which is the frame rigid equipment is authored in. Run:

blender --background --factory-startup --python tools/assets/previews/measure_flank.py -- \
    assets/creatures/raptor_forest/lod0.glb
"""

import sys

import bpy

STATIONS = (-0.6, -0.5, -0.4, -0.3, -0.2, -0.1, 0.0, 0.1, 0.2, 0.3)
DEPTHS = (-0.02, -0.06, -0.10, -0.14, -0.18, -0.22, -0.26, -0.30, -0.34, -0.38, -0.42, -0.46, -0.50)


def main():
    path = sys.argv[sys.argv.index("--") + 1]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    socket = next(o for o in bpy.data.objects if o.name.startswith("socket_saddle"))
    to_socket = socket.matrix_world.inverted()
    graph = bpy.context.evaluated_depsgraph_get()
    points = []
    for obj in bpy.data.objects:
        if obj.type != "MESH":
            continue
        evaluated = obj.evaluated_get(graph)
        mesh = evaluated.to_mesh()
        points.extend(to_socket @ (evaluated.matrix_world @ v.co) for v in mesh.vertices)
        evaluated.to_mesh_clear()
    print("depth " + " ".join(f"{y:+.1f}".rjust(6) for y in STATIONS))
    for z in DEPTHS:
        cells = []
        for y in STATIONS:
            near = [abs(p.x) for p in points if abs(p.y - y) < 0.05 and abs(p.z - z) < 0.02]
            cells.append(f"{max(near):.3f}" if near else "-")
        print(f"{z:+.2f} " + " ".join(c.rjust(6) for c in cells))


main()
