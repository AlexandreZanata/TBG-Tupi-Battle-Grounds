"""Read a skinned GLB's body primitive into numpy arrays (no Blender needed)."""

import json
import struct

import numpy as np

_COMPONENTS = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
_WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Glb:
    def __init__(self, data):
        if data[:4] != b"glTF":
            raise ValueError("not a GLB")
        length = struct.unpack_from("<I", data, 12)[0]
        self.doc = json.loads(data[20:20 + length])
        start = 20 + length
        self.bin = data[start + 8:start + 8 + struct.unpack_from("<I", data, start)[0]] if len(data) > start else b""

    @classmethod
    def load(cls, path):
        with open(path, "rb") as source:
            return cls(source.read())

    def _view(self, view_index, offset, count, dtype, width):
        view = self.doc["bufferViews"][view_index]
        start = view.get("byteOffset", 0) + offset
        stride = view.get("byteStride", 0) or dtype.itemsize * width
        return np.ndarray((count, width), dtype=dtype, buffer=self.bin, offset=start, strides=(stride, dtype.itemsize))

    def accessor(self, index):
        acc = self.doc["accessors"][index]
        dtype = np.dtype(_COMPONENTS[acc["componentType"]]).newbyteorder("<")
        width = _WIDTH[acc["type"]]
        if "bufferView" in acc:
            rows = self._view(acc["bufferView"], acc.get("byteOffset", 0), acc["count"], dtype, width)
        else:
            rows = np.zeros((acc["count"], width), dtype=dtype)
        sparse = acc.get("sparse")
        if sparse:
            # Morph targets export sparse: only the moved vertices carry values.
            rows = rows.copy()
            kind = np.dtype(_COMPONENTS[sparse["indices"]["componentType"]]).newbyteorder("<")
            ids = self._view(sparse["indices"]["bufferView"], sparse["indices"].get("byteOffset", 0),
                             sparse["count"], kind, 1)[:, 0]
            rows[ids] = self._view(sparse["values"]["bufferView"], sparse["values"].get("byteOffset", 0),
                                   sparse["count"], dtype, width)
        array = rows.astype(np.float64 if dtype == np.float32 else rows.dtype)
        if acc.get("normalized"):
            array = array.astype(np.float64) / np.iinfo(dtype).max
        return array[:, 0] if width == 1 else array

    def raw_accessor(self, index):
        """The accessor's tightly packed little-endian bytes."""
        acc = self.doc["accessors"][index]
        dtype = np.dtype(_COMPONENTS[acc["componentType"]]).newbyteorder("<")
        view = self.doc["bufferViews"][acc["bufferView"]]
        width = _WIDTH[acc["type"]]
        offset = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        stride = view.get("byteStride", 0) or dtype.itemsize * width
        rows = np.ndarray((acc["count"], width), dtype=dtype, buffer=self.bin, offset=offset, strides=(stride, dtype.itemsize))
        return np.ascontiguousarray(rows).tobytes()

    def skinned_mesh(self):
        """(node, mesh) of the one skinned mesh node."""
        for node in self.doc["nodes"]:
            if "skin" in node and "mesh" in node:
                return node, self.doc["meshes"][node["mesh"]]
        raise ValueError("no skinned mesh")

    def joints(self):
        skin = self.doc["skins"][0]
        names = [self.doc["nodes"][i]["name"] for i in skin["joints"]]
        inverse = self.accessor(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
        return names, inverse


def body(path):
    """Arrays of the skinned body primitive of a GLB (first primitive)."""
    glb = Glb.load(path)
    _, mesh = glb.skinned_mesh()
    primitive = mesh["primitives"][0]
    attributes = primitive["attributes"]
    result = {key.lower(): glb.accessor(index) for key, index in attributes.items()}
    result["indices"] = glb.accessor(primitive["indices"]).astype(np.int64).reshape(-1, 3)
    names, inverse = glb.joints()
    result["joint_names"] = names
    result["rest_joints"] = np.array([np.linalg.inv(matrix)[:3, 3] for matrix in inverse])
    result["layout"] = layout_hash(glb, primitive)
    result["targets"] = [{key.lower(): glb.accessor(index) for key, index in target.items()}
                         for target in primitive.get("targets", [])]
    return result


def layout_hash(glb, primitive):
    """ART-016 layout: sha256 of POSITION (f32x3 LE, vertex order) then the indices widened to u32 LE."""
    import hashlib

    positions = glb.raw_accessor(primitive["attributes"]["POSITION"])
    indices = glb.accessor(primitive["indices"]).astype("<u4").tobytes()
    return hashlib.sha256(positions + indices).hexdigest()


def mesh_positions(path):
    """POSITION of every primitive of every mesh node, concatenated in file order (module anchors)."""
    glb = Glb.load(path)
    rows = []
    for node in glb.doc["nodes"]:
        if "mesh" not in node:
            continue
        for primitive in glb.doc["meshes"][node["mesh"]]["primitives"]:
            rows.append(glb.accessor(primitive["attributes"]["POSITION"]))
    return np.concatenate(rows) if rows else np.zeros((0, 3))
