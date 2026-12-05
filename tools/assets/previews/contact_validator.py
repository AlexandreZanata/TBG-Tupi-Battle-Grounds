"""Contact Validator V2 (ART-015 V2): both hands on the weapon, measured on the frames the game posed.

The Pose Lab (`tbg-world-client --asset-lab ... --report OUT.json`, driven by `contact_sweep.py`) writes the
world transform of every node of the character and of the held weapon for the frame it captured, with the
runtime's own contact report: each hand's contact phase, the contact its keys ask for, the palm's miss, the
wrist's strain and the weapon's depth in the body. This tool skins the character's hands and the weapon as
the GPU does (glTF linear blend skinning: joint world matrix times inverse bind matrix) and measures every
hand-skin vertex against the weapon with `hand_contact.Surface` (signed distance, negative inside). Nothing
is solved again here: what is measured is what the player sees.

A hand fails a frame when
  * a vertex is deeper than 2 mm in the weapon (ART-015-I02);
  * its keys ask for contact, its fingers are closed and neither palm nor any digit is within 3 mm of the
    weapon: a closed hand in the air;
  * it is gripping or supporting while its palm is more than 2 cm off the point its key asks for;
  * its wrist is held past the passive range by more than 0.2 rad (the solver's strain);
and a frame fails when the weapon is deeper than 8 mm in the body (the solver's clearance). Across one
weapon's samples, a palm faster than 4 m/s between two samples at most 0.011 apart (a key, or the middle
of a key span, and just after it; the stroke's real duration comes from the weapon's authoritative cooldown
and reload ticks), or moving more than 2 cm across a stroke boundary (the settled aim `aim:2` into the shot,
the shot into the reload, the reload into a fresh aim `aim:0`), is a jump: faster than a hand moves, a
frame-to-frame pop at 60 fps.

    blender -b --factory-startup -t 2 --python tools/assets/previews/contact_validator.py -- \\
        REPORT_DIR [--json summary.json] [--table summary.md] [--suggest]

`--suggest` searches, for each hand that sinks into the weapon at one of its own weapon-socket keys, the
smallest shift (26 directions, 1 to 30 mm) that leaves no vertex deeper than 1 mm while a digit or the
palm stays within 3 mm, and prints it in the weapon's asset frame: the change to that key's `offset`.
It never writes the profile.
"""

import json
import re
import struct
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hand_contact as hc  # noqa: E402  (Blender's BVH lives behind it)

DIGITS = ("thumb", "index", "middle", "ring", "pinky")
DEPTH_LIMIT_MM = 2.0
TOUCH_MM = 3.0
MISS_LIMIT_M = 0.02
STRAIN_LIMIT_RAD = 0.2
BODY_LIMIT_M = 0.008
JUMP_LIMIT_M = 0.02
SPEED_LIMIT = 4.0
CLOSE_SAMPLES = 0.011
TICKS_PER_SECOND = 20.0
CLOSED_CURL = 0.15
SHIFTS_MM = (1, 2, 3, 4, 5, 6, 8, 10, 12, 15, 18, 22, 26, 30)
DIRECTIONS = [np.array(d, float) / np.linalg.norm(d) for d in
              ((x, y, z) for x in (-1, 0, 1) for y in (-1, 0, 1) for z in (-1, 0, 1)) if any(d)]
HOLDING = ("gripping", "supporting")
COMPONENT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
NAME = re.compile(r"(.+)-(aim|release|reload)_([0-9.]+)\.json")


