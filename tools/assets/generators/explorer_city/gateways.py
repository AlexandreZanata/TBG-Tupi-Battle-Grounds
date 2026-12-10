"""Open desert gateways (ADR-0065) aligned to the veil, jewels and plaque.

Coordinate convention: Blender Z-up, front face toward -Y (glTF +Z after export).
- Keep the 8.10 m road prism open to the sky at every LOD.
- Left pylon core recess near (-5.35, -0.95, 3.24); right near (+5.50, -0.95, 2.78).
- Destination plaque backing on the right pier at (+5.66, -1.24, 1.39).
"""

from math import cos, pi, sin

def _rubble(b, x, side, palette):
    """Scatter broken masonry against the outer buttress."""
    for i in range(3 if b.middle else 1):
        at = x + side * (1.15 + 0.31 * i)
        z = 0.14 + 0.05 * (i % 2)
        b.box((at, (-1) ** i * 0.63, z), (0.48, 0.58, 2 * z), palette[i % len(palette)])


def _medallion(b, x, z, y, radius, mat):
    sides = 14 if b.close else 10
    outline = [(x + radius * cos(2 * pi * i / sides), z + radius * sin(2 * pi * i / sides))
               for i in range(sides)]
    b.prism(outline, y - 0.05, y + 0.05, mat)


def _plaque_backing(b, base_mat, trim_mat):
    """Backing pedestal behind lettering.rs's localized destination sign at (+5.66, -1.30, 1.39)."""
    b.box((5.66, -1.16, 1.39), (2.46, 0.20, 0.62), base_mat)
    if b.middle:
        for z in (1.08, 1.70):
            b.box((5.66, -1.22, z), (2.56, 0.14, 0.08), trim_mat)


def gateway_scorched_obsidian(b):
    """Volcanic obsidian & glowing magma-fissure gateway for Scorched Badlands."""
    # Broad charred basalt plinths on both sides (leaving center road flat and open)
    for sx, cx, h in ((-1.0, -5.35, 6.2), (1.0, 5.50, 5.9)):
        b.box((cx + sx * 0.12, 0.0, 0.25), (2.65, 2.35, 0.95), "slate")
        b.box((cx, 0.0, h * 0.5), (1.95, 1.75, h), "pitch")
        # Stepped volcanic basalt buttresses
        b.box((cx + sx * 0.95, 0.0, 1.95), (0.95, 1.45, 3.90), "slate")
        # Glowing ember magma veins along inner & front faces
        b.box((cx - sx * 0.96, 0.0, 3.05), (0.14, 0.44, 4.40), "amber")
        b.box((cx, -0.88, 3.00), (0.34, 0.14, 2.60), "amber")
        # Forged bronze/iron binding collars
        if b.middle:
            for z in (1.85, 4.55):
                b.box((cx, 0.0, z), (2.10, 1.88, 0.22), "bronze")
        # Jagged volcanic twin spires atop each pier
        b.prism(
            [(cx - 0.85, h - 0.1), (cx + 0.85, h - 0.1), (cx + sx * 0.35, h + 2.35), (cx - sx * 0.45, h + 1.55)],
            -0.78,
            0.78,
            "pitch",
        )
        if b.close:
            b.prism(
                [(cx - 0.22, h), (cx + 0.22, h), (cx + sx * 0.12, h + 1.65)],
                -0.84,
                0.84,
                "madder",
            )
        _rubble(b, cx, sx, ("slate", "madder", "pitch"))
    _plaque_backing(b, "pitch", "bronze")


def gateway_sand_sandstone(b):
    """Sun-carved golden sandstone obelisk & solar-disc gateway for Sand Desert."""
    for sx, cx, h in ((-1.0, -5.35, 6.4), (1.0, 5.50, 6.1)):
        # Stepped desert sandstone temple base
        b.box((cx + sx * 0.18, 0.0, 0.30), (2.75, 2.35, 1.05), "ochre")
        # Tapered sandstone obelisk pylon
        b.prism(
            [(cx - 1.12, 0.70), (cx + 1.12, 0.70), (cx + 0.82, h), (cx - 0.82, h)],
            -0.90,
            0.90,
            "ochre",
        )
        # Sun-bleached limestone bands & terracotta decorative frieze
        if b.middle:
            for z in (2.05, 4.25, h - 0.35):
                b.box((cx, 0.0, z), (2.15, 1.92, 0.28), "linen")
            b.box((cx, -0.92, 3.15), (0.72, 0.14, 1.35), "pot")
        # Pyramidion obelisk cap
        b.prism([(cx - 0.92, h), (cx + 0.92, h), (cx, h + 1.65)], -0.88, 0.88, "linen")
        # Sun-bleached desert fossil ribs curving beside outer base
        if b.close:
            for k in range(3):
                rz = 0.65 + k * 0.58
                b.path(
                    [
                        (cx + sx * 1.10, -0.55 + k * 0.45, rz),
                        (cx + sx * 1.65, -0.60 + k * 0.45, rz + 0.55),
                        (cx + sx * 1.35, -0.55 + k * 0.45, rz + 1.25),
                    ],
                    [0.14, 0.11, 0.05],
                    "bone",
                )
        # The solar disc crowns each obelisk independently.
        _medallion(b, cx, h - 0.88, -0.95, 0.69, "bronze")
        _medallion(b, cx, h - 0.88, -1.03, 0.43, "amber")
        _rubble(b, cx, sx, ("bone", "pot", "ochre"))
    _plaque_backing(b, "pot", "linen")


def gateway_frozen_glacier(b):
    """Glacial ice-crystal spire & frost-slate monolith gateway for Frozen Desert."""
    for sx, cx, h in ((-1.0, -5.35, 6.3), (1.0, 5.50, 6.0)):
        # Frost-rimed dark slate base boulders
        b.box((cx + sx * 0.18, 0.0, 0.35), (2.75, 2.35, 1.15), "slate")
        # Deep arctic blue glacial pillar
        b.box((cx, 0.0, h * 0.52), (1.88, 1.72, h - 0.4), "bluepot")
        # Faceted translucent-look quartz ice crystals jutting outward and upward
        b.prism(
            [(cx - 0.85, h - 0.3), (cx + 0.85, h - 0.3), (cx + sx * 0.25, h + 2.55), (cx - sx * 0.55, h + 1.85)],
            -0.74,
            0.74,
            "quartz",
        )
        b.prism(
            [(cx + sx * 0.65, 1.20), (cx + sx * 1.75, 1.45), (cx + sx * 1.45, 4.30), (cx + sx * 0.60, 3.80)],
            -0.62,
            0.62,
            "quartz",
        )
        # Snowdrift cap & patina runic frost bands
        b.box((cx, 0.0, h - 0.15), (2.25, 1.98, 0.38), "linen")
        if b.middle:
            b.box((cx, -0.88, 3.05), (0.48, 0.14, 1.85), "patina")
        if b.middle:
            # Icicles hang from each pylon's cap, clear of the road and lettering.
            for i in (-1, 0, 1):
                ix = cx + 0.32 * i
                b.prism([(ix - 0.10, h - 0.23), (ix + 0.12, h - 0.23),
                         (ix + 0.035, h - 0.74 + 0.13 * abs(i))], -1.02, -0.87, "quartz")
        _rubble(b, cx, sx, ("quartz", "slate", "linen"))
    _plaque_backing(b, "slate", "quartz")
