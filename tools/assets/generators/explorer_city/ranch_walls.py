"""Enclosure wall styles for the ranch pens: each is a run from `a` to `c` facing its `inner` side.

A style takes the run's height (metres, or a function of the run fraction from `a`) so side
walls can step down toward the low viewing front, and a `trim` mask (1 = start, 2 = end) that
leaves a run's end post to the corner post another piece already stands there.
"""

from .industry import log
from .ranch_kit import GRADE, ends, inward, palisade, stations


def rise_of(height):
    return height if callable(height) else (lambda t: height)


def stepped(height, low=1.45, start=0.78):
    """Full height along the run, then a step down to the viewing rails over its last stretch."""
    return lambda t: height if t <= start else height + (low - height) * min(1.0, (t - start) / (1 - start))


def _sides(b):
    return 7 if b.close else 5


def trimmed(posts, trim):
    """Indices of the posts a run draws itself; trimmed ends belong to a shared corner post."""
    first = 1 if trim & 1 else 0
    last = len(posts) - (1 if trim & 2 else 0)
    return range(first, last)


def log_wall(radius):
    def wall(b, a, c, height, inner, trim=0):
        palisade(b, a, c, height, radius, inner)
    return wall


def heavy_wall(b, a, c, height, inner, trim=0):
    """A double palisade: thick sharpened logs backed by posts and squared bracing beams."""
    rise = rise_of(height)
    palisade(b, a, c, rise, 0.24, inner, tip=0.46)
    if not b.middle:
        return
    nx, ny = inward(a, c, inner)
    off = 0.62
    posts = ends(a, c, 2.3)
    for i in trimmed(posts, trim):
        x, y = posts[i]
        top = max(1.2, rise(i / (len(posts) - 1)) - 0.55)
        px, py = x + nx * off, y + ny * off
        b.post((px, py, GRADE), (px, py, top), 0.17, 0.15, "timber", sides=_sides(b), segments=1)
    ax, ay, cx, cy = a[0] + nx * (off - 0.14), a[1] + ny * (off - 0.14), c[0] + nx * (off - 0.14), c[1] + ny * (off - 0.14)
    b.beam((ax, ay, 1.15), (cx, cy, 1.15), 0.12)
    if b.close:
        b.path([(ax + (cx - ax) * t, ay + (cy - ay) * t, max(1.3, rise(t) - 0.9)) for t in (0, 0.5, 0.78, 1)],
               0.11, "timber")


def stone_wall(b, a, c, height, inner, trim=0):
    """Dry-laid stone courses with a pole rail on short posts above them."""
    dx, dy = c[0] - a[0], c[1] - a[1]
    length = (dx * dx + dy * dy) ** 0.5
    along_x = abs(dx) >= abs(dy)
    nx, ny = inward(a, c, inner)
    mx, my = (a[0] + c[0]) / 2 - nx * 0.02, (a[1] + c[1]) / 2 - ny * 0.02
    if not b.middle:
        b.box((mx, my, 0.45), (length, 0.72, 1.2) if along_x else (0.72, length, 1.2), "stone", taper_top=0.9)
        return
    step = 0.85 if b.close else 1.25
    courses = ((0.27, 0.62), (0.86, 0.56)) if b.close else ((0.5, 1.15),)
    for x, y, _ in stations(a, c, step):
        for z, h in courses:
            w = step * (1.0 + 0.06 * b.rng.random())
            size = (w, 0.72, h) if along_x else (0.72, w, h)
            b.stone_block((x, y, z), size, b.rng)
    top = 1.18
    posts = ends(a, c, 2.4)
    for i in trimmed(posts, trim):
        x, y = posts[i]
        b.post((x, y, top - 0.1), (x, y, top + 0.62), 0.08, 0.07, "timber", sides=_sides(b), segments=1)
    b.beam((a[0], a[1], top + 0.55), (c[0], c[1], top + 0.55), 0.07)