class Glb:
    """The parts of a binary glTF a skinning pass needs."""

    def __init__(self, path):
        data = Path(path).read_bytes()
        length = struct.unpack_from("<I", data, 12)[0]
        self.json = json.loads(data[20:20 + length])
        start = 20 + length
        self.bin = data[start + 8:start + 8 + struct.unpack_from("<I", data, start)[0]]
        self.names = [node.get("name", "") for node in self.json["nodes"]]

    def accessor(self, index):
        acc = self.json["accessors"][index]
        view = self.json["bufferViews"][acc["bufferView"]]
        dtype, width = COMPONENT[acc["componentType"]], WIDTH[acc["type"]]
        offset = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
        itemsize = np.dtype(dtype).itemsize * width
        stride = view.get("byteStride", 0) or itemsize
        raw = np.frombuffer(self.bin, np.uint8, (acc["count"] - 1) * stride + itemsize, offset)
        rows = np.lib.stride_tricks.as_strided(raw, (acc["count"], itemsize), (stride, 1))
        out = np.frombuffer(rows.tobytes(), dtype).reshape(acc["count"], width)
        if acc.get("normalized") and dtype != np.float32:
            out = out.astype(np.float64) / np.iinfo(dtype).max
        return out

    def skinned(self):
        """(positions, joints, weights, triangles, joint names, inverse binds) of every skinned primitive."""
        for node in self.json["nodes"]:
            if "mesh" not in node or "skin" not in node:
                continue
            skin = self.json["skins"][node["skin"]]
            names = [self.names[j] for j in skin["joints"]]
            ibm = self.accessor(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(np.float64)
            for prim in self.json["meshes"][node["mesh"]]["primitives"]:
                attrs = prim["attributes"]
                yield (self.accessor(attrs["POSITION"]).astype(np.float64),
                       self.accessor(attrs["JOINTS_0"]).astype(np.int64),
                       self.accessor(attrs["WEIGHTS_0"]).astype(np.float64),
                       self.accessor(prim["indices"]).reshape(-1, 3).astype(np.int64), names, ibm)


def hidden(node):
    """A part the runtime hides (a nocked arrow before it is drawn) is scaled to nothing."""
    return None in node["r"] or not any(node["s"])


def world_matrix(node):
    """A report node's world transform (translation `t`, quaternion `r` as xyzw, scale `s`) as a 4x4; a
    hidden node's is zero."""
    if hidden(node):
        return np.zeros((4, 4))
    x, y, z, w = node["r"]
    rotation = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                         [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                         [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
    m = np.eye(4)
    m[:3, :3] = rotation * np.asarray(node["s"])[None, :]
    m[:3, 3] = node["t"]
    return m


def skin(positions, joints, weights, names, ibm, nodes):
    missing = [n for n in names if n not in nodes]
    if missing:
        raise KeyError(f"report has no world transform for joints {missing[:4]}")
    mats = np.stack([world_matrix(nodes[n]) @ ibm[i] for i, n in enumerate(names)])
    homo = np.c_[positions, np.ones(len(positions))]
    out = np.zeros((len(positions), 3))
    for k in range(joints.shape[1]):
        out += weights[:, k:k + 1] * np.einsum("nij,nj->ni", mats[joints[:, k]], homo)[:, :3]
    return out


class Hand:
    """One side's hand skin: its vertices, the digit or palm each belongs to, and how far each finger's
    tip lies from its knuckle when open (the bind pose), to read how closed the fingers are."""

    def __init__(self, glb, side):
        self.side = side
        self.parts, self.open = [], {}
        for positions, joints, weights, _, names, ibm in glb.skinned():
            label = [self.label(n) for n in names]
            on_hand = sum(weights[:, k] * np.array([label[j] is not None for j in joints[:, k]])
                          for k in range(joints.shape[1]))
            keep = np.flatnonzero(on_hand > 0.5)
            if not len(keep):
                continue
            dominant = joints[keep, np.argmax(weights[keep], axis=1)]
            part = dict(positions=positions[keep], joints=joints[keep], weights=weights[keep], names=names, ibm=ibm,
                        label=np.array([label[j] or "palm" for j in dominant]),
                        joint=np.array([names[j] for j in dominant]))
            self.parts.append(part)
            for digit in DIGITS[1:]:
                tips = part["joint"] == f"{digit}_03_{side}"
                knuckle = f"{digit}_01_{side}"
                if tips.any() and knuckle in names and digit not in self.open:
                    bind = np.linalg.inv(ibm[names.index(knuckle)])[:3, 3]
                    self.open[digit] = float(np.linalg.norm(part["positions"][tips] - bind, axis=1).max())

    def label(self, name):
        if name == f"hand_{self.side}":
            return "palm"
        match = re.fullmatch(rf"({'|'.join(DIGITS)})_0[123]_{self.side}", name)
        return match.group(1) if match else None

    def posed(self, nodes):
        points = [skin(p["positions"], p["joints"], p["weights"], p["names"], p["ibm"], nodes) for p in self.parts]
        return (np.concatenate(points), np.concatenate([p["label"] for p in self.parts]),
                np.concatenate([p["joint"] for p in self.parts]))

    def curl(self, nodes, points, joints):
        """0 for fingers as open as the bind pose, toward 1 as each tip closes on its knuckle."""
        values = []
        for digit, open_length in self.open.items():
            tips = joints == f"{digit}_03_{self.side}"
            knuckle = nodes[f"{digit}_01_{self.side}"]["t"]
            length = float(np.linalg.norm(points[tips] - np.asarray(knuckle), axis=1).max())
            values.append(np.clip(1.0 - length / open_length, 0.0, 1.0))
        return float(np.mean(values)) if values else 0.0


def quat_matrix(q):
    return world_matrix({"r": q, "s": [1.0, 1.0, 1.0], "t": [0.0, 0.0, 0.0]})[:3, :3]


def clearing_shift(surface, points):
    """The smallest world shift that takes the hand out of the weapon and keeps it touching."""
    best = None
    for direction in DIRECTIONS:
        for mm in SHIFTS_MM:
            if best and mm >= best[0]:
                break
            distance = surface.signed(points + direction * mm / 1000.0)[0] * 1000.0
            if distance.min() >= -1.0:
                if (distance <= TOUCH_MM).any():
                    best = (mm, direction)
                break
    return best


class Measurer:
    def __init__(self, suggest=False):
        self.models, self.hands = {}, {}
        self.suggest = suggest
        table = hc.profile_table()
        # Times of each hand's own keys on a weapon socket, per weapon and stroke.
        self.keys = {}
        for key, p in table.items():
            for stroke, timeline in (("release", "fire"), ("reload", "reload")):
                for role in ("primary", "support"):
                    for k in (p.get(timeline) or {}).get(role) or []:
                        if not k["at"].startswith("body."):
                            self.keys.setdefault((key.replace("-", "_"), stroke, role), set()).add(round(k["t"], 3))
        self.primary = {key.replace("-", "_"): ("l" if p.get("primary_hand") == "left" else "r")
                        for key, p in table.items()}

    def model(self, kind, asset):
        path = hc.ROOT / "assets" / kind / asset / "lod0.glb"
        if path not in self.models:
            self.models[path] = Glb(path)
        return self.models[path]

    def hand(self, body, side):
        if (body, side) not in self.hands:
            self.hands[(body, side)] = Hand(self.model("characters", body), side)
        return self.hands[(body, side)]

    def surface(self, asset, nodes):
        """The weapon as posed, without the parts the runtime hides."""
        verts, tris, base = [], [], 0
        for positions, joints, weights, indices, names, ibm in self.model("equipment", asset).skinned():
            gone = np.array([hidden(nodes[n]) for n in names])
            vanished = sum(weights[:, k] * gone[joints[:, k]] for k in range(joints.shape[1])) > 0.5
            verts.append(skin(positions, joints, weights, names, ibm, nodes))
            tris.append(indices[~vanished[indices].any(axis=1)] + base)
            base += len(positions)
        return hc.Surface(np.concatenate(verts), np.concatenate(tris))

    def frame(self, path):
        frame = json.loads(Path(path).read_text())["motion"]["pose"][0]
        runtime, nodes = frame["report"], frame["nodes"]
        asset = frame["weapon"]["asset"]
        _, stroke, t = sample_of(Path(path).name)
        self.at = (asset, stroke, round(t, 3), quat_matrix(frame["weapon"]["nodes"]["asset_root"]["r"]))
        surface = self.surface(asset, frame["weapon"]["nodes"])
        primary = self.primary.get(asset, "r")
        result = {"report": Path(path).name, "weapon": asset, "body_depth_m": runtime["weapon_depth_m"],
                  "placement_valid": runtime["placement_valid"], "hands": {}, "fail": []}
        if runtime["weapon_depth_m"] > BODY_LIMIT_M:
            result["fail"].append(f"weapon {runtime['weapon_depth_m'] * 1000:.0f} mm inside the body")
        for role in ("primary", "support"):
            side = primary if role == "primary" else ("l" if primary == "r" else "r")
            info = self.hand_on(role, side, frame["asset"], nodes, runtime, surface)
            result["fail"] += info.pop("fail")
            result["hands"][role] = info
        return result

    def hand_on(self, role, side, body, nodes, runtime, surface):
        hand = self.hand(body, side)
        points, labels, joints = hand.posed(nodes)
        mm = surface.signed(points)[0] * 1000.0
        nearest = {d: round(float(mm[labels == d].min()), 1) for d in ("palm",) + DIGITS if (labels == d).any()}
        touching = [d for d, v in nearest.items() if v <= TOUCH_MM]
        curl = hand.curl(nodes, points, joints)
        contact, phase = runtime[f"{role}_contact"], runtime[f"{role}_phase"]
        miss, strain = runtime[f"{role}_miss_m"], runtime[f"{role}_strain_rad"]
        depth = max(0.0, -float(mm.min()))
        palm = nodes.get(f"socket_palm_{side}")
        fail = []
        asset, stroke, t, rotation = self.at
        shift = None
        if self.suggest and depth > DEPTH_LIMIT_MM and t in self.keys.get((asset, stroke, role), ()):
            found = clearing_shift(surface, points)
            if found:
                local = rotation.T @ (found[1] * found[0] / 1000.0)
                shift = [round(float(v), 4) for v in local]
        if depth > DEPTH_LIMIT_MM:
            fail.append(f"{role} hand {depth:.1f} mm inside the weapon")
        if contact >= 0.5 and curl > CLOSED_CURL and not touching:
            fail.append(f"{role} hand closed in the air ({min(nearest.values()):.0f} mm off)")
        if phase in HOLDING and miss > MISS_LIMIT_M:
            fail.append(f"{role} palm {miss * 100:.1f} cm off its grip while {phase}")
        if strain > STRAIN_LIMIT_RAD:
            fail.append(f"{role} wrist {strain:.2f} rad past its range")
        return {"side": side, "phase": phase, "contact": round(contact, 2), "miss_m": round(miss, 3),
                "strain_rad": round(strain, 2), "max_depth_mm": round(depth, 2), "nearest_mm": nearest,
                "touching": touching, "curl": round(curl, 2), "fail": fail, "shift": shift,
                "palm": [round(float(v), 4) for v in palm["t"]] if palm else None}


def stroke_seconds():
    """Each weapon's (release, reload) duration in seconds from the authoritative content: the release
    runs for the cooldown less the reload, the reload for its own ticks (`locomotion/weapon.rs`)."""
    found = {}

    def walk(node):
        if isinstance(node, dict):
            if "reload_ticks" in node and "cooldown_ticks" in node and "id" in node:
                reload = node["reload_ticks"]
                found[node["id"].replace("-", "_")] = ((node["cooldown_ticks"] - reload) / TICKS_PER_SECOND,
                                                       reload / TICKS_PER_SECOND)
            for value in node.values():
                walk(value)
        elif isinstance(node, list):
            for value in node:
                walk(value)

    for path in (hc.ROOT / "content").rglob("*.json"):
        walk(json.loads(path.read_text()))
    return found


def sample_of(name):
    match = NAME.fullmatch(name)
    return (match.group(1), match.group(2), float(match.group(3))) if match else None


def jumps(results, seconds):
    """Palm speeds between close samples of one stroke, and palm steps across stroke boundaries."""
    by = {}
    for r in results:
        weapon, stroke, t = sample_of(r["report"])
        by.setdefault((weapon, stroke), []).append((t, r))
    findings = []

    def compare(weapon, label, a, b, role, duration=None):
        pa, pb = a["hands"][role]["palm"], b["hands"][role]["palm"]
        if pa is None or pb is None:
            return
        step = float(np.linalg.norm(np.subtract(pa, pb)))
        entry = {"weapon": weapon, "where": label, "role": role, "step_m": round(step, 3)}
        if duration is None and step > JUMP_LIMIT_M:
            entry["fail"] = f"{role} palm jumps {step * 100:.1f} cm at {label}"
        if duration:
            entry["speed_m_s"] = round(step / duration, 2)
            if step / duration > SPEED_LIMIT:
                entry["fail"] = f"{role} palm moves {step / duration:.1f} m/s at {label}"
        findings.append(entry)

    for weapon in sorted({w for w, _ in by}):
        strokes = {s: sorted(by.get((weapon, s), []), key=lambda item: item[0]) for s in ("aim", "release", "reload")}
        # A shot leaves the settled aim; a reload hands over to an aim that starts again from 0 s
        # (`WeaponLayers` restarts the aim clock), before a bow is drawn.
        settled = strokes["aim"][-1][1] if strokes["aim"] else None
        fresh = strokes["aim"][0][1] if strokes["aim"] else None

        def at(stroke, t):
            return next((r for u, r in strokes[stroke] if u == t), None)

        joins = [("aim -> release", settled, at("release", 0.0)),
                 ("release end -> reload", at("release", 1.0), at("reload", 0.0)),
                 ("reload end -> aim", at("reload", 1.0), fresh)]
        for role in ("primary", "support"):
            for label, a, b in joins:
                if a and b:
                    compare(weapon, label, a, b, role)
            for index, stroke in enumerate(("release", "reload")):
                length = seconds.get(weapon, (None, None))[index]
                for (ta, a), (tb, b) in zip(strokes[stroke], strokes[stroke][1:]):
                    if length and tb - ta <= CLOSE_SAMPLES:
                        compare(weapon, f"{stroke} {ta:g}->{tb:g}", a, b, role, (tb - ta) * length)
    return findings


def table(results, findings):
    lines = ["| frame | hand | phase | contact | miss cm | strain rad | depth mm | palm/T/I/M/R/P mm | curl | body mm | "
             "verdict |", "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |"]
    for r in results:
        for role, h in r["hands"].items():
            near = "/".join(str(h["nearest_mm"].get(k, "-")) for k in ("palm",) + DIGITS)
            own = [f for f in r["fail"] if f.startswith(role) or f.startswith("weapon")]
            lines.append(f"| {r['report'][:-5]} | {role} {h['side']} | {h['phase']} | {h['contact']} | "
                         f"{h['miss_m'] * 100:.1f} | {h['strain_rad']} | {h['max_depth_mm']} | {near} | {h['curl']} | "
                         f"{r['body_depth_m'] * 1000:.0f} | {'FAIL: ' + '; '.join(own) if own else 'pass'} |")
    lines += ["", "| weapon | hand | where | palm step cm | speed m/s | verdict |",
              "| --- | --- | --- | --- | --- | --- |"]
    fastest = {}
    for f in findings:
        if "speed_m_s" in f:
            key = (f["weapon"], f["role"], f["where"].split()[0])
            if key not in fastest or f["speed_m_s"] > fastest[key]["speed_m_s"]:
                fastest[key] = f
    for f in findings:
        boundary = "speed_m_s" not in f
        if boundary or f is fastest.get((f["weapon"], f["role"], f["where"].split()[0])):
            lines.append(f"| {f['weapon']} | {f['role']} | {f['where']} | {f['step_m'] * 100:.1f} | "
                         f"{f.get('speed_m_s', '-')} | {f.get('fail', 'pass')} |")
    return "\n".join(lines) + "\n"


def main():
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else sys.argv[1:]
    folder = Path(argv[0])

    def option(flag):
        return Path(argv[argv.index(flag) + 1]) if flag in argv else None

    reports = sorted(p for p in folder.glob("*.json") if sample_of(p.name))
    measurer = Measurer(suggest="--suggest" in argv)
    results = [measurer.frame(p) for p in reports]
    findings = jumps(results, stroke_seconds())
    failed = sum(bool(r["fail"]) for r in results)
    jumped = [f for f in findings if f.get("fail")]
    summary = {"frames": len(results), "failed_frames": failed, "jumps": len(jumped), "results": results,
               "continuity": findings}
    if option("--json"):
        option("--json").write_text(json.dumps(summary, indent=1))
    text = table(results, findings)
    if option("--table"):
        option("--table").write_text(text)
    for r in results:
        for f in r["fail"]:
            print(f"FAIL {r['report'][:-5]}: {f}")
    for f in jumped:
        print(f"FAIL {f['weapon']}: {f['fail']}")
    for r in results:
        for role, h in r["hands"].items():
            if h.get("shift"):
                print(f"SUGGEST {r['report'][:-5]} {role}: offset += {h['shift']} (asset frame, m)")
    print(f"contact validator V2: {len(results)} frames, {failed} failing, {len(jumped)} jumps")


if __name__ == "__main__":
    main()
