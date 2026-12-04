"""Rider rest clearance probe (rider rest diagnosis): how deep each arm, and the held weapon, sit in the body
on the frames the Pose Lab posed.

The Pose Lab (`tbg-world-client --asset-lab ... --mount MOUNT --report OUT.json`) writes the world transform
of every node of the rider, of its weapon and of its saddle, with the mount's torso capsule and the support
hand's goal. This tool skins the rider's mesh as the GPU does (`contact_validator.skin`) and measures, with
`hand_contact.Surface` (signed distance, negative inside, each connected shell tested on its own):

  * every vertex of one arm (upper arm, forearm, hand, fingers; the first 10 cm from the shoulder joint left
    out, where the sleeve meets the trunk) against the rest of the body, the other arm included;
  * every vertex of the held weapon against the whole body;
  * both arms and the weapon against the mount's torso and neck capsules;
  * how far the weapon keeps from the face and neck, and from the ground under the feet (standing);

and reads the arms' geometry in the chest (`spine_03`) frame: how far each elbow sits from the midline, which
way each elbow bends compared with straight out to its own side, the distance between the hands, and which way
the support elbow's pole points: the one the solve used (`support_pole`, written since the rest fix), else, for
a diagnosis-era report, the old saddle-horn pole (`SADDLE_ELBOW_POLE` applied in the `spine_03` frame).

    blender -b --factory-startup -t 2 --python tools/assets/previews/rest_clearance.py -- \\
        REPORT.json [REPORT.json ...] [--json summary.json] [--table summary.md]

Nothing is solved again here: what is measured is what the player sees.
"""

import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contact_validator as cv  # noqa: E402
import hand_contact as hc  # noqa: E402

DIGITS = ("thumb", "index", "middle", "ring", "pinky")
SHOULDER_M = 0.10
REACH_M = 0.08
BANDS_MM = (5.0, 15.0, 30.0)
# The diagnosis-era `SADDLE_ELBOW_POLE` of crates/tbg-world-client/src/game/ik/hand_ik.rs, which play applied
# in the `spine_03` bone frame; read only for reports without a `support_pole`.
SADDLE_ELBOW_POLE = np.array([0.62, -0.58, -0.45])


def arm_bones(side):
    return {f"upperarm_{side}", f"forearm_{side}", f"hand_{side}"} | {
        f"{d}_0{i}_{side}" for d in DIGITS for i in (1, 2, 3)}


def region(name):
    if name.endswith("_l") or name.endswith("_r"):
        side = name[-1]
        stem = name[:-2]
        if stem in ("upperarm", "forearm", "hand") or stem.split("_")[0] in DIGITS:
            return f"arm_{side}"
        if stem in ("thigh", "shin", "foot", "toe"):
            return f"leg_{side}"
    return "trunk"


def posed_body(glb, nodes):
    """Skinned vertices, triangles and each vertex's dominant joint, all primitives joined."""
    verts, tris, owners, base = [], [], [], 0
    for positions, joints, weights, indices, names, ibm in glb.skinned():
        verts.append(cv.skin(positions, joints, weights, names, ibm, nodes))
        tris.append(indices + base)
        owners += [names[j] for j in joints[np.arange(len(joints)), np.argmax(weights, axis=1)]]
        base += len(positions)
    return np.concatenate(verts), np.concatenate(tris), np.array(owners)


def deepest(mm, labels):
    """The deepest depth (mm) per label, of the vertices past the first band, deepest first."""
    out = {}
    for depth, label in zip(mm, labels):
        if depth > BANDS_MM[0]:
            out[label] = max(out.get(label, 0.0), round(float(depth), 1))
    return dict(sorted(out.items(), key=lambda item: -item[1]))


def depth_summary(depths, where, parts=None):
    """Depth bands of the points inside (negative signed distance), what they sink into and, given each
    point's own part, which of them sinks."""
    inside = depths < 0.0
    mm = -depths[inside] * 1000.0
    out = {"max_mm": round(float(mm.max()), 1) if len(mm) else 0.0}
    for band in BANDS_MM:
        out[f"over_{band:g}mm"] = int((mm > band).sum())
    out["into"] = deepest(mm, np.asarray(where)[inside])
    if parts is not None:
        out["from"] = deepest(mm, np.asarray(parts)[inside])
    return out


def segment(name):
    """The arm segment a joint belongs to: upper arm, forearm, or hand (palm and fingers)."""
    stem = name[:-2]
    return stem if stem in ("upperarm", "forearm") else "hand"


def nearest_region(surface, tris, owners, points):
    places = []
    for point in points:
        index = surface.tree.find_nearest(hc.Vector(point))[2]
        places.append(region(owners[tris[index][0]]) if index is not None and index < len(tris) else "trunk")
    return places


