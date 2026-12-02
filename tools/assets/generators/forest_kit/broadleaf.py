"""Build buttressed broadleaf trees with forked boughs and staggered leaf sprays."""

from math import cos, radians, sin, tan, tau
from random import Random
from pathlib import Path
from tempfile import TemporaryDirectory

import bpy
import numpy as np
from mathutils import Vector

from generators.forest_kit.leaf_atlas import canopy
from generators.outpost_kit.builder import OutpostBuilder
from generators.sculpt import bake
from terrain import maps as texture_maps


def _foliage(mesh, center, axis, side, size, rng):
    # Broken outer sprays leave small gaps of sky between sunlit and shaded foliage.
    for spray in range(3):
        angle = (spray - 1) * 0.93 + rng.uniform(-0.32, 0.32)
        ray = axis * cos(angle) + side * sin(angle)
        cross = Vector((-ray.y, ray.x, 0))
        radius = size * rng.uniform(0.46, 0.65)
        origin = center + ray * (size * 0.42) + cross * rng.uniform(-0.14, 0.14)
        origin.z += radius * (0.32 if spray == 1 else rng.uniform(-0.16, 0.08))
        lobes = [rng.uniform(0.64, 1.23) for _ in range(9)]
        ripples = [rng.uniform(-0.22, 0.17) for _ in lobes]
        rings = []
        for scale, level in ((0.36, -0.26), (1.0, 0.08), (0.43, 0.45)):
            ring = []
            for n, spread in enumerate(lobes):
                a = n * tau / len(lobes)
                off = ray * (cos(a) * 1.08) + cross * (sin(a) * 0.85)
                z = level + scale * (ripples[n] - 0.14 * cos(a))
                ring.append(origin + radius * (off * scale * spread + Vector((0,0,z))))
            rings.append(ring)
        mesh.tube(rings, "stone")
        _hanging_leaf(mesh, origin, ray, cross, radius, rng)


def _hanging_leaf(mesh, origin, ray, cross, radius, rng):
    """A folded outer leaf interrupts the closed cluster at the canopy silhouette."""
    root = origin + ray * (radius * 0.62)
    reach = radius * rng.uniform(0.62, 0.96)
    side = cross * (reach * rng.uniform(0.18, 0.26))
    rings = []
    for distance, width, drop in ((0.0, 0.10, 0.0), (0.48, 1.0, 0.13), (1.0, 0.05, 0.46)):
        mid = root + ray * (reach * distance)
        mid.z -= reach * drop
        keel = Vector((0, 0, 0.065 * reach * width))
        rings.append([mid + side * width, mid + keel, mid - side * width, mid - keel * 0.48])
    mesh.tube(rings, "leather")


def _geometry(builder, shape, rng):
    h, spread = shape["height_m"], shape["canopy_scale"]
    heading = rng.uniform(0, tau)
    lean = Vector((cos(heading), sin(heading), 0)) * tan(radians(shape["lean_deg"]))
    def trunk(t):
        return Vector((0, 0, h * t)) + lean * h * max(t, 0.0) ** 1.7
    builder.post(trunk(-0.015), trunk(0.32), h * 0.035, h * 0.028, "timber", 9, 3, crook=0.035, rng=rng)
    builder.post(trunk(0.32), trunk(0.63), h * 0.029, h * 0.018, "timber", 9, 3, crook=0.13, rng=rng)
    for i in range(5):
        a = heading + i * tau / 5 + rng.uniform(-0.15, 0.15)
        low = Vector((cos(a),sin(a),0)) * h * rng.uniform(0.065, 0.115)
        builder.post(low, trunk(0.13), 0.10, 0.18, "timber", 5, 2, rng=rng)
    for i in range(7):
        a = heading + i * 2.39996 + rng.uniform(-0.15, 0.15)
        ray, side = Vector((cos(a),sin(a),0)), Vector((-sin(a),cos(a),0))
        t = 0.42 + i * 0.026
        branch = trunk(t)
        reach = (0.27 - 0.011 * i + rng.uniform(-0.016, 0.022)) * h * spread
        elbow = branch + ray * reach * 0.56 + Vector((0,0, h * (0.08 + 0.008 * i)))
        tip = branch + ray * reach + Vector((0,0,h * (0.21 + 0.018 * i)))
        builder.post(branch, elbow, h * 0.016, h * 0.011, "timber", 6, 2, rng=rng)
        builder.post(elbow, tip, h * 0.011, h * 0.005, "timber", 5, 2, rng=rng)
        for j in range(3):
            sign = j - 1
            twig = (ray * (0.72 if sign else 1.0) + side * (sign * 0.85)).normalized()
            attach = elbow.lerp(tip, 0.40 if sign else 0.88)
            end = attach + twig * h * rng.uniform(0.07,0.12) + Vector((0,0,h*rng.uniform(0.025,0.067)))
            builder.post(attach, end, h * 0.0055, h * 0.0028, "timber", 4, 2, rng=rng)
            across = Vector((-twig.y, twig.x, 0))
            _foliage(builder, end, twig, across, h * spread * rng.uniform(0.13, 0.20),rng)


