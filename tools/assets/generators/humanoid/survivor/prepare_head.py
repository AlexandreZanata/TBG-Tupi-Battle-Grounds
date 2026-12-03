"""Prepare the compact CC0 head and expression source from an unpacked MPFB 2.0.17 release."""

import gzip
from pathlib import Path
import sys

import numpy as np
from PIL import Image


def extract(data, destination):
    vertices, texcoords, polygons = [], [], []
    group = None
    for line in (data / "3dobjs/base.obj").read_text().splitlines():
        row = line.split()
        if not row:
            continue
        if row[0] == "v":
            vertices.append(tuple(map(float, row[1:4])))
        elif row[0] == "vt":
            texcoords.append(tuple(map(float, row[1:3])))
        elif row[0] == "g":
            group = row[1]
        elif row[0] == "f" and group == "body":
            polygons.append([[int(i) - 1 for i in p.split("/")[:2]] for p in row[1:]])
    vertices = np.asarray(vertices)
    polygons = np.array(polygons)
    polygons = polygons[(vertices[polygons[:, :, 0], 1] > 5.8).all(axis=1)]
    indices, faces = np.unique(polygons[:, :, 0], return_inverse=True)
    result = {
        "points": vertices[indices].astype("f4"),
        "faces": faces.reshape(-1, 4).astype("u2"),
    }
    uv = np.asarray(texcoords)[polygons[:, :, 1]].mean(axis=1)
    materials = np.zeros(len(faces.reshape(-1, 4)), dtype="u1")
    for code, name in enumerate(("lips", "inside-mouth", "eyelids"), 1):
        mask = np.array(Image.open(data / f"textures/mpfb_{name}.jpg"))
        row, col = (
            ((1 - uv[:, 1]) * mask.shape[0]).astype(int),
            (uv[:, 0] * mask.shape[1]).astype(int),
        )
        materials[mask[row, col] > 145] = code
    result["regions"] = materials

    units = (
        "eye-left-closure",
        "eye-right-closure",
        "eye-left-opened-up",
        "eye-right-opened-up",
        "eye-left-slit",
        "eye-right-slit",
        "eyebrows-left-up",
        "eyebrows-right-up",
        "eyebrows-left-down",
        "eyebrows-right-down",
        "mouth-corner-puller",
        "mouth-compression",
        "mouth-depression",
        "mouth-open",
        "nose-left-elevation",
        "nose-right-elevation",
    )
    for name in units:
        movement = np.zeros_like(vertices)
        for ancestry in ("african", "asian", "caucasian"):
            path = data / "targets/expression/units" / ancestry / (name + ".target.gz")
            with gzip.open(path, "rt") as target:
                for line in target:
                    if line[:1].isdigit():
                        vertex, *delta = line.split()
                        movement[int(vertex)] += np.array(delta, dtype=float) / 3
        result[name] = movement[indices].astype("f4")
    np.savez_compressed(destination, **result)


if __name__ == "__main__":
    extract(Path(sys.argv[1]), sys.argv[2])