def cap_boundary(verts, tris, center):
    """Close open sleeve seams left when removing an arm's triangles so ray-parity stays exact."""
    joined = hc.welded(verts, tris)
    orig_e = np.concatenate([
        np.stack([tris[:, 0], tris[:, 1]], axis=1),
        np.stack([tris[:, 1], tris[:, 2]], axis=1),
        np.stack([tris[:, 2], tris[:, 0]], axis=1),
    ], axis=0)
    weld_e = np.concatenate([
        np.stack([joined[:, 0], joined[:, 1]], axis=1),
        np.stack([joined[:, 1], joined[:, 2]], axis=1),
        np.stack([joined[:, 2], joined[:, 0]], axis=1),
    ], axis=0)
    rev_set = set(map(tuple, weld_e[:, ::-1]))
    c_idx = len(verts)
    cap = [[ov, ou, c_idx] for (wu, wv), (ou, ov) in zip(weld_e, orig_e) if (wu, wv) not in rev_set]
    if not cap:
        return verts, tris
    return np.vstack([verts, center[None, :]]), np.vstack([tris, np.array(cap, dtype=tris.dtype)])


def into_capsule(points, capsule):
    """Depth (m, positive inside) of each point in a capsule {a, b, r}."""
    a, b = np.asarray(capsule["a"]), np.asarray(capsule["b"])
    ab = b - a
    t = np.clip(((points - a) @ ab) / max(float(ab @ ab), 1e-9), 0.0, 1.0)
    return capsule["r"] - np.linalg.norm(points - (a + t[:, None] * ab), axis=1)


def chest_frame(nodes):
    """The chest's rotation, with its lateral axis signed so that +lateral points to the left shoulder."""
    rotation = cv.world_matrix(nodes["spine_03"])[:3, :3]
    rotation = rotation / np.linalg.norm(rotation, axis=0)
    origin = np.asarray(nodes["spine_03"]["t"])
    left = np.asarray(nodes["upperarm_l"]["t"]) - origin
    axis = int(np.argmax(np.abs(rotation.T @ left)))
    lateral = rotation[:, axis] * np.sign(rotation[:, axis] @ left)
    return rotation, origin, lateral


def arm_geometry(nodes, side, origin, lateral):
    shoulder, elbow, wrist = (np.asarray(nodes[f"{b}_{side}"]["t"]) for b in ("upperarm", "forearm", "hand"))
    outward = lateral if side == "l" else -lateral
    reach = wrist - shoulder
    along = reach / max(np.linalg.norm(reach), 1e-9)
    bend = elbow - shoulder - along * ((elbow - shoulder) @ along)
    bend_dir = bend / max(np.linalg.norm(bend), 1e-9)
    return {
        "elbow_from_midline_m": round(float((elbow - origin) @ outward), 3),
        "wrist_from_midline_m": round(float((wrist - origin) @ outward), 3),
        "shoulder_from_midline_m": round(float((shoulder - origin) @ outward), 3),
        "elbow_bend_outward_deg": round(float(np.degrees(np.arccos(np.clip(bend_dir @ outward, -1, 1)))), 1),
        "elbow_angle_deg": round(float(np.degrees(np.arccos(np.clip(
            ((shoulder - elbow) / np.linalg.norm(shoulder - elbow)) @ ((wrist - elbow) / np.linalg.norm(wrist - elbow)),
            -1, 1)))), 1),
    }


