"""Independent GLB reader and structural checks (ART-003, ART-006, ART-007, ART-011, ART-012).

This module never imports Blender: it judges the exported bytes the client
will load, so a generator cannot vouch for its own output.
"""

import json
import math
import struct

from . import topology

_COMPONENTS = {5120: "b", 5121: "B", 5122: "h", 5123: "H", 5125: "I", 5126: "f"}
_WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
_NORMALIZERS = {5120: 127.0, 5121: 255.0, 5122: 32767.0, 5123: 65535.0}
_IDENTITY = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
ROOT_NODE = "asset_root"
CATEGORIES = ("glb", "mesh", "materials", "rig", "animations", "sockets", "orientation", "budget")


class GlbError(Exception):
    """The container itself is unreadable; no further check can run."""


def _finding(code, message, hint=""):
    return {"code": code, "severity": "error", "message": message, "hint": hint}


class Glb:
    """A parsed GLB: the JSON document plus its single embedded binary chunk."""

    def __init__(self, data):
        if len(data) < 20 or data[:4] != b"glTF":
            raise GlbError("not a GLB container")
        version, length = struct.unpack_from("<II", data, 4)
        if version != 2 or length != len(data):
            raise GlbError("unsupported GLB version or truncated file")
        self.doc, self.bin, offset = None, b"", 12
        while offset + 8 <= length:
            size, kind = struct.unpack_from("<I4s", data, offset)
            chunk = data[offset + 8 : offset + 8 + size]
            if len(chunk) != size:
                raise GlbError("chunk extends past the end of the file")
            if kind == b"JSON" and self.doc is None:
                self.doc = json.loads(chunk.decode("utf-8"))
            elif kind == b"BIN\x00":
                self.bin = chunk
            offset += 8 + size + (-size % 4)
        if not isinstance(self.doc, dict):
            raise GlbError("missing JSON chunk")
        self.nodes = self.doc.get("nodes", [])
        self._world = None

    def accessor(self, index):
        """Decode an accessor into a list of tuples (scalars for SCALAR)."""
        accessor = self.doc["accessors"][index]
        if "sparse" in accessor or "bufferView" not in accessor:
            raise GlbError("sparse or viewless accessors are outside the v1 profile")
        view = self.doc["bufferViews"][accessor["bufferView"]]
        code = _COMPONENTS[accessor["componentType"]]
        width = _WIDTHS[accessor["type"]]
        item = struct.Struct("<" + code * width)
        stride = view.get("byteStride") or item.size
        start = view.get("byteOffset", 0) + accessor.get("byteOffset", 0)
        scale = _NORMALIZERS.get(accessor["componentType"]) if accessor.get("normalized") else None
        values = []
        for row in range(accessor["count"]):
            raw = item.unpack_from(self.bin, start + row * stride)
            if scale:
                raw = tuple(max(component / scale, -1.0) for component in raw)
            values.append(raw[0] if width == 1 else raw)
        return values

    def world_matrices(self):
        """Column-major world matrix per node index, from the default scene."""
        if self._world is None:
            self._world, self.parent = {}, {}
            scene = self.doc["scenes"][self.doc.get("scene", 0)]
            stack = [(index, _IDENTITY) for index in scene.get("nodes", [])]
            while stack:
                index, parent_matrix = stack.pop()
                matrix = _multiply(parent_matrix, _local_matrix(self.nodes[index]))
                self._world[index] = matrix
                for child in self.nodes[index].get("children", []):
                    self.parent[child] = index
                    stack.append((child, matrix))
        return self._world


def _local_matrix(node):
    if "matrix" in node:
        return list(node["matrix"])
    tx, ty, tz = node.get("translation", (0.0, 0.0, 0.0))
    x, y, z, w = node.get("rotation", (0.0, 0.0, 0.0, 1.0))
    sx, sy, sz = node.get("scale", (1.0, 1.0, 1.0))
    return [
        (1 - 2 * (y * y + z * z)) * sx, (2 * (x * y + z * w)) * sx, (2 * (x * z - y * w)) * sx, 0.0,
        (2 * (x * y - z * w)) * sy, (1 - 2 * (x * x + z * z)) * sy, (2 * (y * z + x * w)) * sy, 0.0,
        (2 * (x * z + y * w)) * sz, (2 * (y * z - x * w)) * sz, (1 - 2 * (x * x + y * y)) * sz, 0.0,
        tx, ty, tz, 1.0,
    ]


