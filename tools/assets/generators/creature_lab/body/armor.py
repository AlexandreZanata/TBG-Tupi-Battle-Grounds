"""Creature Lab armor: glyptodont domes, head shields, tail rings and maces, shell horns, spines and osteoderms."""

import numpy as np

from generators.paleo.flesh import UP, X, _unit, blob, cone

from .core import BACK, tup


class Armor:
    """Armor features of `LabBody`."""

    def carapace(self):
        """Rigid dome of fused osteoderms cut flat at its rim; the body hangs below it."""
        config = self.spec["carapace"]
        sk = self.sk
        mid = sk.hip + (sk.shoulder - sk.hip) * config.get("along", 0.5)
        rim = float(sk.hip[2] - config["rim_drop"])
        bones = ("spine_01", "spine_02", "pelvis")
        half_w, half_l, height = config["width"] * 0.5, config["length"] * 0.5, config["height"]
        center = np.array((0.0, mid[1], rim))
        self.add(blob(center, (half_w, half_l, height), bones, cover="shell", k=0.03,
                      tags={"clip_below": rim, "carapace": True}))
        peak = config.get("peak")
        if peak:
            # A second, shorter dome shifts the summit (Doedicurus' forward hump).
            self.add(blob(center - BACK * half_l * peak["forward"], (half_w * peak["width"], half_l * peak["length"],
                                                                    height * peak["height"]), bones, cover="shell",
                          k=0.08, tags={"clip_below": rim, "carapace": True}))
        lip = config.get("lip", 0.05)
        self.add(blob(center + UP * height * lip * 0.4, (half_w * 1.025, half_l * 1.02, height * lip), bones,
                      cover="shell", k=0.02, tags={"clip_below": rim - height * lip * 0.5, "carapace": True}))

    def head_shield(self):
        """Cephalic cap of fused osteoderms on the skull roof."""
        config = self.spec["head_shield"]
        sk, h = self.sk, self.spec["head"]
        along, up = self.head_frame()
        length, depth, width = h["length"], h["depth"], h["width"]
        center = sk.skull_base + along * length * config.get("forward", 0.36) + up * depth * config.get("up", 0.40)
        self.add(blob(center, (width * config.get("width", 0.46), length * config.get("length", 0.34),
                               depth * config.get("thick", 0.14)), ("head",), axis=tup(along), cover="scute",
                      k=depth * 0.05, tags={"carapace": True}))

    def _tail_stations(self, start, stop, count):
        points = self.sk.tail
        lengths = np.cumsum([0.0] + [float(np.linalg.norm(b - a)) for a, b in zip(points, points[1:])])
        for share in np.linspace(start, stop, count):
            station = share * lengths[-1]
            index = min(max(int(np.searchsorted(lengths, station)) - 1, 0), len(points) - 2)
            t = (station - lengths[index]) / max(lengths[index + 1] - lengths[index], 1e-9)
            center = points[index] + (points[index + 1] - points[index]) * t
            yield share, center, _unit(points[index + 1] - points[index]), f"tail_{index + 1:02d}"

    def tail_rings(self):
        """Armored tail: bony rings, optionally studded with conical tubercles."""
        config = self.spec["tail_rings"]
        aspect = self.g.get("tail_aspect", (1.0, 1.0))
        for order, (share, center, along, bone) in enumerate(
                self._tail_stations(config.get("start", 0.06), config.get("stop", 0.94), config["count"])):
            radius = self.tail_radius(share)
            swell = radius * config.get("swell", 1.22)
            self.add(blob(center, (swell * aspect[1], radius * config.get("band", 0.55), swell * aspect[0]), (bone,),
                          axis=tup(along), cover="scute", k=radius * 0.18, tags={"carapace": True}))
            studs = config.get("studs", 0)
            for stud in range(studs):
                angle = np.radians(-70.0 + 140.0 * (stud + 0.5 * (order % 2)) / max(studs - 1 + 0.5 * (order % 2), 1))
                outward = np.array((np.sin(angle), 0.0, np.cos(angle)))
                at = center + outward * swell * 0.9
                size = radius * config.get("stud_size", 0.36)
                self.add(cone(at, at + outward * size * 1.5, size, size * 0.25, (bone,), cover="scute",
                              k=size * 0.3))

    def tail_club(self):
        """Doedicurus mace: the tail's end tube swells, flattened, and carries horn spikes."""
        config = self.spec["club"]
        points = self.sk.tail
        tip, before = points[-1], points[-2]
        along = _unit(tip - before)
        bone = f"tail_{len(points) - 1:02d}"
        radius = config["radius"]
        start = tip - along * radius * config.get("length", 3.0)
        end = tip + along * radius * 0.4
        self.add(cone(start, end, radius * 0.50, radius, (bone,), aspect=(0.78, 1.12), cover="scute",
                      k=radius * 0.35, tags={"carapace": True}))
        spike = radius * config.get("spike", 1.0)
        for share, spread, lift in config.get("spikes", ((0.55, 1.0, 0.15), (0.80, 1.0, -0.10), (1.0, 0.75, 0.35))):
            at = start + (end - start) * share
            for side in (1.0, -1.0):
                direction = _unit(X * side * spread + UP * lift + along * 0.25)
                self.add(cone(at + direction * radius * 0.55, at + direction * (radius * 0.9 + spike),
                              spike * 0.34, spike * 0.07, (bone,), cover="keratin", k=spike * 0.12,
                              tags={"claw": True}))
        for lift in (0.9, -0.5):
            direction = _unit(UP * lift + along * 0.35)
            at = start + (end - start) * 0.78
            self.add(cone(at + direction * radius * 0.5, at + direction * (radius * 0.8 + spike * 0.8),
                          spike * 0.30, spike * 0.07, (bone,), cover="keratin", k=spike * 0.12,
                          tags={"claw": True}))

    def shell_horns(self):
        """Paired horns on the front carapace margin (male Stupendemys)."""
        config = self.spec["shell_horns"]
        shell = self.spec["shell"]
        sk = self.sk
        mid = sk.hip + (sk.shoulder - sk.hip) * 0.5
        front = mid[1] - shell["length"] * 0.5
        base_z = mid[2] - self.g["hip"][2] * 0.2
        size = config["length"]
        for sign in (1.0, -1.0):
            base = np.array((sign * shell["width"] * config.get("spread", 0.20), front + shell["length"] * 0.07,
                             base_z + shell["height"] * 0.10))
            direction = _unit(-BACK + X * sign * 0.45 + UP * 0.10)
            self.add(cone(base, base + direction * size, size * 0.30, size * 0.08,
                          ("spine_02", "spine_01"), cover="shell", k=size * 0.25))

    def dorsal_spines(self):
        """Neural spines along neck and back: paired, swept back, wide based (Amargasaurus)."""
        config = self.spec["spines"]
        # The production path starts mid-neck; the lab spines run from just behind the skull.
        path = [(self.sk.neck[2], ("neck_02", "head"))] + self.spine_path(config.get("tail_share", 0.15))
        points = np.array([point for point, _ in path])
        lengths = np.cumsum([0.0] + [float(np.linalg.norm(b - a)) for a, b in zip(points, points[1:])])
        total = lengths[-1]
        neck_end = lengths[2]
        stations = np.arange(neck_end * config.get("skull_gap", 0.14), total, config["spacing"])
        sweep = np.radians(config.get("sweep", 24.0))
        for station in stations:
            index = min(max(int(np.searchsorted(lengths, station)) - 1, 0), len(points) - 2)
            t = (station - lengths[index]) / max(lengths[index + 1] - lengths[index], 1e-9)
            center = points[index] + (points[index + 1] - points[index]) * t
            on_neck = station <= neck_end
            if on_neck:
                # Tallest in the middle of the neck, shorter toward the skull and the shoulder.
                shape = np.sin(np.pi * np.clip(station / neck_end, 0.0, 1.0)) ** 0.6
                height = config["height"] * (0.45 + 0.55 * shape)
            else:
                height = config.get("back_height", config["height"] * 0.35) \
                    * (1.0 - 0.6 * (station - neck_end) / max(total - neck_end, 1e-9))
            paired = config.get("pairs") and on_neck
            gap = config.get("gap", 0.16) * config["height"]
            for off in ((-gap, gap) if paired else (0.0,)):
                at = self.surface(center + X * off * 0.5, UP)
                direction = _unit(UP * np.cos(sweep) + BACK * np.sin(sweep) + X * off / config["height"] * 0.5)
                radius = height * config.get("base", 0.17) + self.length * 0.004
                self.add(cone(at - direction * radius * 0.9, at + direction * height, radius, radius * 0.22,
                              path[index][1], aspect=(1.0, 0.62), cover="scute", k=radius * 0.35,
                              tags={"horn_sheath": True}))

    def scatter_osteoderms(self):
        """Large oval osteoderms set irregularly in the hide of back and flanks (Saltasaurus)."""
        config = self.spec["scatter"]
        sk = self.sk
        rng = np.random.default_rng(config.get("seed", 7))
        rows = config["rows"]
        count = config["count"]
        for row, (spread, radius) in enumerate(rows):
            for order in range(count):
                t = (order + 0.5 + rng.uniform(-0.30, 0.30)) / count
                # From the shoulder, over the hips and down the tail base.
                span = sk.shoulder + (sk.hip - sk.shoulder) * (t * (1.0 + config.get("tail_reach", 0.35)))
                bones = ("spine_02", "spine_01") if t < 0.45 else ("spine_01", "pelvis")
                if t * (1.0 + config.get("tail_reach", 0.35)) > 1.0:
                    over = t * (1.0 + config.get("tail_reach", 0.35)) - 1.0
                    span = sk.hip + (sk.tail[1] - sk.hip) * min(over / max(config.get("tail_reach", 0.35), 1e-6), 1.0) * 1.6
                    bones = ("pelvis", "tail_01")
                angle = np.radians(78.0 * spread + rng.uniform(-7.0, 7.0))
                size = radius * rng.uniform(0.78, 1.18)
                for sign in (1.0, -1.0):
                    outward = np.array((sign * np.sin(angle), 0.0, np.cos(angle)))
                    at = self.surface(span - UP * self.g["chest"][2] * 0.25, outward)
                    self.add(blob(at - outward * size * 0.25, (size, size * 1.25, size * 0.62), bones,
                                  axis=(0.0, -1.0, 0.0), up=tup(outward), cover="scute", k=size * 0.45))
