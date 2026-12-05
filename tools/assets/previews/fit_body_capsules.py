"""Fit contact capsules (ADR-0044) to the mesh slices that `body_extents.py` measured.

Each body becomes up to three capsules on its facing axis, in integer centimetres:

- torso: the contiguous run of torso-band slices at least 60 % as wide as the widest one;
  its radius is the 75th percentile of those widths and it spans the run's length;
- head and neck: the whole-body slices ahead of the torso that are at least 20 % as wide as
  the torso, with their own 75th-percentile radius (never wider than the torso);
- tail (colossal families only): the tail base behind the torso while it stays at least
  35 % as wide as the torso.

Upright humans are a circle around the origin whose radius reaches the torso band's chest
or back, plus 6 cm for clothing and arm swing. Run (outside Blender):

python3 tools/assets/previews/fit_body_capsules.py mesh_slices.json
"""

import json
import sys

SLICE_CM = 10
COLOSSAL = ("tyrannosaurus_rex", "ancestral_brontosaurus")
HUMAN_CLEARANCE_CM = 6


def widths(slices):
    return sorted((int(z), w) for z, w in slices.items())


def percentile(values, share):
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(share * len(ordered)))]


def contiguous(rows, keep, seed):
    """The run of slices around `seed` whose widths pass `keep`, allowing one-slice gaps."""
    index = {z: w for z, w in rows}
    low = high = seed
    while keep(index.get(low - SLICE_CM, 0)) or keep(index.get(low - 2 * SLICE_CM, 0)):
        low -= SLICE_CM
    while keep(index.get(high + SLICE_CM, 0)) or keep(index.get(high + 2 * SLICE_CM, 0)):
        high += SLICE_CM
    return low, high


def capsule(radius, low_edge, high_edge):
    radius = max(1, round(radius))
    start, end = round(low_edge + radius), round(high_edge - radius)
    if start > end:
        start = end = round((low_edge + high_edge) / 2)
    return {"radius_cm": radius, "from_cm": start, "to_cm": end}


def fit(name, report):
    torso_rows = widths(report["slices"])
    full_rows = widths(report["full_slices"])
    if report["height_cm"] > 1.5 * (report["full"]["front_z_cm"] + report["full"]["back_z_cm"]):
        band = report["torso_band"]
        radius = max(band["front_z_cm"], band["back_z_cm"]) + HUMAN_CLEARANCE_CM
        return [capsule(radius, -radius, radius)]
    widest_z, widest = max(torso_rows, key=lambda row: (row[1], -abs(row[0])))
    low, high = contiguous(torso_rows, lambda w: w >= 0.6 * widest, widest_z)
    core = [w for z, w in torso_rows if low <= z <= high]
    torso = capsule(percentile(core, 0.75), low, high + SLICE_CM)
    capsules = [torso]
    front = [(z, w) for z, w in full_rows if z > high]
    head = []
    for z, w in front:
        if w < 0.2 * torso["radius_cm"]:
            break
        head.append((z, w))
    if head:
        radius = min(torso["radius_cm"], percentile([w for _, w in head], 0.75))
        tip = head[-1][0] + SLICE_CM
        piece = {"radius_cm": round(radius), "from_cm": torso["to_cm"], "to_cm": round(tip - radius)}
        if piece["to_cm"] - piece["from_cm"] >= radius / 2:
            capsules.append(piece)
    if name in COLOSSAL:
        rear = [(z, w) for z, w in reversed(full_rows) if z < low]
        tail = []
        for z, w in rear:
            if w < 0.35 * torso["radius_cm"]:
                break
            tail.append((z, w))
        if tail:
            radius = min(torso["radius_cm"], percentile([w for _, w in tail], 0.75))
            end = tail[-1][0]
            piece = {"radius_cm": round(radius), "from_cm": round(end + radius), "to_cm": torso["from_cm"]}
            if piece["to_cm"] - piece["from_cm"] >= radius / 2:
                capsules.insert(0, piece)
    return capsules


def main():
    report = json.loads(open(sys.argv[1], encoding="utf-8").read())
    fitted = {name: fit(name, entry) for name, entry in report.items()}
    for name, capsules in fitted.items():
        print(f"{name:24s}", json.dumps(capsules))
    if len(sys.argv) > 2:
        open(sys.argv[2], "w", encoding="utf-8").write(json.dumps(fitted, indent=2) + "\n")


main()