def _maps(shape, seed):
    size = 512
    y,x = np.mgrid[0:size,0:size] / size
    rng = np.random.default_rng(seed)
    grain = rng.normal(0, 0.022, x.shape)
    coverage, leaf_tone, relief = canopy(x, y)
    crown = np.clip(0.44 + 0.23*np.sin(x*19+y*13) + 0.18*np.cos(y*32-x*10),0,1)
    fiber = np.sin(x*740 + 4.2*np.sin(y*32 + x*7))
    crack = np.maximum(0, fiber-0.72)
    bark = np.array(bake.color(shape,"bark")[:3])
    leaf = np.array(bake.color(shape,"leaf")[:3]) * 1.12 + np.array([0.013, 0.024, 0.008])
    tip = np.array(bake.color(shape,"leaf_alt")[:3]) * np.array([1.23,1.18,0.98]) + np.array([0.021,0.030,0.005])
    leafy = y < 0.50
    blend = np.clip(crown*0.32 + leaf_tone*0.82 + grain,0,1)[...,None]
    foliage = leaf*(1-blend) + tip*blend
    # The folded outer leaves own a separate strip in the same foliage atlas.
    outer_leaf = leafy & (x > 0.34) & (x < 0.56)
    leaf_u = (x - 0.34) / 0.22
    leaf_v = y * 2.0
    midrib = np.abs(np.cos(leaf_u * tau))
    vein = np.maximum(0.0, np.cos((leaf_v * 13.0 - midrib * 0.71) * tau)) ** 8
    vein = np.clip(vein * 0.35 + np.exp(-midrib * 27.0), 0.0, 1.0)
    outer_color = (leaf * (0.91 + 0.24 * leaf_v)[..., None]
                   + tip * (0.11 + 0.19 * vein)[..., None])
    foliage = np.where(outer_leaf[..., None], outer_color, foliage)
    wood = bark * (0.84 + 0.19*fiber + 0.30*crown - 0.52*crack + grain)[...,None]
    color = np.where(leafy[...,None], foliage, wood)
    height = np.where(leafy, relief + grain, 0.30*fiber - crack + grain)
    height = np.where(outer_leaf, vein * 0.21 - midrib * 0.08, height)
    dy,dx = np.gradient(height)
    normal = np.stack((-dx*1.35,-dy*1.35,np.ones_like(x)),axis=-1)
    normal = normal / np.linalg.norm(normal,axis=-1,keepdims=True)*0.5+0.5
    orm = np.stack((np.where(leafy,0.72+0.24*leaf_tone,0.94-0.30*crack),
                    np.where(leafy,0.76-0.14*leaf_tone,0.85+0.09*crack),np.zeros_like(x)),axis=-1)
    alpha = np.where(leafy & (x < 0.34), coverage, 1.0)
    return {
        "color": np.dstack((np.clip(color, 0, 1), alpha)),
        "normal": np.dstack((normal, np.ones_like(x))),
        "orm": np.dstack((np.clip(orm, 0, 1), np.ones_like(x))),
    }



def _pack_atlas(shape, seed, distant):
    """Pack a true RGBA base texture and preserve the authored linear PBR values."""
    images = {}
    with TemporaryDirectory() as directory:
        for name, pixels in _maps(shape, seed).items():
            if distant:
                pixels = pixels.reshape(256, 2, 256, 2, 4).mean(axis=(1, 3))
            encoded = pixels[::-1].copy()
            if name == "color":
                encoded[..., :3] = texture_maps.linear_to_srgb(encoded[..., :3])
            else:
                encoded = encoded[..., :3]
            path = Path(directory) / f"{name}.png"
            path.write_bytes(texture_maps.png_bytes(texture_maps.to_bytes(encoded)))
            image = bpy.data.images.load(str(path))
            image.colorspace_settings.name = "sRGB" if name == "color" else "Non-Color"
            image.pack()
            images[name] = image
    return images


class DistantCrown(OutpostBuilder):
    """Keep the branch centres and outer crown tips while simplifying their cross-sections."""

    def tube(self, rings, region, closed_loop=False):
        sides = len(rings[0])
        if region == "leather":
            return
        if region == "stone":
            rings = [[ring[j] for j in range(0, sides, 2)] for ring in rings]
        else:
            rings = [rings[0],rings[-1]]
            wanted = max(3,sides//2)
            rings = [[ring[j*sides//wanted] for j in range(wanted)] for ring in rings]
        super().tube(rings,region,closed_loop)


def build(recipe, distant=False):
    shape = recipe["sections"]["shape"]
    builder = DistantCrown() if distant else OutpostBuilder()
    _geometry(builder,shape,Random(recipe["seed"]))
    data = builder.finish()
    mesh = bpy.data.meshes.new("Broadleaf crown")
    data.to_mesh(mesh)
    data.free()
    for polygon in mesh.polygons:
        polygon.use_smooth = True
    maps = _pack_atlas(shape, recipe["seed"], distant)
    material = bake.runtime_material(maps)
    nodes = material.node_tree.nodes
    pigment = next(n for n in nodes if n.type == "TEX_IMAGE" and n.image == maps["color"])
    cutoff = nodes.new("ShaderNodeMath")
    cutoff.operation = "ROUND"
    material.node_tree.links.new(pigment.outputs["Alpha"], cutoff.inputs[0])
    material.node_tree.links.new(cutoff.outputs[0], nodes["Principled BSDF"].inputs["Alpha"])
    mesh.materials.append(material)
    body = bpy.data.objects.new(recipe["id"],mesh)
    root = bpy.data.objects.new("asset_root",None)
    for obj in (root,body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
