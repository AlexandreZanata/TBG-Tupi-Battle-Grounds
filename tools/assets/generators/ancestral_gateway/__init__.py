"""Build the reusable ancestral transit gate, with editable workshops and a single runtime draw."""

import bpy

from . import architecture, overgrowth, ruin
from .mesh import Model, material
from .surfaces import SOURCE

SOCKETS = {
    "socket_energy": (0, 0, 0.11),
    "socket_core_l": (-3.17, -0.50, 2.16),
    "socket_core_r": (3.17, -0.50, 2.16),
    "socket_destination": (0, -0.51, 4.2),
}


def assemble(recipe, distant=False, with_sockets=True):
    m = Model(material(distant), recipe["seed"], distant)
    if recipe["id"] == "ancestral_gateway_ruin":
        ruin.assemble(m)
        markers = ruin.SOCKETS
    else:
        architecture.foundation(m)
        for side in (-1, 1):
            architecture.jamb(m, side)
        architecture.arch(m)
        architecture.crown(m)
        overgrowth.dress(m)
        markers = SOCKETS
    for label, pos in markers.items() if with_sockets else ():
        ob = bpy.data.objects.new(label, None)
        bpy.context.collection.objects.link(ob)
        ob.location = pos
        ob.empty_display_size = 0.10
    return m


def build(recipe, distant=False):
    with bpy.data.libraries.load(
        str(SOURCE / (recipe["id"] + ".blend")), link=False
    ) as (_available, imported):
        imported.collections = [
            "Gateway distant" if distant else "Gateway near",
            "Gateway sockets",
        ]
    layer, sockets = imported.collections
    layer.hide_viewport = False
    layer.hide_render = False
    for coll in (layer, sockets):
        bpy.context.scene.collection.children.link(coll)
    for im in bpy.data.images:
        if im.filepath:
            im.filepath = str(SOURCE / bpy.path.basename(im.filepath))
            im.pack()
    bpy.ops.object.select_all(action="DESELECT")
    pieces = list(layer.all_objects)
    for ob in pieces:
        ob.select_set(True)
    bpy.context.view_layer.objects.active = pieces[0]
    bpy.ops.object.join()
    mesh = bpy.context.object
    mesh.name = "ancestral_portal_architecture"
    root = bpy.data.objects.new("asset_root", None)
    bpy.context.collection.objects.link(root)
    for ob in [bpy.context.object, *(bpy.data.objects[n] for n in SOCKETS)]:
        ob.parent = root
