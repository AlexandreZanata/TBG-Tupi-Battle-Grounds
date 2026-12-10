#!/usr/bin/env python3
"""Derive the Creature Lab expansion bodies (ADR-0071) from the published models.

Input: the extents report of `tools/assets/previews/body_extents.py` and the capsules that
`tools/assets/previews/fit_body_capsules.py` fitted to it. Output:
`tools/world/creature_expansion_bodies.json`, which `generate_creature_expansion.py` reads.

Per species, all in centimetres and all proposed until a playtest reviews them:

- `capsules`: the fitted contact capsules (ADR-0044), with radii raised to the 5 cm minimum
  and the axis clamped to the validator's reach limit;
- `body_half_width_cm`: the widest capsule radius;
- `body_half_length_cm`: half the model's length along its facing, at most 500;
- `footprint_half_extent_cm`: the larger of 1.5 body half widths and 12 % of the model's
  length, between 20 and 200. Existing species sit around 1.5 half widths; the length term
  keeps slender long-tailed bodies from walking through trunks.

Run: python3 tools/world/creature_expansion_bodies.py mesh_extents.json capsules.json
"""

import json
import sys
from pathlib import Path

OUT = Path(__file__).resolve().parent / "creature_expansion_bodies.json"
MIN_RADIUS_CM, MAX_REACH_CM = 5, 1000
MAX_HALF_LENGTH_CM = 500
FOOTPRINT_CM = (20, 200)


def capsule(piece):
    radius = max(MIN_RADIUS_CM, piece["radius_cm"])
    low = max(piece["from_cm"], radius - MAX_REACH_CM)
    high = min(piece["to_cm"], MAX_REACH_CM - radius)
    return {"radius_cm": radius, "from_cm": min(low, high), "to_cm": high}


def derive(extents, capsules):
    body = [capsule(piece) for piece in capsules]
    length = extents["full"]["front_z_cm"] + extents["full"]["back_z_cm"]
    half_width = max(piece["radius_cm"] for piece in body)
    footprint = max(1.5 * half_width, 0.12 * length)
    return {
        "footprint_half_extent_cm": int(min(FOOTPRINT_CM[1], max(FOOTPRINT_CM[0], round(footprint)))),
        "body_half_length_cm": int(min(MAX_HALF_LENGTH_CM, max(half_width, round(length / 2)))),
        "body_half_width_cm": half_width,
        "capsules": body,
    }


def main():
    extents = json.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))
    capsules = json.loads(Path(sys.argv[2]).read_text(encoding="utf-8"))
    out = Path(sys.argv[3]) if len(sys.argv) > 3 else OUT
    bodies = {key: derive(extents[key], capsules[key]) for key in sorted(capsules)}
    out.write_text(json.dumps(bodies, indent=2) + "\n", encoding="utf-8")
    for key, body in bodies.items():
        print(f"{key:20} footprint {body['footprint_half_extent_cm']:3} half length {body['body_half_length_cm']:3} "
              f"half width {body['body_half_width_cm']:3} capsules {len(body['capsules'])}")


if __name__ == "__main__":
    main()
