"""Large ranch exhibits sharing the city's weathered timber, stone and alloy atlas."""

from .ranch_kit import GRADE, ends, lamp_post, meat_post, shelter, trough


def _reinforced_fence(b, a, c, height):
    """Continuous rails and stone piers leave sight between the heavy uprights."""
    posts = ends(a, c, 2.75 if b.middle else 4.6)
    for x, y in posts:
        b.box((x, y, 0.23), (0.63, 0.63, 0.76), "stone", taper_top=0.85)
        b.box((x, y, (height + GRADE) * 0.5), (0.37, 0.37, height - GRADE), "timber")
        b.box((x, y, height - 0.1), (0.43, 0.43, 0.18), "slate")
        if b.middle:
            b.box((x, y, 1.17), (0.4, 0.4, 0.16), "bronze")
            b.box((x, y, height - 0.55), (0.4, 0.4, 0.12), "bronze")
    for t in (0.26, 0.50, 0.88) if b.middle else (0.27, 0.85):
        b.beam((*a, height * t), (*c, height * t), 0.13, "timber")
    if b.close:
        for (x, y), (nx, ny) in zip(posts, posts[1:]):
            b.beam((x, y, 0.55), (nx, ny, height - 0.47), 0.055, "slate")


def _double_gate(b, x, y, clear_width, height):
    """Two braced leaves swing aside from a roofless opening."""
    span = clear_width + 0.42
    leaf = (span - 0.16) / 2
    for side in (-1, 1):
        jamb = x + side * span / 2
        center = x + side * (leaf / 2 + 0.04)
        b.box((jamb, y, 0.28), (0.7, 0.65, 0.9), "stone", taper_top=0.84)
        b.box((jamb, y, height * 0.53), (0.42, 0.43, height * 1.16), "timber")
        b.box((jamb, y, height * 1.12), (0.49, 0.49, 0.2), "patina")
        b.box((center, y, 0.8), (leaf, 0.18, 1.4), "planks")
        b.box((x + side * 0.16, y, height * 0.47), (0.26, 0.25, height * 0.92), "timber")
        for z in (1.62, height * 0.9):
            b.beam((center - leaf / 2, y, z), (center + leaf / 2, y, z), 0.105, "timber")
        b.beam((jamb, y + 0.12, height * 0.9), (x + side * 0.12, y + 0.12, 0.32), 0.085, "slate")
        if b.middle:
            for z in (0.4, 1.36, height * 0.82):
                b.box((jamb - side * 0.32, y - 0.14, z), (0.7, 0.15, 0.17), "iron")
            b.box((x + side * 0.18, y - 0.17, 1), (0.22, 0.12, 0.11), "bronze")
    return span / 2


def _water_and_feed(b, x, y, predator):
    """Planked catch trough with copper supply, paired with the family's feed."""
    trough(b, x, y, 2.8, "bluepot")
    b.beam((x - 1.14, y - 0.09, 0.12), (x - 1.14, y - 0.09, 1.0), 0.08, "patina")
    b.beam((x - 1.14, y - 0.09, 1.0), (x - 0.7, y - 0.09, 1.0), 0.08, "patina")
    if predator:
        meat_post(b, x + 2.1, y, height=2.55)
    else:
        trough(b, x + 3.1, y, 2.55, "leaflight")


def _pen(b, size, height, gate, predator):
    half_x, half_y = (side * 0.5 - 0.45 for side in size)
    front, back = -half_y, half_y
    left, right = -half_x, half_x
    gate_half = _double_gate(b, 0.0, front, gate, height)
    for a, c in (
        ((left, back), (right, back)),
        ((left, front), (left, back)),
        ((right, front), (right, back)),
        ((left, front), (-gate_half, front)),
        ((gate_half, front), (right, front)),
    ):
        _reinforced_fence(b, a, c, height)

    for x in (left + 1.2, right - 1.2):
        lamp_post(b, x, front + 0.45, height=height + 0.6, toward=(0.0, 1.0))

    # Functional corners stay outside the centre-turn lanes.
    _water_and_feed(b, left + 2.1, back - 1.15, predator)
    x, y = right - 2.7, back - 1.6
    shelter(b, x, y, 3.9, 2.1, 2.9, 3.4, ("planks", "slate", "planks"))
    b.box((x, y, 0.47), (2.4, 0.54, 0.15), "planks")
    b.box((x + 0.9, y, 0.27), (0.25, 0.42, 0.55), "timber")
    b.box((x - 0.9, y, 0.27), (0.25, 0.42, 0.55), "timber")
    if b.middle:
        b.lantern(x, y - 0.88, 2.47)
        b.box((x, y + 0.4, 1.05), (2.1, 0.15, 0.96), "planks")
    if b.close:
        b.crystal(x + 0.63, y + 0.1, 0.55, 0.11, 0.2, "quartz")


def ranch_pen_tyrannosaurus(b):
    _pen(b, (28.0, 20.0), 3.8, 6.0, predator=True)


def ranch_pen_brontosaurus(b):
    _pen(b, (34.0, 22.0), 4.2, 8.0, predator=False)