class Probe:
    def __init__(self):
        self.models = {}

    def glb(self, kind, asset):
        path = hc.ROOT / "assets" / kind / asset / "lod0.glb"
        if path not in self.models:
            self.models[path] = cv.Glb(path)
        return self.models[path]

    def arm(self, side, verts, tris, owners, nodes):
        bones = arm_bones(side)
        on_arm = np.isin(owners, list(bones))
        shoulder = np.asarray(nodes[f"upperarm_{side}"]["t"])
        far = np.linalg.norm(verts - shoulder, axis=1) > SHOULDER_M
        points = verts[on_arm & far]
        rest = tris[~on_arm[tris].any(axis=1)]
        capped_verts, capped_tris = cap_boundary(verts, rest, shoulder)
        surface = hc.Surface(capped_verts, capped_tris)
        depths, _ = surface.signed(points, reach=REACH_M)
        inside = depths < -BANDS_MM[0] / 1000.0
        where = np.full(len(points), "-", dtype=object)
        where[inside] = nearest_region(surface, rest, owners, points[inside])
        parts = [segment(name) for name in owners[on_arm & far]]
        return depth_summary(depths, where, parts), points

    def weapon(self, frame, verts, tris, owners):
        asset, weapon_nodes = frame["weapon"]["asset"], frame["weapon"]["nodes"]
        points = []
        for positions, joints, weights, _, names, ibm in self.glb("equipment", asset).skinned():
            points.append(cv.skin(positions, joints, weights, names, ibm, weapon_nodes))
        points = np.concatenate(points)[::3]
        surface = hc.Surface(verts, tris)
        depths, _ = surface.signed(points, reach=REACH_M)
        inside = depths < -BANDS_MM[0] / 1000.0
        where = np.full(len(points), "-", dtype=object)
        where[inside] = nearest_region(surface, tris, owners, points[inside])
        return depth_summary(depths, where), points

    def measure(self, path):
        frame = json.loads(Path(path).read_text())["motion"]["pose"][0]
        nodes = frame["nodes"]
        verts, tris, owners = posed_body(self.glb("characters", frame["asset"]), nodes)
        rotation, origin, lateral = chest_frame(nodes)
        result = {"report": Path(path).name, "body": frame["asset"], "stroke": frame["stroke"],
                  "offhand": frame.get("offhand"), "offhand_weight": round(frame.get("offhand_weight", 0.0), 3),
                  "pose_weight": round(frame.get("pose_weight", 0.0), 3), "arms": {}}
        mount = frame.get("mount")
        for side in ("l", "r"):
            depth, points = self.arm(side, verts, tris, owners, nodes)
            entry = {"body": depth, **arm_geometry(nodes, side, origin, lateral)}
            if mount:
                entry["mount_mm"] = mount_depth(points, mount)
            result["arms"][side] = entry
        hands = [np.asarray(nodes[f"hand_{s}"]["t"]) for s in ("l", "r")]
        result["hand_gap_m"] = round(float(np.linalg.norm(hands[0] - hands[1])), 3)
        support = frame.get("support_pole")
        if support:
            # The support side is the arm whose elbow the solve reported.
            elbow = np.asarray(support[0])
            side = min(("l", "r"), key=lambda s: np.linalg.norm(np.asarray(nodes[f"forearm_{s}"]["t"]) - elbow))
            pole, palm = np.asarray(support[1]), nodes[f"socket_palm_{side}"]
            outward = lateral if side == "l" else -lateral
        else:
            side, pole = "l", rotation @ SADDLE_ELBOW_POLE
            palm, outward = nodes.get("socket_grip_left", nodes["hand_l"]), lateral
        result["support_side"] = side
        result["saddle_pole_outward_deg"] = round(float(np.degrees(np.arccos(np.clip(
            (pole / np.linalg.norm(pole)) @ outward, -1, 1)))), 1)
        goal = frame.get("support_goal")
        if goal:
            result["support_goal_from_midline_m"] = round(float((np.asarray(goal) - origin) @ lateral), 3)
            result["support_miss_m"] = round(float(np.linalg.norm(np.asarray(palm["t"]) - np.asarray(goal))), 3)
        if frame.get("weapon"):
            depth, points = self.weapon(frame, verts, tris, owners)
            result["weapon"] = {"asset": frame["weapon"]["asset"], "body": depth}
            # How far the weapon keeps from the face and neck, and from the ground under the feet.
            head = verts[np.isin(owners, ["head", "neck"])]
            if len(head):
                gaps = np.linalg.norm(points[:, None, :] - head[None, ::4, :], axis=2)
                result["weapon"]["head_gap_m"] = round(float(gaps.min()), 3)
            result["weapon"]["ground_m"] = round(float(points[:, 1].min() - verts[:, 1].min()), 3)
            if mount:
                result["weapon"]["mount_mm"] = mount_depth(points, mount)
        return result


def mount_depth(points, mount):
    """Deepest point inside the mount's torso or neck capsule (mm)."""
    capsules = [mount] + ([mount["neck"]] if mount.get("neck") else [])
    return round(float(max(max(into_capsule(points, c).max(), 0.0) for c in capsules) * 1000.0), 1)


def table(results):
    lines = ["| report | stroke | offhand (w) | arm | into body max mm | >15 mm verts | into | sinking part "
             "| elbow from midline m | bend vs outward ° | mount mm |",
             "|---|---|---|---|---|---|---|---|---|---|---|"]
    for r in results:
        for side, arm in r["arms"].items():
            into = ", ".join(f"{k} {v}" for k, v in list(arm["body"]["into"].items())[:3]) or "-"
            part = ", ".join(f"{k} {v}" for k, v in arm["body"].get("from", {}).items()) or "-"
            lines.append(f"| {r['report']} | {r['stroke']} | {r['offhand']} ({r['offhand_weight']}) | {side} | "
                         f"{arm['body']['max_mm']} | {arm['body']['over_15mm']} | {into} | {part} | "
                         f"{arm['elbow_from_midline_m']} | {arm['elbow_bend_outward_deg']} | "
                         f"{arm.get('mount_mm', '-')} |")
        if "weapon" in r:
            w = r["weapon"]
            into = ", ".join(f"{k} {v}" for k, v in list(w["body"]["into"].items())[:3]) or "-"
            lines.append(f"| {r['report']} | | | weapon | {w['body']['max_mm']} | {w['body']['over_15mm']} | {into} "
                         f"| | | | {w.get('mount_mm', '-')} |")
    return "\n".join(lines) + "\n"


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]

    def option(flag):
        if flag not in argv:
            return None
        at = argv.index(flag)
        value = argv[at + 1]
        del argv[at:at + 2]
        return Path(value)

    json_out, table_out = option("--json"), option("--table")
    probe = Probe()
    results = [probe.measure(path) for path in argv]
    if json_out:
        json_out.write_text(json.dumps(results, indent=1) + "\n")
    text = table(results)
    if table_out:
        table_out.write_text(text)
    print(text)


if __name__ == "__main__":
    main()
