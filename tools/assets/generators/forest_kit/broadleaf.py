"""Build buttressed broadleaf trees with forked boughs and staggered leaf sprays."""

from math import cos, radians, sin, tan, tau
from random import Random

import bpy
import numpy as np
from mathutils import Vector

from generators.outpost_kit.builder import OutpostBuilder
from generators.sculpt import bake


def _foliage(mesh, center, axis, side, size, rng):
    # Overlapping crowns taper downwind; uneven leaf fans break the sky-facing edge.
    outline = [rng.uniform(0.74, 1.20) * (1.0 if i % 2 else 0.70) for i in range(12)]
    rings = []
    for scale, elevation in ((0.29, -0.17), (1.0, 0.00), (0.61, 0.22)):
        ring = []
        for n, spread in enumerate(outline):
            a = n * tau / len(outline)
            offset = axis * (cos(a) * spread + 0.08) + side * (sin(a) * spread * 0.70)
            z = elevation + 0.16 * cos(a) - 0.13 * abs(sin(a))
            ring.append(center + size * (scale * offset + Vector((0, 0, z))))
        rings.append(ring)
    mesh.tube(rings, "stone")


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
    # Individual overlapping leaf-shaped cells catch highlights on one margin.
    row = np.floor(y*70)
    u = (x*85 + row*0.43 + 0.24*np.sin(y*31)) % 1 - 0.5
    v = (y*70 + 0.12*np.sin(x*28)) % 1 - 0.5
    shape_mask = np.maximum(0, 1 - (u*u*4.2 + (v+u*0.31)**2*6.0))
    crown = np.clip(0.44 + 0.23*np.sin(x*19+y*13) + 0.18*np.cos(y*32-x*10),0,1)
    fiber = np.sin(x*740 + 4.2*np.sin(y*32 + x*7))
    crack = np.maximum(0, fiber-0.72)
    bark = np.array(bake.color(shape,"bark")[:3])
    leaf = np.array(bake.color(shape,"leaf")[:3])
    tip = np.array(bake.color(shape,"leaf_alt")[:3]) * np.array([1.15,1.07,0.88])
    leafy = y < 0.50
    blend = np.clip(crown*0.60 + shape_mask*0.42 + grain,0,1)[...,None]
    foliage = leaf*(1-blend) + tip*blend
    wood = bark * (0.84 + 0.19*fiber + 0.30*crown - 0.52*crack + grain)[...,None]
    color = np.where(leafy[...,None], foliage, wood)
    height = np.where(leafy, shape_mask*0.36 + grain, 0.30*fiber - crack + grain)
    dy,dx = np.gradient(height)
    normal = np.stack((-dx*1.35,-dy*1.35,np.ones_like(x)),axis=-1)
    normal = normal / np.linalg.norm(normal,axis=-1,keepdims=True)*0.5+0.5
    orm = np.stack((np.where(leafy,0.80+0.18*shape_mask,0.94-0.30*crack),
                    np.where(leafy,0.77-0.15*shape_mask,0.85+0.09*crack),np.zeros_like(x)),axis=-1)
    return {name: np.dstack((np.clip(a,0,1),np.ones_like(x))) for name,a in (
        ("color",color),("normal",normal),("orm",orm))}


class DistantCrown(OutpostBuilder):
    """Keep the branch centres and outer crown tips while simplifying their cross-sections."""

    def tube(self, rings, region, closed_loop=False):
        sides = len(rings[0])
        if region == "stone":
            rings = [[ring[j] for j in range(1,sides,2)] for ring in rings]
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
    maps = {}
    for name,pixels in _maps(shape,recipe["seed"]).items():
        image = bake.new_image(name,len(pixels),"sRGB" if name=="color" else "Non-Color")
        if distant:
            pixels = pixels.reshape(256,2,256,2,4).mean(axis=(1,3))
            image.scale(256,256)
        bake.store(image,pixels)
        maps[name] = image
    mesh.materials.append(bake.runtime_material(maps))
    bake.pack(maps)
    body = bpy.data.objects.new(recipe["id"],mesh)
    root = bpy.data.objects.new("asset_root",None)
    for obj in (root,body):
        bpy.context.collection.objects.link(obj)
    body.parent = root
