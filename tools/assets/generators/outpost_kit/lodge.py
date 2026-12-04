"""Explorer Lodge: the centerpiece frontier cabin of Explorer Outpost.

Authoring space is Blender's (+Z up, front veranda facing -Y -> glTF +Z South
toward the game camera). Footprint ~7.8 m wide x 6.2 m deep x 4.6 m tall, built
from modular closed-shell elements:
  - Fitted river-stone foundation plinth & veranda piers
  - Rustic timber-frame walls, corner logs, diagonal braces & gable framing
  - Open front veranda deck, timber steps, hand-hewn pillars & balustrades
  - Visible plank door with forged iron strap hinges, ring handle & shutters
  - Layered overhanging thatch roof with exposed lashed rafters & ridge poles
  - Leather awning tarp, braided hemp rope lashings, hanging carved signboard,
    porch supply crates and barrel
"""

import random
from math import atan2, cos, radians, sin

from mathutils import Euler, Vector

from .builder import OutpostBuilder
from . import city_fittings


def _stone_foundation(b, rng):
    """Fitted river-stone masonry plinth under cabin + corner piers under veranda."""
    # Solid mortar-stone plinth core under cabin (sunk 6 cm into terrain).
    b.box((0.0, 0.75, 0.22), (6.50, 3.85, 0.56), "stone")
    # Individual projecting river-stone blocks wrapping cabin foundation perimeter.
    # Front cabin wall face (under porch deck).
    for i in range(9):
        x = -3.05 + i * 0.76
        b.stone_block((x, -1.20, 0.23), (0.72, 0.36, 0.54), rng)
    # Back cabin wall.
    for i in range(9):
        x = -3.05 + i * 0.76
        b.stone_block((x, 2.70, 0.24), (0.74, 0.38, 0.56), rng)
    # Left and right cabin side walls.
    for side in (-1.0, 1.0):
        for j in range(5):
            y = -0.80 + j * 0.80
            b.stone_block((side * 3.30, y, 0.24), (0.38, 0.74, 0.56), rng)
    # Four stone footing piers supporting the open front veranda posts.
    for x in (-3.25, -1.15, 1.15, 3.25):
        b.stone_block((x, -2.75, 0.21), (0.58, 0.58, 0.54), rng)
    # Low stone hearth chimney base on the east (+X) side wall.
    b.box((3.56, 0.85, 1.35), (0.68, 1.05, 2.82), "stone")
    b.box((3.56, 0.85, 3.40), (0.52, 0.78, 1.48), "stone", taper_top=0.86)
    b.box((3.56, 0.85, 4.18), (0.64, 0.90, 0.16), "stone")


