"""Prepare the compact CC0 MakeHuman target source of the Living Identity family (no Blender needed).

Usage: python3 prepare_makehuman.py <MPFB 2.0.17 src/mpfb/data> <asset_source/characters>

Reads the hm08 base mesh and the MPFB targets the family uses and writes
`identity-makehuman.npz`: the hm08 body surface and joint centres (for the body correspondence), sparse
body targets, and the face targets already carried onto the runtime head (`anatomical-head-runtime.npz`)
through each runtime vertex's closest point on the hm08 head, plus the mean shift of each eyeball.
Every target is a CC0 MakeHuman target (MPFB v2.0.17); values stay in hm08 decimetre units.
"""

import gzip
import hashlib
import sys
from pathlib import Path

import numpy as np

# Body targets: name -> target files summed (left and right halves are disjoint).
BODY = {
    "macro_average": ["macrodetails/universal-male-young-averagemuscle-averageweight"],
    "macro_maxweight": ["macrodetails/universal-male-young-averagemuscle-maxweight"],
    "macro_minweight": ["macrodetails/universal-male-young-averagemuscle-minweight"],
    "macro_maxmuscle": ["macrodetails/universal-male-young-maxmuscle-averageweight"],
    "macro_minmuscle": ["macrodetails/universal-male-young-minmuscle-averageweight"],
    **{f"{name}_{way}": [f"{folder}/{file}-{way}"] for name, folder, file in (
        ("bust", "torso", "measure-bust-circ"), ("pectoral", "torso", "torso-muscle-pectoral"),
        ("underbust", "torso", "measure-underbust-circ"), ("waist", "torso", "measure-waist-circ"),
        ("hips", "torso", "measure-hips-circ"), ("belly", "stomach", "stomach-pregnant"),
        ("buttocks", "buttocks", "buttocks-volume"), ("neck", "neck", "measure-neck-circ"),
        ("neck_double", "neck", "neck-double"), ("upperarm", "arms", "measure-upperarm-circ"),
        ("thigh", "legs", "measure-thigh-circ"), ("calf", "legs", "measure-calf-circ"),
        ("head_fat", "head", "head-fat"), ("dorsi", "torso", "torso-muscle-dorsi"),
        ("shoulder_muscle", "arms", "l-upperarm-shoulder-muscle"))
       for way in ("incr", "decr")},
    **{f"{part}_{kind}_{way}": [f"{folder}/{side}-{part}-{kind}-{way}" for side in "lr"]
       for part, folder in (("upperarm", "arms"), ("lowerarm", "arms"), ("upperleg", "legs"),
                            ("lowerleg", "legs"))
       for kind in ("fat", "muscle") for way in ("incr", "decr")},
}
BODY["shoulder_muscle_incr"] = ["arms/l-upperarm-shoulder-muscle-incr", "arms/r-upperarm-shoulder-muscle-incr"]
BODY["shoulder_muscle_decr"] = ["arms/l-upperarm-shoulder-muscle-decr", "arms/r-upperarm-shoulder-muscle-decr"]

