"""Measure a pinned remote player only on confirmed steady-motion segments."""

import itertools
import math
import statistics


IDENTIFIERS = frozenset(("p_id", "p_gen", "p_epoch", "p_cut", "p_latest_ms"))


def _identity(row):
    if not row.get("p_id") or not row.get("p_gen") or row.get("p_play_ms") is None:
        return None
    return tuple(row[key] for key in ("p_id", "p_gen", "p_epoch", "p_cut"))


def _authority(rows):
    # Repeated frames can show the same snapshot. The expected speed follows server
    # timestamps, independent of that snapshot's delivery or presentation frame time.
    observed = None
    for row in rows:
        tick = row["p_latest_ms"]
        if tick is None or tick == observed:
            continue
        x, z = row["p_auth_x"], row["p_auth_z"]
        if x is None or z is None:
            continue
        observed = tick
        yield tick, x, z


def _lanes(rows):
    lane = None
    for before, after in itertools.pairwise(_authority(rows)):
        t, x, z = before
        end, x2, z2 = after
        dt = end - t
        if 0 < dt <= 200:
            speed = ((x2 - x) * 1000 / dt, (z2 - z) * 1000 / dt)
        else:
            speed = (0.0, 0.0)
        moving = math.hypot(*speed) >= 50.0
        if lane and moving and math.dist(speed, lane[2]) <= max(6.0, 0.06 * math.hypot(*lane[2])):
            lane = (lane[0], end, lane[2])
        else:
            if lane and lane[1] - lane[0] >= 1000:
                yield lane
            lane = (t, end, speed) if moving else None
    if lane and lane[1] - lane[0] >= 1000:
        yield lane


def summarize_player_motion(rows):
    if not rows or "p_id" not in rows[0]:
        return None
    result = {"status": "no_visible_player", "visible_frames": 0, "qualified_frames": 0}
    ratios, holds, clock_holds, seconds, windows = [], 0, 0, 0.0, 0
    for identity, group in itertools.groupby(rows, key=_identity):
        if identity is None:
            continue
        active = list(group)
        result["visible_frames"] += len(active)
        lanes = list(_lanes(active))
        windows += len(lanes)
        index = 0
        for before, after in itertools.pairwise(active):
            t, end = before["p_play_ms"], after["p_play_ms"]
            while index < len(lanes) and lanes[index][1] - 200 < end:
                index += 1
            if index >= len(lanes):
                break
            # Stay inside the stable portion of the authoritative path. Keep frames where
            # the playhead or drawn position holds still, since they are what we want to see.
            first, last, velocity = lanes[index]
            if not first + 200 <= t <= end <= last - 200:
                continue
            dt = after["dt_ms"] / 1000.0
            if dt <= 0.0:
                continue
            dx = after["p_draw_x"] - before["p_draw_x"]
            dz = after["p_draw_z"] - before["p_draw_z"]
            ratio = (dx * velocity[0] + dz * velocity[1]) / (math.hypot(*velocity)**2 * dt)
            ratios.append(ratio)
            holds += math.hypot(dx, dz) <= 0.02
            clock_holds += end - t <= 0.001
            seconds += dt

    if result["visible_frames"]:
        result["status"] = "no_qualified_steady_motion" if len(ratios) < 50 else "measured"
    result.update(windows=windows, qualified_frames=len(ratios), qualified_seconds=round(seconds, 2))
    if result["status"] == "measured":
        result.update(
            median_presented_speed_pct=round(100 * statistics.median(ratios), 1),
            speed_variation_pct=round(100 * statistics.pstdev(ratios), 1),
            under_half_speed_frames=sum(ratio < 0.5 for ratio in ratios),
            over_one_and_half_speed_frames=sum(ratio > 1.5 for ratio in ratios),
            rendered_holds=holds,
            playback_holds=clock_holds,
        )
    return result