def _cabin_body(b, rng):
    """Timber-plank walls, corner log framing, gable triangles, door & shuttered windows."""
    # Main horizontal plank cabin volume.
    b.box((0.0, 0.75, 1.62), (6.36, 3.72, 2.28), "planks")
    # Heavy vertical timber corner & mid-span log posts.
    post_coords = [
        (-3.20, -1.12), (-1.15, -1.12), (1.15, -1.12), (3.20, -1.12),
        (-3.20, 2.62), (0.0, 2.62), (3.20, 2.62),
        (-3.20, 0.75), (3.20, 0.75),
    ]
    for px, py in post_coords:
        b.post((px, py, 0.44), (px, py, 2.82), 0.135, 0.125, "timber", sides=8, segments=2, crook=0.015, rng=rng)
    # Horizontal wall-plate beams along top and sill beams along bottom.
    for z in (0.52, 2.74):
        b.box((0.0, -1.12, z), (6.65, 0.22, 0.20), "timber")
        b.box((0.0, 2.62, z), (6.65, 0.22, 0.20), "timber")
        for side in (-1.0, 1.0):
            b.box((side * 3.20, 0.75, z), (0.22, 3.92, 0.20), "timber")
    # Flush triangular gable wall closing left (-X) and right (+X) ends cleanly
    # from the cabin wall-plate right up into the roof ridge peak (zero stair gaps).
    b.prism_x([(-1.12, 2.70), (2.62, 2.70), (0.25, 4.48)], -3.14, 3.14, "planks")
    # Exposed timber collar tie-beams and king posts on both gable facades.
    for side in (-1.0, 1.0):
        b.box((side * 3.18, 0.62, 3.44), (0.16, 2.38, 0.16), "timber")
        b.post((side * 3.18, 0.25, 2.74), (side * 3.18, 0.25, 4.44), 0.095, 0.090, "timber", sides=6)
        # Diagonal gable verge beams hugging the roof pitch.
        b.post((side * 3.18, -1.16, 2.70), (side * 3.18, 0.25, 4.46), 0.085, 0.082, "timber", sides=6)
        b.post((side * 3.18, 2.66, 2.70), (side * 3.18, 0.25, 4.46), 0.085, 0.082, "timber", sides=6)

    # Visible front entrance door (facing -Y toward the plaza & camera).
    door_y = -1.14
    # Thick timber doorway jambs & lintel.
    b.box((-0.62, door_y - 0.04, 1.48), (0.16, 0.20, 1.98), "timber")
    b.box((0.62, door_y - 0.04, 1.48), (0.16, 0.20, 1.98), "timber")
    b.box((0.0, door_y - 0.04, 2.46), (1.46, 0.24, 0.18), "timber")
    # Door recessed plank slab + horizontal ledges + diagonal Z-brace.
    b.box((0.0, door_y - 0.01, 1.44), (1.10, 0.10, 1.88), "planks")
    b.box((0.0, door_y - 0.07, 2.05), (1.02, 0.07, 0.12), "timber")
    b.box((0.0, door_y - 0.07, 0.86), (1.02, 0.07, 0.12), "timber")
    b.post((-0.44, door_y - 0.08, 0.92), (0.44, door_y - 0.08, 2.00), 0.055, 0.055, "timber", sides=6)
    # Forged iron strap hinges + iron ring handle.
    for z_hinge in (1.96, 0.96):
        b.box((-0.34, door_y - 0.10, z_hinge), (0.44, 0.04, 0.07), "iron")
    b.box((0.40, door_y - 0.11, 1.42), (0.11, 0.05, 0.14), "iron")
    b.rope_wrap((0.40, door_y - 0.14, 1.38), (0.0, 1.0, 0.0), 0.065, 0.02, 1, 0.016, region="iron")

    # Two front shuttered windows flanking the door.
    for wx in (-2.18, 2.18):
        b.box((wx, door_y - 0.03, 1.66), (0.98, 0.14, 0.92), "timber")
        b.box((wx, door_y - 0.01, 1.66), (0.76, 0.10, 0.72), "iron")  # Dark interior glass backing.
        b.box((wx, door_y - 0.09, 1.18), (1.12, 0.22, 0.10), "timber")  # Window sill.
        # Cross mullions.
        b.box((wx, door_y - 0.07, 1.66), (0.06, 0.06, 0.74), "timber")
        b.box((wx, door_y - 0.07, 1.66), (0.78, 0.06, 0.06), "timber")
        # Open timber shutters propped outward at 28 deg.
        for side in (-1.0, 1.0):
            ang = radians(side * 28.0)
            b.box((wx + side * 0.56, door_y - 0.14, 1.66), (0.38, 0.07, 0.78), "planks",
                  rot=Euler((0.0, 0.0, ang), "XYZ"))
    # West flank (-X) shuttered window for rich side silhouettes.
    b.box((-3.22, 0.75, 1.68), (0.16, 1.02, 0.92), "timber")
    b.box((-3.24, 0.75, 1.68), (0.10, 0.78, 0.72), "iron")
    b.box((-3.28, 0.75, 1.20), (0.24, 1.14, 0.10), "timber")


