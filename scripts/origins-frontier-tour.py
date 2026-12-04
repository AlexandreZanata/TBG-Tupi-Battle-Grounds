#!/usr/bin/env python3
"""Walk the released protocol through every frontier gate and hunt the new region fauna on loopback."""

import argparse
import asyncio
import hashlib
import importlib.util
import json
import math
import time
from pathlib import Path
from urllib.parse import urlsplit

import websockets

spec = importlib.util.spec_from_file_location(
    "witness", Path(__file__).with_name("origins-aoi-witness.py")
)
witness = importlib.util.module_from_spec(spec)
spec.loader.exec_module(witness)
PREFIX = b"TBGO\x01\x0d"
STEP = 0x03
SHOOT = 0x06
SELECT_WEAPON = 0x07
SPECIES_ORDINAL = {
    "irritator": 22,
    "irritator-alpha": 23,
    "megatherium": 24,
    "megatherium-alpha": 25,
}


def integers(body, count):
    cursor = [0]
    return [witness.take(body, cursor) for _ in range(count)]


def position(row):
    return tuple((v >> 1) ^ -(v & 1) for v in row[3:5])


def center(rect):
    return tuple((rect[f"min_{d}_cm"] + rect[f"max_{d}_cm"]) // 2 for d in "xz")


def inside(point, rect):
    return all(
        rect[f"min_{d}_cm"] <= v <= rect[f"max_{d}_cm"] for d, v in zip("xz", point)
    )


class Session:
    def __init__(self, ws, report):
        self.ws = ws
        self.report = report
        self.sequence = 0
        self.region = 0
        self.direction = None
        self.receipts = {}
        self.tick = 0
        self.rows = {}
        self.vault = None

    async def sample(self):
        while True:
            raw = await asyncio.wait_for(self.ws.recv(), 6)
            if raw[:6] != PREFIX:
                raise ValueError("unexpected game protocol")
            message, body = raw[6], raw[8:]
            if message == 0x82:
                self.epoch, self.region, entity, generation, tick = integers(body, 5)
                self.own = (entity, generation)
                self.direction = None
                self.report["begins"].append(
                    {"region": self.region, "epoch": self.epoch, "tick": tick}
                )
            elif message == 0x8C:
                epoch, revision, count, carried = integers(body, 4)
                if epoch == self.epoch:
                    self.vault = revision, count, carried
            elif message == 0x83:
                header = integers(body, 8)
                if header[0] != self.epoch:
                    continue
                self.tick, self.rows = witness.view(body, 13)
                self.xp, self.ready = header[6], header[5]
                self.at = position(self.rows[self.own])
                return
            elif message == 0x84:
                seq, result = integers(body, 2)
                self.receipts[seq] = result
            elif message == 0x85:
                await self.ws.send(PREFIX + b"\x04\x00" + body)
            elif message == 0x86:
                raise RuntimeError(f"server protocol error {integers(body, 1)}")
            elif message == 0x87:
                epoch, region, phase = integers(body, 3)
                self.report["transfer_notices"].append(
                    {"epoch": epoch, "destination": region, "phase": phase}
                )

    async def send(self, kind, body):
        self.sequence += 1
        frame = (
            PREFIX
            + b"\x02\x00"
            + witness.varint(self.sequence)
            + witness.varint(self.epoch)
        )
        await self.ws.send(frame + bytes([kind]) + body)
        return self.sequence

    async def steer(self, dx, dz):
        direction = (dx, dz)
        if direction != self.direction:
            await self.send(STEP, bytes([dx & 255, dz & 255]))
            self.direction = direction

    async def go(self, target, destination=None):
        source = self.region
        start = self.tick
        async with asyncio.timeout(95):
            while True:
                dx, dz = (a - b for a, b in zip(target, self.at))
                if self.region != source:
                    if self.region != destination:
                        raise AssertionError(
                            f"unexpected passage from {source} to {self.region}"
                        )
                    await self.steer(0, 0)
                    return
                if math.hypot(dx, dz) < 45 and destination is None:
                    await self.steer(0, 0)
                    await self.sample()
                    return
                await self.steer(
                    *(0 if abs(v) < 16 else 1 if v > 0 else -1 for v in (dx, dz))
                )
                await self.sample()
                if self.tick % 150 == 0 and self.tick != start:
                    print(
                        f"movement region={self.region} position={self.at} target={target}",
                        flush=True,
                    )

    async def passage(self, regions, destination):
        region = regions[self.region]
        src = self.region
        entry = next(
            p
            for p in region["passages"]
            if p["destination_region"] == regions[destination]["id"]
        )
        gate = center(entry["trigger"])
        await self.go(gate, destination)
        arrival_pad = next(
            p
            for p in regions[destination]["spawn_pads"]
            if p["id"] == entry["destination_pad"]
        )
        if not inside(self.at, arrival_pad["bounds"]):
            raise AssertionError(f"arrival outside {arrival_pad['id']} at {self.at}")
        if not any(
            e["phase"] == 1
            and e["destination"] == destination
            and e["epoch"] == self.epoch - 1
            for e in self.report["transfer_notices"]
        ):
            raise AssertionError("missing source-epoch pending notice")
        self.report["passages"].append(
            {
                "source": src,
                "destination": destination,
                "trigger": gate,
                "pad": arrival_pad["id"],
                "arrival": self.at,
                "tick": self.tick,
                "epoch": self.epoch,
            }
        )
        print(
            f"passage {src}->{destination}, pad={arrival_pad['id']}, arrival={self.at}",
            flush=True,
        )

    async def fit_hunting_weapon(self, capital):
        vault = next(place for place in capital["map_places"] if place["id"] == "outpost-vault")
        await self.go((vault["x_cm"], vault["z_cm"]))
        for _ in range(4):
            if self.vault is None:
                payload = bytes((0, 0))
            else:
                revision, count, carried = self.vault
                if carried & (1 << 5):
                    return
                operation, ordinal = (2, 5)
                if count == 2:
                    operation, ordinal = (1, (carried & -carried).bit_length() - 1)
                payload = witness.varint(revision) + bytes((operation, ordinal))
            seq = await self.send(0x0C, payload)
            while seq not in self.receipts:
                await self.sample()
            if self.receipts[seq] != 0:
                raise AssertionError("outpost vault transfer rejected")
        raise AssertionError("hunting weapon unavailable")

    async def hunt(self, definition, family):
        territory = next(
            t
            for t in definition["territories"]
            if t["residents"][0]["species"] == family
        )
        home = center(
            next(
                p["bounds"]
                for p in definition["spawn_pads"]
                if p["id"] == territory["home_pad"]
            )
        )
        form = next(s for s in definition["species"] if s["id"] == family)
        # Both firing positions face into the habitat from outside its pursuit boundary.
        sign = 1 if home[1] > 0 else -1
        await self.go((home[0], 0))
        await self.go((home[0], home[1] - sign * 1340))
        select = await self.send(SELECT_WEAPON, b"\x05")
        while select not in self.receipts:
            await self.sample()
        if self.receipts[select] != 0:
            raise AssertionError("equipment change rejected")
        for species in (form, form["elite"]):
            await self.hunt_form(species, home)

    async def hunt_form(self, form, home):
        last_send = -100
        notices = []
        record = {
            "region": self.region,
            "species": form["id"],
            "max_hp": form["max_hp"],
            "expected_xp": form["experience"],
            "start_xp": self.xp,
            "damage": [],
        }
        self.report["hunts"].append(record)
        target = None
        end = time.monotonic() + 175
        while time.monotonic() < end:
            await self.sample()
            if target is None:
                candidates = [
                    (math.dist(self.at, position(row)), k, row)
                    for k, row in self.rows.items()
                    if row[7] == form["max_hp"]
                    and row[8] == 1
                    and math.dist(position(row), home) <= 2200
                ]
                if not candidates:
                    continue
                _, target, row = min(candidates)
                record.update(
                    entity=list(target),
                    ordinal=row[2],
                    spawn_cm=position(row),
                    initial_hp=row[6],
                )
                if row[2] != SPECIES_ORDINAL[form["id"]]:
                    raise AssertionError(
                        f"unexpected ordinal {row[2]} for {form['id']}"
                    )
            row = self.rows.get(target)
            if not row:
                raise AssertionError(
                    f"target disappeared before observed defeat {target}"
                )
            hp = row[6]
            if not record["damage"] or record["damage"][-1]["hp"] != hp:
                print(
                    f"{form['id']} hp={hp}, xp={self.xp}, at={self.at}, target={position(row)}",
                    flush=True,
                )
                record["damage"].append({"tick": self.tick, "hp": hp, "life": row[8]})
            if row[8] == 3 and hp == 0:
                if self.xp != record["start_xp"] + form["experience"]:
                    raise AssertionError(
                        f"wrong XP after {form['id']} defeat {self.xp}"
                    )
                record.update(
                    kill_tick=self.tick,
                    end_xp=self.xp,
                    accepted_shots=sum(self.receipts.get(n) == 0 for n in notices),
                )
                if not record["accepted_shots"]:
                    raise AssertionError("no matching accepted shot")
                return
            if self.rows[self.own][6] == 0:
                raise RuntimeError(f"hunter defeated at {self.at}, target hp={hp}")
            if self.tick >= max(self.ready, last_send + 8):
                seq = await self.send(
                    SHOOT, witness.varint(target[0]) + witness.varint(target[1])
                )
                notices.append(seq)
                last_send = self.tick
        raise TimeoutError(
            f"hunt {form['id']} at {self.at}, target={target}, samples={record['damage'][-2:]}, outcomes={sorted({self.receipts.get(n, -1) for n in notices})}"
        )


async def run(args, report):
    regions = {
        r["online_id"]: r
        for p in (args.content / "regions").glob("*.json")
        if (r := json.loads(p.read_text())).get("online_id")
    }
    if set(regions) != {1, 2, 3, 4}:
        raise AssertionError("expected four online sectors")
    package = (args.content / "catalog.json").read_bytes()
    report.update(
        catalog_sha256=hashlib.sha256(package).hexdigest(),
        wire="1.13",
        ordered_sector_ids=[regions[k]["id"] for k in sorted(regions)],
    )
    async with websockets.connect(
        args.endpoint, ping_interval=None, max_size=9216
    ) as ws:
        game = Session(ws, report)
        await ws.send(
            PREFIX
            + b"\x01\x00"
            + hashlib.sha256(package).digest()
            + bytes.fromhex(args.key.read_text().strip())
        )
        await game.sample()
        if game.region != 1:
            raise AssertionError("fixture character did not begin in Explorer Outpost")
        if not args.passages_only:
            await game.fit_hunting_weapon(regions[1])
        for dest in (2, 3, 4, 3, 2, 1):
            # Return from a hunt along the clear central lane before walking to the gate.
            if game.region in (3, 4):
                await game.go((game.at[0], 0))
            await game.passage(regions, dest)
            if (
                dest in (3, 4)
                and len(report["passages"]) <= 3
                and not args.passages_only
            ):
                await game.hunt(
                    regions[dest], "irritator" if dest == 3 else "megatherium"
                )
        if [e["region"] for e in report["begins"]] != [1, 2, 3, 4, 3, 2, 1]:
            raise AssertionError("unexpected sequence of region epochs")
        if (
            not args.passages_only
            and len({h["ordinal"] for h in report["hunts"] if h.get("kill_tick")}) != 4
        ):
            raise AssertionError("missing a distinct defeated regular or alpha")
    report["passed"] = True


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("endpoint")
    p.add_argument("content", type=Path)
    p.add_argument("key", type=Path)
    p.add_argument("report", type=Path)
    p.add_argument("--passages-only", action="store_true")
    args = p.parse_args()
    if urlsplit(args.endpoint).hostname not in {"127.0.0.1", "localhost", "::1"}:
        p.error("supply a disposable loopback fixture")
    report = {
        "passed": False,
        "begins": [],
        "transfer_notices": [],
        "passages": [],
        "hunts": [],
    }
    try:
        asyncio.run(run(args, report))
    except Exception as error:
        report["failure"] = f"{type(error).__name__}: {error}"
        raise
    finally:
        args.report.write_text(json.dumps(report, indent=2) + "\n")


if __name__ == "__main__":
    main()