# Face targets carried onto the runtime head.
_PAIRS = {
    "nose_vert": "nose/nose-scale-vert", "nose_horiz": "nose/nose-scale-horiz", "nose_flaring": "nose/nose-flaring",
    "nose_depth": "nose/nose-scale-depth", "nose_point_width": "nose/nose-point-width",
    "chin_prominent": "chin/chin-prominent", "chin_height": "chin/chin-height", "chin_width": "chin/chin-width",
    "eyebrows_angle": "eyebrows/eyebrows-angle", "mouth_horiz": "mouth/mouth-scale-horiz",
    "upperlip_volume": "mouth/mouth-upperlip-volume", "lowerlip_volume": "mouth/mouth-lowerlip-volume",
    "forehead_vert": "forehead/forehead-scale-vert", "head_vert": "head/head-scale-vert",
    "head_age": "head/head-age", "head_fat": "head/head-fat", "neck_double": "neck/neck-double",
    "neck": "neck/measure-neck-circ", "lip_cupidsbow": "mouth/mouth-cupidsbow",
}
FACE = {f"{name}_{way}": [f"{path}-{way}"] for name, path in _PAIRS.items() for way in ("incr", "decr")}
FACE["eyebrows_angle_incr"] = ["eyebrows/eyebrows-angle-up"]
FACE["eyebrows_angle_decr"] = ["eyebrows/eyebrows-angle-down"]
FACE.update({
    "eyebrows_up": ["eyebrows/eyebrows-trans-up"], "eyebrows_down": ["eyebrows/eyebrows-trans-down"],
    "cheek_bones_incr": ["cheek/l-cheek-bones-incr", "cheek/r-cheek-bones-incr"],
    "cheek_bones_decr": ["cheek/l-cheek-bones-decr", "cheek/r-cheek-bones-decr"],
    "cheek_volume_incr": ["cheek/l-cheek-volume-incr", "cheek/r-cheek-volume-incr"],
    "cheek_volume_decr": ["cheek/l-cheek-volume-decr", "cheek/r-cheek-volume-decr"],
    "eye_up": ["eyes/l-eye-trans-up", "eyes/r-eye-trans-up"],
    "eye_down": ["eyes/l-eye-trans-down", "eyes/r-eye-trans-down"],
    "eye_in": ["eyes/l-eye-trans-in", "eyes/r-eye-trans-in"],
    "eye_out": ["eyes/l-eye-trans-out", "eyes/r-eye-trans-out"],
    "eye_height_incr": ["eyes/l-eye-height2-incr", "eyes/r-eye-height2-incr"],
    "eye_height_decr": ["eyes/l-eye-height2-decr", "eyes/r-eye-height2-decr"],
    "eye_bag_incr": ["eyes/l-eye-bag-incr", "eyes/r-eye-bag-incr"],
    **{f"ear_{kind}": [f"ears/{side}-ear-{kind}" for side in "lr"]
       for kind in ("scale-incr", "scale-decr", "shape-pointed", "shape-round", "shape-square", "shape-triangle",
                    "flap-incr", "flap-decr", "lobe-incr", "lobe-decr", "wing-incr", "wing-decr")},
})
# Joint centres used as correspondence landmarks (hm08 helper groups).
JOINTS = ("pelvis", "spine-1", "spine-2", "spine-3", "spine-4", "neck", "head", "l-clavicle", "l-shoulder",
          "l-elbow", "l-hand", "l-upper-leg", "l-knee", "l-ankle", "l-foot-1", "l-foot-2", "l-scapula",
          "l-finger-3-1", "l-eye", "r-clavicle", "r-shoulder", "r-elbow", "r-hand", "r-upper-leg", "r-knee",
          "r-ankle", "r-foot-1", "r-foot-2", "r-scapula", "r-finger-3-1", "r-eye")


def read_base(data):
    vertices, groups, body_faces, group = [], {}, [], None
    for line in (data / "3dobjs/base.obj").read_text().splitlines():
        row = line.split()
        if not row:
            continue
        if row[0] == "v":
            vertices.append(tuple(map(float, row[1:4])))
        elif row[0] == "g":
            group = row[1]
        elif row[0] == "f":
            ids = [int(p.split("/")[0]) - 1 for p in row[1:]]
            groups.setdefault(group, set()).update(ids)
            if group == "body":
                body_faces.append(ids)
    return np.asarray(vertices), groups, np.asarray(body_faces)


def read_target(data, path, count):
    delta = np.zeros((count, 3))
    with gzip.open(data / "targets" / f"{path}.target.gz", "rt") as source:
        for line in source:
            if line[:1].isdigit():
                index, *values = line.split()
                delta[int(index)] += np.array(values, dtype=float)
    return delta


