"""Build one wear module (ADR-0048, ART-017): the item's design at both LODs, its atlas and its fit record.

A recipe names the item by its visual ordinal; the item's design (`sets.DESIGNS`) builds each LOD on the
published canonical, the atlas is packed and painted once at LOD 0 (LOD 1 samples it at a quarter of the
size), and the module is exported with the wear rig. Anchors and rigid islands go to `fit.bin`, which the
canonical's next build copies into `identity.bin`.
"""

from pathlib import Path

import numpy as np

from .. import glb_arrays
from ..modules import context
from . import atlas, catalog, fit, fitfile, paint, sets, stage
from .body import Body
from .mesh import WearMesh, check_closed

# Atlas edge (texels) at LOD 0 by slot; LOD 1 samples the same atlas at a quarter of the size.
ATLAS = {"chest": 1024, "legs": 1024, "back": 1024, "backpack": 1024}
DEFAULT_ATLAS = 512
LOD1_FACTOR = 4
NORMAL_FACTOR = 2   # LOD 0 normal maps at half the atlas edge: relief survives, the file halves
PADDING = 4


def item_of(recipe):
    item = catalog.item_for_visual(recipe["sections"]["piece"]["visual"])
    if item["wear"]["asset"] != recipe["id"] or catalog.asset_id(item["id"]) != recipe["id"]:
        raise ValueError(f"{recipe['id']} names visual {item['wear']['visual']}, whose module is {item['wear']['asset']}")
    return item


def model(item, level):
    """The finished module mesh of one LOD, checked against its budget and ART-003-I01."""
    body = Body(level)
    m = WearMesh(level)
    sets.DESIGNS[item["id"]](m, body, item)
    budget = catalog.budget(item)[level]
    if m.triangles() > budget:
        raise ValueError(f"{item['id']} LOD {level} has {m.triangles()} triangles (ART-017 budget {budget})")
    problem = check_closed(m.points, m.faces)
    if problem:
        raise ValueError(f"{item['id']} LOD {level} is not closed: {problem}")
    return m, body


def build(recipe, out_dir):
    out_dir = Path(out_dir)
    item = item_of(recipe)
    wear = item["wear"]
    edge = ATLAS.get(wear["slot"], DEFAULT_ATLAS)
    lods, report, rects, canvas, applied = {}, {}, {}, None, None
    for level in (0, 1):
        m, body = model(item, level)
        if level == 0:
            atlas.pack(m.parts, edge, PADDING)
            canvas = paint.paint(m, edge, recipe["seed"], wear["dyeable"])
            rects = {part.name: part.rect for part in m.parts}
        else:
            for part in m.parts:
                part.rect = rects[part.name]
        maps = paint.maps(canvas, 1, NORMAL_FACTOR) if level == 0 else paint.maps(canvas, LOD1_FACTOR)
        anchors, weights = fit.skin(m, body, wear["slot"] == "head")
        alpha = any(part.alpha for part in m.parts)
        stage.stage(m, body, weights, atlas.face_uvs(m, edge), recipe["id"], maps, alpha, level == 0)
        path = out_dir / f"lod{level}.glb"
        applied = stage.export(path)
        lods[level] = stage.exported_order(path, m, body.ground, [anchors, np.array(m.vertex_island)])
        report[f"lod{level}"] = {"triangles": m.triangles(), "rigid_islands": len(m.islands)}
    layout = glb_arrays.body(context.CANONICAL / "lod0.glb")["layout"]
    data = fitfile.compose(f"{catalog.MODULE_PREFIX}{item['id']}", layout, lods, report)
    (out_dir / fitfile.NAME).write_bytes(data)
    return applied
