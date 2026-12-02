"""Measure the actual exported glTF weights, bind hierarchy, socket offsets and animation durations."""

import argparse
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from validators.glb import Glb


def audit(path):
    asset = Glb(path.read_bytes())
    doc = asset.doc
    world = asset.world_matrices()
    names = {i: node["name"] for i, node in enumerate(asset.nodes)}
    joints = doc["skins"][0]["joints"]
    hierarchy = {names[i]: names[asset.parent[i]] for i in joints}
    sockets = {
        names[i]: [round(x, 6) for x in world[i][12:15]] for i in world if names[i].startswith("socket_")
    }
    positions = {names[i]: [round(x, 6) for x in world[i][12:15]] for i in joints}
    clips = {
        anim["name"]: round(
            max(doc["accessors"][s["input"]]["max"][0] for s in anim["samplers"])
            - min(doc["accessors"][s["input"]]["min"][0] for s in anim["samplers"]),
            5,
        )
        for anim in doc["animations"]
    }
    primitives = [p for mesh in doc["meshes"] for p in mesh["primitives"]]
    count = lambda key: sum(doc["accessors"][p["attributes"][key]]["count"] for p in primitives)
    weights = [w for p in primitives for w in asset.accessor(p["attributes"]["WEIGHTS_0"])]
    return {
        "bytes": path.stat().st_size,
        "triangles": sum(doc["accessors"][p["indices"]]["count"] // 3 for p in primitives),
        "vertices": count("POSITION"),
        "materials": len(doc["materials"]),
        "primitives": len(primitives),
        "bones": len(joints),
        "influences_max": max(sum(v > 0 for v in w) for w in weights),
        "weight_sum_max_error": round(max(abs(1 - sum(w)) for w in weights), 6),
        "joint_parents": hierarchy,
        "joint_positions_m": positions,
        "sockets_m": sockets,
        "clips_seconds": clips,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("original", type=Path)
    parser.add_argument("pilot", type=Path)
    args = parser.parse_args()
    old, new = (audit(p) for p in (args.original, args.pilot))
    for key in ("joint_parents", "clips_seconds"):
        if old[key] != new[key]:
            raise SystemExit(f"Changed {key}")
    if old["sockets_m"].keys() != new["sockets_m"].keys():
        raise SystemExit("Changed socket names")

    def displacement(key):
        return {
            name: round(sum((a - b) ** 2 for a, b in zip(value, new[key][name])) ** 0.5, 6)
            for name, value in old[key].items()
        }

    print(
        json.dumps(
            {
                "original": old,
                "pilot": new,
                "joint_rest_delta_m": displacement("joint_positions_m"),
                "socket_rest_delta_m": displacement("sockets_m"),
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