def closest_on_triangles(points, a, b, c):
    """Closest point on each of the triangles (a, b, c) for every point: (triangle index, barycentric)."""
    best = np.full(len(points), np.inf)
    index = np.zeros(len(points), dtype=int)
    weights = np.zeros((len(points), 3))
    for start in range(0, len(a), 512):
        ta, tb, tc = a[start:start + 512], b[start:start + 512], c[start:start + 512]
        ab, ac = tb - ta, tc - ta
        rel = points[:, None, :] - ta[None]
        d00, d01, d11 = (ab * ab).sum(-1), (ab * ac).sum(-1), (ac * ac).sum(-1)
        d20, d21 = (rel * ab).sum(-1), (rel * ac).sum(-1)
        denom = np.maximum(d00 * d11 - d01 * d01, 1e-18)
        v = np.clip((d11 * d20 - d01 * d21) / denom, 0, 1)
        w = np.clip((d00 * d21 - d01 * d20) / denom, 0, 1)
        scale = np.maximum(v + w, 1.0)
        v, w = v / scale, w / scale
        u = 1 - v - w
        projected = u[..., None] * ta + v[..., None] * tb + w[..., None] * tc
        distance = np.linalg.norm(points[:, None, :] - projected, axis=-1)
        local = distance.argmin(axis=1)
        rows = np.arange(len(points))
        better = distance[rows, local] < best
        best[better] = distance[rows, local][better]
        index[better] = local[better] + start
        weights[better] = np.stack((u, v, w), axis=-1)[rows, local][better]
    return index, weights, best


def main(data, destination):
    data, destination = Path(data), Path(destination)
    vertices, groups, body_faces = read_base(data)
    body_index = np.array(sorted(groups["body"]))
    local = -np.ones(len(vertices), dtype=int)
    local[body_index] = np.arange(len(body_index))
    result = {"body_points": vertices[body_index].astype("f4"),
              "body_index": body_index.astype("u4"),
              "body_faces": local[body_faces].astype("u2"),
              "joint_names": np.array(JOINTS),
              "joints": np.array([vertices[sorted(groups["joint-" + name])].mean(axis=0) for name in JOINTS], "f4")}
    for name, paths in BODY.items():
        delta = sum(read_target(data, path, len(vertices)) for path in paths)[body_index]
        moved = np.nonzero(np.abs(delta).max(axis=1) > 0)[0]
        result[f"body__{name}__index"] = moved.astype("u2")
        result[f"body__{name}__delta"] = delta[moved].astype("f4")
    # The runtime head was reduced from the hm08 head (survivor/prepare_head.py): carry each face target
    # from the full head to every runtime vertex by its closest point on the full head's surface.
    head_faces = body_faces[(vertices[body_faces, 1] > 5.8).all(axis=1)]
    with np.load(destination / "anatomical-head-runtime.npz") as runtime:
        runtime_points = runtime["points"].astype(float)
    quads = head_faces
    a = vertices[np.concatenate((quads[:, 0], quads[:, 0]))]
    b = vertices[np.concatenate((quads[:, 1], quads[:, 2]))]
    c = vertices[np.concatenate((quads[:, 2], quads[:, 3]))]
    corners = np.concatenate((quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]))
    triangle, weights, gap = closest_on_triangles(runtime_points, a, b, c)
    print(f"runtime head on hm08 head: max gap {gap.max():.5f}, mean {gap.mean():.6f} (dm)")
    eyes = [np.array(sorted(groups[f"helper-{side}-eye"])) for side in "rl"]
    for name, paths in FACE.items():
        delta = sum(read_target(data, path, len(vertices)) for path in paths)
        carried = (delta[corners[triangle]] * weights[..., None]).sum(axis=1)
        result[f"face__{name}"] = carried.astype("f4")
        result[f"eye__{name}"] = np.array([delta[eye].mean(axis=0) for eye in eyes], "f4")
    np.savez_compressed(destination / "identity-makehuman.npz", **result)
    digest = hashlib.sha256((destination / "identity-makehuman.npz").read_bytes()).hexdigest()
    print("identity-makehuman.npz", digest)


if __name__ == "__main__":
    main(*sys.argv[1:3])