def _veranda(b, rng):
    """Open front veranda deck, entry stairs, lashed posts, railings & leather awning."""
    # Veranda plank deck (Y: -2.85..-1.12, raised to Z=0.48 m).
    b.box((0.0, -1.98, 0.44), (6.68, 1.78, 0.14), "planks")
    # Under-deck fascia rim beam.
    b.box((0.0, -2.82, 0.36), (6.74, 0.18, 0.18), "timber")
    # Wide wooden front entry steps leading from plaza ground (Z=0) onto veranda.
    b.box((0.0, -3.02, 0.28), (2.22, 0.38, 0.14), "planks")
    b.box((0.0, -3.32, 0.12), (2.28, 0.38, 0.18), "planks")
    for sx in (-1.06, 1.06):
        b.box((sx, -3.14, 0.22), (0.16, 0.76, 0.44), "timber")

    # Four hand-hewn front veranda posts + rope lashings + diagonal knee braces.
    post_xs = (-3.22, -1.15, 1.15, 3.22)
    for px in post_xs:
        b.post((px, -2.74, 0.44), (px, -2.74, 2.74), 0.125, 0.115, "timber", sides=8, segments=3, crook=0.02, rng=rng)
        # Rope lashing collars near top and base of each veranda pillar.
        b.rope_wrap((px, -2.74, 2.52), (0.0, 0.0, 1.0), 0.132, 0.16, 3, 0.022)
        b.rope_wrap((px, -2.74, 0.62), (0.0, 0.0, 1.0), 0.138, 0.10, 2, 0.020)
    # Front veranda header beam & side tie-beams.
    b.box((0.0, -2.74, 2.68), (6.80, 0.22, 0.22), "timber")
    for side in (-1.0, 1.0):
        b.box((side * 3.22, -1.92, 2.68), (0.20, 1.78, 0.20), "timber")
    # Diagonal knee braces stiffening header joints.
    for px, dx in ((-3.22, 0.56), (-1.15, -0.52), (1.15, 0.52), (3.22, -0.56)):
        b.post((px, -2.74, 2.12), (px + dx, -2.74, 2.64), 0.062, 0.058, "timber", sides=6)

    # Rustic veranda split-rail balustrades on left & right wings (center open for entry).
    for x0, x1 in ((-3.18, -1.18), (1.18, 3.18)):
        cx = (x0 + x1) * 0.5
        span = abs(x1 - x0)
        b.box((cx, -2.74, 1.24), (span, 0.12, 0.10), "timber")  # Top handrail.
        b.box((cx, -2.74, 0.72), (span, 0.09, 0.08), "timber")  # Bottom rail.
        for bal_x in (x0 + span * 0.25, cx, x0 + span * 0.75):
            b.post((bal_x, -2.74, 0.50), (bal_x, -2.74, 1.22), 0.042, 0.040, "timber", sides=6)
    # Side porch railings (left & right).
    for side in (-1.0, 1.0):
        b.box((side * 3.22, -1.92, 1.24), (0.12, 1.62, 0.10), "timber")
        b.box((side * 3.22, -1.92, 0.72), (0.09, 1.62, 0.08), "timber")
        for by in (-2.30, -1.55):
            b.post((side * 3.22, by, 0.50), (side * 3.22, by, 1.22), 0.042, 0.040, "timber", sides=6)

    # Stretched tanned leather hide awning draped on the right porch flank + rope ties.
    b.box((2.20, -2.92, 2.26), (1.92, 0.62, 0.065), "leather", rot=Euler((radians(38.0), 0.0, 0.0), "XYZ"))
    # Rolled leather hide/pelt draped naturally over the left veranda railing.
    b.box((-2.22, -2.74, 1.32), (0.86, 0.26, 0.10), "leather")
    b.box((-2.22, -2.86, 1.06), (0.82, 0.08, 0.42), "leather", rot=Euler((radians(-8.0), 0.0, 0.0), "XYZ"))


def _thatch_roof(b, rng):
    """Layered pitched thatch roof extending over the veranda with lashed timber rafters."""
    # Roof geometry: ridge runs along X at Y = 0.25 m, Z = 4.62 m.
    # Front eave raised slightly (Z = 2.60 m) so daylight illuminates the open
    # veranda, front plank door, shutters, leather wrap and supply crates.
    ridge_y, ridge_z = 0.25, 4.62
    front_y, front_z = -3.38, 2.58
    back_y, back_z = 3.30, 2.54
    span_x = 8.05

    front_angle = atan2(ridge_z - front_z, ridge_y - front_y)  # positive pitch
    back_angle = atan2(ridge_z - back_z, back_y - ridge_y)
    front_len = ((ridge_y - front_y) ** 2 + (ridge_z - front_z) ** 2) ** 0.5
    back_len = ((back_y - ridge_y) ** 2 + (ridge_z - back_z) ** 2) ** 0.5

    # Exposed timber rafters protruding slightly under the eaves (7 pairs across X).
    for i in range(7):
        rx = -3.55 + i * (7.10 / 6.0)
        b.post((rx, front_y - 0.12, front_z - 0.09), (rx, ridge_y, ridge_z - 0.12),
               0.072, 0.068, "timber", sides=6)
        b.post((rx, back_y + 0.12, back_z - 0.09), (rx, ridge_y, ridge_z - 0.12),
               0.072, 0.068, "timber", sides=6)

    # Three stepped overlapping thatch tiers per roof slope for unmistakable
    # hand-thatched silhouette and rich shadow steps.
    def build_slope(y_eave, z_eave, slope_len, pitch_sign):
        dy = ridge_y - y_eave
        dz = ridge_z - z_eave
        ang = atan2(dz, abs(dy)) * pitch_sign
        rot = Euler((ang, 0.0, 0.0), "XYZ")
        # 3 overlapping tiers from eave to ridge.
        tiers = [
            (0.00, 0.42, 0.30, 0.00),
            (0.32, 0.72, 0.32, 0.08),
            (0.64, 1.03, 0.34, 0.15),
        ]
        for t0, t1, thick, lift in tiers:
            tm = (t0 + t1) * 0.5
            cy = y_eave + dy * tm
            cz = z_eave + dz * tm + lift + thick * 0.38
            seg_len = slope_len * (t1 - t0)
            # Split into 4 slight organic reed-bundle bays across X so eaves feel handmade.
            bays = 4
            bay_w = span_x / bays
            for k in range(bays):
                bx = -span_x * 0.5 + (k + 0.5) * bay_w
                wob_z = rng.uniform(-0.025, 0.025)
                b.box((bx, cy, cz + wob_z), (bay_w + 0.04, seg_len, thick), "thatch", rot=rot)

    build_slope(front_y, front_z, front_len, 1.0)
    build_slope(back_y, back_z, back_len, -1.0)

    # Thick bundled thatch ridge cap crowning the roof peak.
    b.post((-span_x * 0.51, ridge_y, ridge_z + 0.24), (span_x * 0.51, ridge_y, ridge_z + 0.24),
           0.26, 0.26, "thatch", sides=8, segments=4, crook=0.02, rng=rng)
    # Crossed wooden ridge saddle poles anchoring the thatch crest (classic frontier roof detail).
    for rx in (-2.95, -1.0, 1.0, 2.95):
        b.post((rx, ridge_y - 0.52, ridge_z + 0.02), (rx, ridge_y + 0.26, ridge_z + 0.62),
               0.052, 0.044, "timber", sides=6)
        b.post((rx + 0.11, ridge_y + 0.52, ridge_z + 0.02), (rx + 0.11, ridge_y - 0.26, ridge_z + 0.62),
               0.052, 0.044, "timber", sides=6)
        b.rope_wrap((rx + 0.05, ridge_y, ridge_z + 0.44), (1.0, 0.0, 0.0), 0.10, 0.14, 2, 0.022)