def pole_fence(b, a, c, height, inner, trim=0):
    """Tall posts carrying many slender poles: an airy fence for a tall herbivore."""
    rise = rise_of(height)
    posts = ends(a, c, 2.2 if b.middle else 3.2)
    levels = (0.45, 1.05, 1.65, 2.25, 2.85) if b.close else ((0.6, 1.5, 2.4) if b.middle else (0.9, 2.1))
    tops = [rise(i / (len(posts) - 1)) for i in range(len(posts))]
    for i in trimmed(posts, trim):
        x, y = posts[i]
        b.post((x, y, GRADE), (x, y, tops[i] + 0.12), 0.13, 0.11, "timber", sides=_sides(b), segments=1)
    for i in range(1, len(posts)):
        limit = min(tops[i - 1], tops[i])
        (px, py), (x, y) = posts[i - 1], posts[i]
        for z in levels:
            if z < limit:
                b.beam((px, py, z), (x, y, z), 0.05)


def log_fence(b, a, c, height, inner, trim=0):
    """Massive posts with three laid log rails: built to turn a horned charge."""
    rise = rise_of(height)
    posts = ends(a, c, 2.4)
    tops = [rise(i / (len(posts) - 1)) for i in range(len(posts))]
    for i in trimmed(posts, trim):
        x, y = posts[i]
        b.post((x, y, GRADE), (x, y, tops[i] + 0.15), 0.25, 0.22, "timber", sides=_sides(b), segments=1)
        if b.close:
            b.turned(x, y, tops[i] - 0.35, [(0, 0.255), (0.08, 0.255)], "rope", 7)
    levels = (0.55, 1.15, 1.75) if b.middle else (0.7, 1.55)
    for i in range(1, len(posts)):
        limit = min(tops[i - 1], tops[i])
        (px, py), (x, y) = posts[i - 1], posts[i]
        for z in levels:
            if z >= limit:
                continue
            if b.close:
                log(b, (px, py, z), (x, y, z), 0.15, 0.03)
            elif b.middle:
                b.post((px, py, z), (x, y, z), 0.15, 0.14, "timber", sides=5, segments=2, crook=0.03, rng=b.rng)
            else:
                b.beam((px, py, z), (x, y, z), 0.14)


def wicker_wall(b, a, c, height, inner, trim=0):
    """A low woven fence: stakes and wattle panels, light enough to read as a reserve."""
    posts = ends(a, c, 1.3 if b.middle else 2.6)
    for i in trimmed(posts, trim):
        x, y = posts[i]
        b.post((x, y, GRADE), (x, y, height + 0.12), 0.06, 0.05, "timber", sides=_sides(b), segments=1)
    dx, dy = c[0] - a[0], c[1] - a[1]
    length = (dx * dx + dy * dy) ** 0.5
    along_x = abs(dx) >= abs(dy)
    mx, my = (a[0] + c[0]) / 2, (a[1] + c[1]) / 2
    b.box((mx, my, height * 0.52), (length, 0.07, height * 0.8) if along_x else (0.07, length, height * 0.8), "rope")
    b.beam((a[0], a[1], height), (c[0], c[1], height), 0.045)


def screen_wall(b, a, c, height, inner, trim=0):
    """Post-and-rail with stretched hides on alternate bays, sheltering animals that recover."""
    rise = rise_of(height)
    posts = ends(a, c, 2.0)
    tops = [rise(i / (len(posts) - 1)) for i in range(len(posts))]
    for i in trimmed(posts, trim):
        x, y = posts[i]
        b.post((x, y, GRADE), (x, y, tops[i] + 0.1), 0.1, 0.085, "timber", sides=_sides(b), segments=1)
    for i in range(1, len(posts)):
        (px, py), (x, y) = posts[i - 1], posts[i]
        h = min(tops[i - 1], tops[i])
        for z in ((0.6, h - 0.1) if b.middle else (h - 0.1,)):
            b.beam((px, py, z), (x, y, z), 0.055)
        if b.middle and i % 2 and h > 1.5:
            along_x = abs(x - px) >= abs(y - py)
            length = abs(x - px) + abs(y - py) - 0.24
            size = (length, 0.04, h - 0.85) if along_x else (0.04, length, h - 0.85)
            b.box(((px + x) / 2, (py + y) / 2, (h + 0.5) / 2), size, "leather")