def _multiply(a, b):
    return [sum(a[k * 4 + row] * b[column * 4 + k] for k in range(4)) for column in range(4) for row in range(4)]


def _apply(matrix, point):
    x, y, z = point
    return (
        matrix[0] * x + matrix[4] * y + matrix[8] * z + matrix[12],
        matrix[1] * x + matrix[5] * y + matrix[9] * z + matrix[13],
        matrix[2] * x + matrix[6] * y + matrix[10] * z + matrix[14],
    )


def _close(a, b, tolerance):
    return all(abs(x - y) <= tolerance for x, y in zip(a, b))


def _png_size(glb, image):
    view = glb.doc["bufferViews"][image["bufferView"]]
    start = view.get("byteOffset", 0)
    header = glb.bin[start : start + 24]
    if header[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", header[16:24])


def _check_container(glb, limits, out):
    doc = glb.doc
    if doc.get("asset", {}).get("version") != "2.0":
        out.append(_finding("glb.version", "asset.version must be 2.0"))
    extensions = sorted(set(doc.get("extensionsUsed", [])) | set(doc.get("extensionsRequired", [])))
    if extensions:
        out.append(_finding("glb.extension", f"extensions are outside the v1 profile: {extensions}",
                            "use only core metallic-roughness materials (ART-009)"))
    if len(doc.get("buffers", [])) > 1 or any("uri" in item for item in doc.get("buffers", []) + doc.get("images", [])):
        out.append(_finding("glb.external_uri", "buffers and images must be embedded in the single BIN chunk"))
    if doc.get("cameras") or "KHR_lights_punctual" in extensions:
        out.append(_finding("glb.camera_or_light", "cameras and lights are not exported with assets"))
    for image in doc.get("images", []):
        size = _png_size(glb, image) if "bufferView" in image else None
        edge = limits["texture_edge_px"]
        if size is None or image.get("mimeType") != "image/png":
            out.append(_finding("materials.texture_format", "textures must be embedded PNG images"))
        elif any(side > edge or side & (side - 1) for side in size):
            out.append(_finding("materials.texture_size", f"texture {size[0]}x{size[1]} must be a power of two up to {edge}"))
    names = [node.get("name") for node in glb.nodes]
    if None in names or len(set(names)) != len(names):
        out.append(_finding("glb.node_names", "every node needs a unique name"))
    scenes = doc.get("scenes", [])
    roots = scenes[0].get("nodes", []) if len(scenes) == 1 else []
    if len(roots) != 1 or glb.nodes[roots[0]].get("name") != ROOT_NODE:
        out.append(_finding("glb.root", f"the file needs one scene with the single root node {ROOT_NODE!r}"))
        return False
    if not _close(_local_matrix(glb.nodes[roots[0]]), _IDENTITY, 1e-6):
        out.append(_finding("orientation.root_transform", f"{ROOT_NODE} must keep an identity transform",
                            "apply object transforms before export (ART-011-I02)"))
    return True


def _check_shell(positions, triangles, name, out):
    """Welded positions must form closed, outward-facing shells (ART-003-I01)."""
    weld, edges, volume = {}, {}, 0.0
    ids = [weld.setdefault(tuple(round(c, 5) for c in p), len(weld)) for p in positions]
    for a, b, c in triangles:
        pa, pb, pc = positions[a], positions[b], positions[c]
        volume += (
            pa[0] * (pb[1] * pc[2] - pb[2] * pc[1])
            - pa[1] * (pb[0] * pc[2] - pb[2] * pc[0])
            + pa[2] * (pb[0] * pc[1] - pb[1] * pc[0])
        ) / 6.0
        corners = (ids[a], ids[b], ids[c])
        if len(set(corners)) < 3:
            out.append(_finding("mesh.degenerate", f"{name} has a zero-area triangle"))
            return
        for start, end in ((corners[0], corners[1]), (corners[1], corners[2]), (corners[2], corners[0])):
            edges[(start, end)] = edges.get((start, end), 0) + 1
    if any(count != 1 or edges.get((end, start)) != 1 for (start, end), count in edges.items()):
        out.append(_finding("mesh.non_manifold", f"{name} is not a closed two-manifold with consistent winding",
                            "close open borders and recalculate outward normals"))
    elif volume <= 0.0:
        out.append(_finding("mesh.inverted", f"{name} has inward-facing winding (signed volume {volume:.6f})"))


def _check_weights(glb, primitive, joint_count, limits, name, out):
    attributes = primitive["attributes"]
    if "JOINTS_1" in attributes or "WEIGHTS_1" in attributes:
        out.append(_finding("rig.influences", f"{name} exceeds {limits['influences_per_vertex']} influences per vertex"))
    if "JOINTS_0" not in attributes or "WEIGHTS_0" not in attributes:
        out.append(_finding("rig.unweighted", f"{name} is skinned but has no JOINTS_0/WEIGHTS_0"))
        return
    for joints, weights in zip(glb.accessor(attributes["JOINTS_0"]), glb.accessor(attributes["WEIGHTS_0"])):
        total = sum(weights)
        if total < 0.99 or total > 1.01:
            out.append(_finding("rig.weights", f"{name} has a vertex whose weights sum to {total:.4f}",
                                "normalize weights and leave no vertex unweighted"))
            return
        if any(weight > 0.0 and joint >= joint_count for joint, weight in zip(joints, weights)):
            out.append(_finding("rig.weights", f"{name} references a joint outside the skin"))
            return


def _check_meshes(glb, limits, out):
    world = glb.world_matrices()
    totals = {"triangles": 0, "vertices": 0, "primitives": 0}
    low, high = [math.inf] * 3, [-math.inf] * 3
    for index, node in enumerate(glb.nodes):
        if "mesh" not in node or index not in world:
            continue
        name = node.get("name", f"node {index}")
        # A skinned mesh is posed by its joints; its own node transform is ignored by glTF.
        matrix = _IDENTITY if "skin" in node else world[index]
        joint_count = len(glb.doc["skins"][node["skin"]]["joints"]) if "skin" in node else 0
        for primitive in glb.doc["meshes"][node["mesh"]]["primitives"]:
            attributes = primitive.get("attributes", {})
            missing = [key for key in ("POSITION", "NORMAL", "TEXCOORD_0") if key not in attributes]
            if primitive.get("mode", 4) != 4 or "indices" not in primitive or missing:
                out.append(_finding("mesh.attributes", f"{name} needs indexed triangles with POSITION, NORMAL and TEXCOORD_0"))
                continue
            positions = [_apply(matrix, point) for point in glb.accessor(attributes["POSITION"])]
            indices = glb.accessor(primitive["indices"])
            triangles = [tuple(indices[i : i + 3]) for i in range(0, len(indices) - len(indices) % 3, 3)]
            totals["triangles"] += len(triangles)
            totals["vertices"] += len(positions)
            totals["primitives"] += 1
            for point in positions:
                low = [min(a, b) for a, b in zip(low, point)]
                high = [max(a, b) for a, b in zip(high, point)]
            if any(not 0.0 <= c <= 1.0 for uv in glb.accessor(attributes["TEXCOORD_0"]) for c in uv):
                out.append(_finding("mesh.uv_range", f"{name} has UV coordinates outside [0, 1]"))
            _check_shell(positions, triangles, name, out)
            if "skin" in node:
                _check_weights(glb, primitive, joint_count, limits, name, out)
    totals["aabb"] = {"min": [round(c, 5) for c in low], "max": [round(c, 5) for c in high]} if totals["vertices"] else None
    return totals


def _joint_names(glb):
    skins = glb.doc.get("skins", [])
    return [glb.nodes[index]["name"] for index in skins[0]["joints"]] if skins else []


def _check_rig(glb, expected, out):
    joints = _joint_names(glb)
    if len(glb.doc.get("skins", [])) > 1:
        out.append(_finding("rig.skins", "an asset has at most one skin"))
    if sorted(joints) != sorted(expected["bones"]):
        missing = sorted(set(expected["bones"]) - set(joints))
        extra = sorted(set(joints) - set(expected["bones"]))
        out.append(_finding("rig.bones", f"joints differ from the family: missing {missing}, unexpected {extra}",
                            "export deform bones only and keep the family bone list (ART-005)"))
    return joints


def _check_sockets_and_markers(glb, expected, out):
    world = glb.world_matrices()
    by_name = {node.get("name"): index for index, node in enumerate(glb.nodes)}
    for socket, bone in expected["sockets"].items():
        index = by_name.get(socket)
        parent = glb.nodes[glb.parent[index]].get("name") if index in glb.parent else None
        if index is None or parent != bone:
            out.append(_finding("sockets.missing", f"{socket} must exist as a child of joint {bone!r} (found parent {parent!r})"))
        elif not _close(glb.nodes[index].get("scale", (1.0, 1.0, 1.0)), (1.0, 1.0, 1.0), 1e-5):
            out.append(_finding("sockets.scale", f"{socket} must keep unit scale (ART-007-I03)"))
    for marker, position in expected["markers"].items():
        index = by_name.get(marker)
        found = _apply(world[index], (0.0, 0.0, 0.0)) if index in world else None
        if found is None or not _close(found, position, 1e-4):
            out.append(_finding("orientation.marker", f"{marker} is at {found}, expected {tuple(position)} in glTF space",
                                "author front toward Blender -Y and export with +Y up (ART-011-I01)"))
    return sorted(name for name in by_name if isinstance(name, str) and name.startswith("socket_"))


def _check_human_seat(glb, expected, lod, out):
    sockets = expected["sockets"]
    if sockets.get("socket_seat") != "pelvis" or sockets.get("socket_saddle") != "pelvis":
        return
    indices = {node.get("name"): i for i, node in enumerate(glb.nodes)}
    if not {"socket_seat", "socket_saddle"} <= indices.keys():
        return
    matrices = glb.world_matrices()
    anchors = [_apply(matrices[indices[name]], (0, 0, 0)) for name in ("socket_seat", "socket_saddle")]
    if not _close(*anchors, 1e-5):
        out.append(_finding("sockets.seat_contact", "rider seat and saddle aliases must coincide (ART-007-I07)"))
        return
    if lod:
        return
    # The authoring rig takes its reference seat from a vertex of the near rest mesh before joining its face.
    for node in glb.nodes:
        if "skin" in node and "mesh" in node:
            for primitive in glb.doc["meshes"][node["mesh"]]["primitives"]:
                positions = glb.accessor(primitive["attributes"]["POSITION"])
                if any(_close(vertex, anchors[0], 1e-5) for vertex in positions):
                    return
    out.append(_finding("sockets.seat_contact", "rider seat must lie on its near reference mesh (ART-007-I04)"))


def _same_pose(first, last, path):
    if path == "rotation":
        return abs(sum(a * b for a, b in zip(first, last))) >= math.cos(math.radians(0.5) / 2)
    return _close(first, last, 1e-3)


def _check_animations(glb, expected, joints, limits, out):
    clips = {}
    for animation in glb.doc.get("animations", []):
        name, seconds = animation.get("name", ""), 0.0
        for channel in animation["channels"]:
            sampler = animation["samplers"][channel["sampler"]]
            target, path = glb.nodes[channel["target"]["node"]].get("name"), channel["target"]["path"]
            times = glb.accessor(sampler["input"])
            values = glb.accessor(sampler["output"])
            seconds = max(seconds, times[-1] - times[0])
            if target not in joints or target == "root" or path not in ("translation", "rotation"):
                out.append(_finding("animations.channel", f"{name} animates {target!r}.{path}",
                                    "clips may rotate or translate deform joints below root only (ART-006-I03)"))
            elif sampler.get("interpolation", "LINEAR") not in ("LINEAR", "STEP"):
                out.append(_finding("animations.interpolation", f"{name} must use baked LINEAR or STEP samplers"))
            elif name in expected["loops"] and not _same_pose(values[0], values[-1], path):
                out.append(_finding("animations.loop", f"{name} does not return to its first pose on {target!r}.{path}"))
        if not animation["channels"] or not 0.0 < seconds <= limits["clip_seconds"]:
            out.append(_finding("animations.duration", f"{name} needs channels and a duration up to {limits['clip_seconds']} s"))
        clips[name] = {"seconds": round(seconds, 4), "channels": len(animation["channels"])}
    if sorted(clips) != expected["clips"]:
        out.append(_finding("animations.clips", f"clips {sorted(clips)} differ from the family set {expected['clips']}"))
    return clips


def _check_budget(metrics, budget, lod, limits, expected, out):
    ceiling = budget["triangles"][lod]
    for key, limit in (("triangles", ceiling), ("bones", budget["bones"]), ("materials", budget["materials"]),
                       ("primitives", budget["primitives"]), ("bytes", limits["glb_bytes"])):
        if metrics[key] > limit:
            out.append(_finding("budget.exceeded", f"{key} is {metrics[key]}, above the limit {limit}",
                                "reduce the asset or revise ART-010 with evidence"))
    box = expected.get("aabb")
    found = metrics["aabb"]
    if box and (found is None or not _close(found["min"], box[0], 1e-3) or not _close(found["max"], box[1], 1e-3)):
        out.append(_finding("orientation.bounds", f"bounds {found} differ from the declared {box}"))


def inspect(data, expected, budget, limits, lod=0):
    """Return (metrics, findings, checks) for one exported LOD."""
    out = []
    try:
        glb = Glb(data)
        metrics = {"bytes": len(data), "generator": glb.doc.get("asset", {}).get("generator", "")}
        if not _check_container(glb, limits, out):
            return metrics, out, _summarize(out, expected)
        metrics.update(_check_meshes(glb, limits, out))
        mesh_ok = not any(item["code"].startswith("mesh.") for item in out)
        if expected.get("topology_sha256") and mesh_ok:
            signature, errors = topology.inspect(glb)
            metrics["topology_sha256"] = signature
            if signature != expected["topology_sha256"]:
                out.append(_finding("mesh.topology_signature", "the exported atlas or welds differ from the family"))
            out.extend(_finding("mesh.uv_overlap", error) for error in errors)
            box = metrics["aabb"]
            height = expected["height_m"]
            if not box or abs(box["min"][1]) > 1e-4 or abs(box["max"][1] - height) > height * .02:
                out.append(_finding("orientation.bounds", f"the loft must be grounded and stand {height} m tall"))
        joints = _check_rig(glb, expected, out)
        metrics["bones"] = len(joints)
        metrics["nodes"] = len(glb.nodes)
        metrics["materials"] = len(glb.doc.get("materials", []))
        metrics["textures"] = len(glb.doc.get("images", []))
        if any(material.get("alphaMode") == "BLEND" or material.get("doubleSided")
               for material in glb.doc.get("materials", [])):
            out.append(_finding("materials.profile", "v1 materials are single-sided and OPAQUE or MASK (ART-009-I03)",
                                "enable backface culling and avoid alpha blending"))
        metrics["sockets"] = _check_sockets_and_markers(glb, expected, out)
        _check_human_seat(glb, expected, lod, out)
        metrics["animations"] = _check_animations(glb, expected, joints, limits, out)
        _check_budget(metrics, budget, lod, limits, expected, out)
    except (GlbError, KeyError, IndexError, TypeError, ValueError, struct.error) as error:
        out.append(_finding("glb.unreadable", f"the file cannot be interpreted: {error!r}"))
        metrics = {"bytes": len(data)}
    return metrics, out, _summarize(out, expected)


def _summarize(findings, expected):
    failed = {item["code"].split(".")[0] for item in findings}
    applicable = {
        "rig": bool(expected["bones"]),
        "animations": bool(expected["clips"]),
        "sockets": bool(expected["sockets"]),
        "orientation": True,
    }
    return {
        category: "failed" if category in failed
        else "passed" if applicable.get(category, True) else "not_applicable"
        for category in CATEGORIES
    }