def _porch_details(b, rng):
    """Hanging carved wooden signboard, veranda supply crates, barrel & coiled rope."""
    # Hanging signboard bracket projecting from front-right veranda post (+1.15, -2.74).
    arm_y = -2.74
    b.post((1.15, arm_y, 2.34), (1.15, arm_y - 1.02, 2.34), 0.055, 0.048, "timber", sides=6)
    b.post((1.15, arm_y, 1.92), (1.15, arm_y - 0.58, 2.34), 0.042, 0.038, "timber", sides=6)
    # Two iron hanging loops + carved signboard plaque facing front (-Y) and angled slightly.
    b.box((1.15, arm_y - 0.72, 2.18), (0.04, 0.06, 0.24), "iron")
    b.box((1.15, arm_y - 0.34, 2.18), (0.04, 0.06, 0.24), "iron")
    b.box((1.15, arm_y - 0.53, 1.88), (0.10, 0.86, 0.50), "sign")
    b.box((1.15, arm_y - 0.53, 2.14), (0.14, 0.92, 0.06), "timber")
    b.box((1.15, arm_y - 0.53, 1.62), (0.14, 0.92, 0.06), "timber")
    # Also a broad horizontal wooden lintel plaque mounted visibly above the veranda entry!
    b.box((0.0, -2.87, 2.66), (2.10, 0.10, 0.44), "sign")
    b.box((0.0, -2.86, 2.89), (2.22, 0.14, 0.07), "timber")
    b.box((0.0, -2.86, 2.43), (2.22, 0.14, 0.07), "timber")

    # Supply crates & barrel tucked on the left side of the open veranda deck.
    b.crate((-2.58, -1.78, 0.82), (0.76, 0.64, 0.64), yaw=radians(10.0))
    b.crate((-1.82, -1.66, 0.76), (0.58, 0.52, 0.52), yaw=radians(-14.0))
    b.barrel((-2.62, -2.36, 0.88), radius=0.28, height=0.76)
    # Coiled hemp rope resting on top of the smaller crate.
    b.rope_wrap((-1.82, -1.66, 1.07), (0.0, 0.0, 1.0), 0.16, 0.10, 2, 0.028)

    # Extra supply crate & leather bundle on the right porch deck.
    b.crate((2.54, -1.80, 0.79), (0.68, 0.58, 0.58), yaw=radians(-8.0))
    b.box((2.54, -1.80, 1.15), (0.48, 0.36, 0.16), "leather", rot=Euler((0.0, 0.0, radians(12.0)), "XYZ"))


def mesh(seed=1001):
    rng = random.Random(seed)
    b = OutpostBuilder()
    _stone_foundation(b, rng)
    _cabin_body(b, rng)
    _veranda(b, rng)
    _thatch_roof(b, rng)
    _porch_details(b, rng)
    city_fittings.lodge(b)
    return b.finish()
