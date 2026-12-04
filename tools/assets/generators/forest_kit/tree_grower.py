"""Skeleton-first tree meshing: one seeded skeleton, three LOD meshes with the same silhouette.

A species module grows a `Skeleton` of limbs (polylines with radii) and foliage clusters.
`mesh_level` turns it into a PlantMesh for one LOD: woody limbs (roots, main trunk,
structural and dead branches) on the bark sheet, secondary branches on the foliage sheet's
twig strip, and clusters of closed leaf cards. Lower LODs keep the skeleton and silhouette
but use fewer sides, rings and cards (cards grow to keep crown coverage).
"""

from dataclasses import dataclass, field
from math import cos, pi, sin, sqrt, tau
from random import Random

from mathutils import Vector

from . import atlas_paint as ap
from . import vegetation as veg

WOODY_SET = {"roots", "main_trunk", "structural_branches"}
# Region aspect of the bark tiles: (0.8125 of the sheet tall) / (0.5 wide).
BARK_ASPECT = (ap.BARK_TOP) / 0.5
DEAD_ASPECT = (1.0 - ap.BARK_TOP) / (1.0 - 0.1875)
TWIG_ASPECT = 1.0 / ap.TWIG_TOP


@dataclass
class Limb:
    points: list
    radii: list
    reach: float
    part: str
    sides: tuple = (8, 6, 4)
    wraps: int = 1
    reach_rate: float = 1.0
    profile: object = None
    collar: float = 0.0
    broken: bool = False
    dead_wood: bool = False


@dataclass
class Cluster:
    origin: Vector
    axis: Vector
    size: float
    reach: float
    variants: tuple
    seed: int
    style: str = "spray"
    keep: int = 2
    pivot: Vector = None
    tilt: tuple = (0.45, 1.15)
    cards: int = 4
    aspect: float = 1.05
    arch: tuple = (0.14, 0.30)
    cup: float = 0.10


@dataclass
class Skeleton:
    limbs: list = field(default_factory=list)
    clusters: list = field(default_factory=list)
    trunk_radius: float = 0.0
    trunk_height: float = 0.0
    still_reach: float = 0.0


# --------------------------------------------------------------------------- growth helpers

def grow_path(start, direction, length, steps, rng, up=0.0, wobble=0.08, gravity=0.0):
    """Polyline from `start` along `direction`, curving up (phototropism) or down (gravity)."""
    pts = [Vector(start)]
    d = Vector(direction).normalized()
    seg = length / steps
    for _ in range(steps):
        d = (d + Vector((rng.uniform(-wobble, wobble), rng.uniform(-wobble, wobble), up - gravity))).normalized()
        pts.append(pts[-1] + d * seg)
    return pts


def taper(r0, r1, count, power=1.0):
    return [r0 + (r1 - r0) * (i / (count - 1)) ** power for i in range(count)]


def point_at(limb, f):
    """Position, radius and reach at fraction `f` of a limb's length."""
    pts = limb.points
    lengths = [0.0]
    for a, b in zip(pts, pts[1:]):
        lengths.append(lengths[-1] + (b - a).length)
    at = lengths[-1] * f
    for i in range(len(pts) - 1):
        if at <= lengths[i + 1] or i == len(pts) - 2:
            t = (at - lengths[i]) / max(lengths[i + 1] - lengths[i], 1e-9)
            t = min(max(t, 0.0), 1.0)
            pos = pts[i].lerp(pts[i + 1], t)
            rad = limb.radii[i] + (limb.radii[i + 1] - limb.radii[i]) * t
            tangent = (pts[i + 1] - pts[i]).normalized()
            return pos, rad, limb.reach + at * limb.reach_rate, tangent
    return pts[-1], limb.radii[-1], limb.reach + lengths[-1], (pts[-1] - pts[-2]).normalized()


def limb_length(limb):
    return sum((b - a).length for a, b in zip(limb.points, limb.points[1:]))


def ellipse_profile(lateral, vertical):
    """Plank-like root cross-section: narrow sideways, tall vertically, round at the tip."""
    def profile(angle, t):
        a = 1.0 + (lateral - 1.0) * t
        b = 1.0 + (vertical - 1.0) * t
        return 1.0 / sqrt((cos(angle) / a) ** 2 + (sin(angle) / b) ** 2)
    return profile


# --------------------------------------------------------------------------- meshing

def _decimate(points, radii, lod):
    if lod == 0 or len(points) <= 3:
        return points, radii
    step = 2 if lod == 1 else 3
    keep = list(range(0, len(points) - 1, step)) + [len(points) - 1]
    return [points[i] for i in keep], [radii[i] for i in keep]


def _woody_regions(limb):
    cap = ap.END_GRAIN if limb.broken else None
    if limb.dead_wood:
        return [ap.DEAD], cap, DEAD_ASPECT * 0.5
    if limb.part in ("roots", "main_trunk"):
        return [ap.MOSS, ap.CLEAN], cap, BARK_ASPECT
    return [ap.CLEAN], cap, BARK_ASPECT


def mesh_limb(plant, limb, lod):
    sides = limb.sides[lod]
    if not sides:
        return
    pts, radii = _decimate(limb.points, limb.radii, lod)
    wraps = limb.wraps if sides % limb.wraps == 0 else 1
    mean_r = sum(radii) / len(radii)
    circumference = tau * mean_r
    if limb.part in WOODY_SET:
        plant.material = veg.WOODY
        regions, cap, aspect = _woody_regions(limb)
        # Distant levels stretch the bark tile so ring snapping never forces extra segments.
        tile = aspect * circumference / wraps * (1 + lod)
        plant.tube(pts, radii, sides, regions, limb.reach, tile, wraps=wraps,
                   profile=limb.profile, cap=cap, collar=limb.collar, reach_rate=limb.reach_rate)
    else:
        plant.material = veg.CANOPY
        # The twig strip tiles along U: the limb's length runs along U, its girth along V.
        plant.tube(pts, radii, sides, [ap.TWIG], limb.reach, TWIG_ASPECT * circumference, wraps=1,
                   collar=limb.collar, reach_rate=limb.reach_rate, along_u=True)


