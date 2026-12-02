"""Build a roost track impression and a compact expedition hearth with a carved trail post."""

from math import cos, sin, tau

import numpy as np


def toe(mesh, pos, angle, length, width, depth, region):
    cx, cy = pos
    rings = []
    for lift, span in ((0, .92), (.16, 1), (.93, .95), (1.0, .86)):
        ring = []
        for j in range(12):
            a = tau * j / 12
            lateral = width * span * cos(a) * (1 - .36 * sin(a))
            forward = length * span * sin(a)
            ring.append((cx + lateral * cos(angle) + forward * sin(angle),
                         cy + forward * cos(angle) - lateral * sin(angle), depth * lift))
        rings.append(ring)
    mesh.tube(rings, region)


def track(mesh, rng):
    for a, length in ((-.64,.126), (0,.173), (.67,.130)):
        toe(mesh, (.093 * sin(a), .116 * cos(a)), a, length, .027, .012, "stone")
    toe(mesh, (0,-.036), -.01, .084, .060, .010, "stone")


def hearth(mesh, rng):
    for i in range(12):
        angle = tau * i/12 + rng.uniform(-.04,.04)
        x,y = -.13 + .51*cos(angle), .43*sin(angle)
        levels = ((-.04,.80),(.035,1.0),(.134,.85),(.170,.45))
        rings = [[(x + span*.15*cos(tau*j/8 + angle), y + span*.11*sin(tau*j/8 + angle),
                   h + .015*sin(tau*j/8)) for j in range(8)] for h,span in levels]
        mesh.tube(rings, "stone")
    for j in range(5):
        a = tau*j/5
        mesh.post((-.13+.40*cos(a),.32*sin(a),.040),(-.13-.12*cos(a),-.12*sin(a),.16),
                  .070,.048,"timber",sides=8)
    # Split coals have warm oxidized edges and ash-crusted interiors.
    for i in range(16):
        x,y = rng.uniform(-.35,.08), rng.uniform(-.20,.20)
        rings = [[(x+s*.058*cos(tau*j/7), y+s*.043*sin(tau*j/7), z)
                 for j in range(7)] for s,z in ((.68,.019),(1,.041),(.56,.066))]
        mesh.tube(rings, "iron")
    # A notched beaked effigy is lashed to its marker, clear of the stone ring.
    x,y=.60,.10
    mesh.post((x,y,-.04),(x-.035,y,1.48),.079,.045,"timber",sides=9)
    for z,r in ((.40,.087),(.44,.09),(1.0,.070),(1.045,.072)):
        mesh.post((x-.02,y,z),(x-.02,y,z+.029),r,r,"rope",sides=9)
    mesh.box((x-.035,y,1.30),(.255,.080,.24),"planks",taper_top=.55)
    mesh.post((x-.01,y,1.39),(x+.25,y,1.32),.071,.009,"sign",sides=6)
    for side in (-1,1):
        mesh.post((x-.035,y,1.28),(x-.03+side*.22,y+.02,1.46),.065,.014,"planks",sides=6)


def paint(name, x, y, clouds, grain, noise):
    if name == "roost_track":
        return np.array([.24,.185,.135]) * (.92+.16*clouds+noise)[...,None]
    stone = np.array([.44,.42,.36]) * (.89+.13*clouds+noise)[...,None]
    stone += np.maximum(0,clouds-.45)[...,None]*[.04,.08,.015]
    wood = np.array([.29,.20,.133]) * grain[...,None]
    wood = np.where((x>.34)[...,None], np.array([.59,.38,.21]) * grain[...,None], wood)
    trim = np.where((x>.72)[...,None],
                    np.array([.79,.29,.065])*(.70+.27*clouds+noise)[...,None],
                    np.array([.67,.53,.31])*grain[...,None])
    return np.where((y>.50)[...,None], wood, np.where((x<.34)[...,None],stone,trim))