# (cards, nu, nv, size gain) per LOD for each cluster style.
CARD_LODS = {
    "spray": ((None, 2, 2, 1.0), (2, 1, 2, 1.32), (2, 1, 1, 1.62)),
    "tuft": ((None, 2, 2, 1.0), (2, 1, 2, 1.30), (2, 1, 1, 1.45)),
    "fan": ((None, 2, 2, 1.0), (None, 1, 1, 1.0), (None, 1, 1, 1.0)),
    "frond": ((None, 2, 4, 1.0), (None, 1, 3, 1.0), (None, 1, 2, 1.0)),
}


def mesh_cluster(plant, cluster, lod, regions, back_regions=None):
    if lod > cluster.keep:
        return
    cards, nu, nv, gain = CARD_LODS[cluster.style][lod]
    cards = cluster.cards if cards is None else min(cards, cluster.cards)
    rng = Random(cluster.seed)
    axis = cluster.axis.normalized()
    u, v = veg.frame(axis)
    phase = rng.uniform(0.0, tau)
    plant.material = veg.CANOPY
    for k in range(cards):
        az = phase + k * 2.39996 + rng.uniform(-0.35, 0.35)
        tilt = rng.uniform(*cluster.tilt) if cluster.style in ("spray", "tuft") else 0.0
        direction = (axis * cos(tilt) + (u * cos(az) + v * sin(az)) * sin(tilt)).normalized()
        side = veg.UP.cross(direction)
        if side.length < 0.15:
            side = u.copy()
        side.normalize()
        roll = rng.uniform(-0.55, 0.55)
        side = side * cos(roll) + direction.cross(side) * sin(roll)
        length = cluster.size * gain * rng.uniform(0.86, 1.12)
        width = length * cluster.aspect
        variant = cluster.variants[k % len(cluster.variants)]
        back = back_regions[variant] if back_regions else None
        if cluster.style == "fan":
            origin = cluster.origin - direction * (length * 0.42)
        else:
            origin = cluster.origin - direction * (length * 0.08)
        plant.card(origin, direction, side, length, width, regions[variant], cluster.reach,
                   arch=rng.uniform(*cluster.arch), cup=cluster.cup, twist=rng.uniform(-0.35, 0.35),
                   thickness=0.006, nu=nu, nv=nv, pivot=cluster.pivot or cluster.origin, pivot_mix=0.55,
                   back_region=back)


def mesh_level(name, skeleton, lod, materials, regions, back_regions=None, gamma=1.4):
    plant = veg.PlantMesh()
    for limb in skeleton.limbs:
        mesh_limb(plant, limb, lod)
    for cluster in skeleton.clusters:
        mesh_cluster(plant, cluster, lod, regions, back_regions)
    return veg.assemble(name, plant, materials, skeleton.still_reach, gamma=gamma)


def crown_pivots(skeleton, lift=0.0, toward=0.5):
    """Bend foliage normals around a point between each cluster and the crown centre."""
    if not skeleton.clusters:
        return
    centre = sum((c.origin for c in skeleton.clusters), Vector()) / len(skeleton.clusters)
    centre.z += lift
    for cluster in skeleton.clusters:
        cluster.pivot = cluster.origin.lerp(centre, toward)


def parts_of(skeleton):
    """Exact `tbg_parts` lists for the woody and canopy primitives of this skeleton."""
    order = ("roots", "main_trunk", "structural_branches", "secondary_branches", "twigs", "foliage")
    present = {limb.part for limb in skeleton.limbs}
    if skeleton.clusters:
        present.add("foliage")
    woody = ",".join(p for p in order[:3] if p in present)
    canopy = ",".join(p for p in order[3:] if p in present)
    return woody, canopy


def regions_grid(columns, rows, inset=0.003):
    """Foliage regions above the twig strip, row-major from the bottom-left."""
    out = []
    height = (1.0 - ap.TWIG_TOP) / rows
    for r in range(rows):
        for c in range(columns):
            u0, u1 = c / columns, (c + 1) / columns
            v0 = ap.TWIG_TOP + r * height
            out.append((u0 + inset, v0 + inset, u1 - inset, v0 + height - inset))
    return out


def radial(azimuth):
    return Vector((cos(azimuth), sin(azimuth), 0.0))


def lobed_trunk(root_azimuths, base_height, lobe_gain=0.55, seed=0):
    """Trunk cross-section: buttress flutes where roots emerge, mild irregularity everywhere."""
    rng = Random(seed)
    phases = [rng.uniform(0, tau) for _ in range(3)]
    # Tube angle 0 points to world azimuth -90 deg for near-vertical trunks (see vegetation.frame).
    centres = [a + pi / 2 for a in root_azimuths]

    def profile(angle, t):
        z = t * base_height
        flare = max(0.0, 1.0 - z / 1.0) ** 1.6
        lobes = sum(max(0.0, cos(angle - c)) ** 6 for c in centres)
        rough = 0.035 * (sin(3 * angle + phases[0]) + 0.6 * sin(7 * angle + phases[1]))
        return 1.0 + lobe_gain * flare * lobes + rough * (0.6 + 0.4 * flare)
    return profile
