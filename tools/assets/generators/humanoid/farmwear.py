"""Original field, granary and wagon clothing sculpted in the human rig's rest coordinates."""

from generators.sculpt.bake import color
from .flesh import _blob, _cone


FRONT = (0.0, -1.0, 0.0)


def _strap(points, radius, bones):
    """A flat strap through surface points: its section is wide across the chest and thin along `FRONT`."""
    return [_cone(a, b, radius, radius, bones, k=.008, aspect=(.45, 1.2), up=FRONT)
            for a, b in zip(points, points[1:])]


def masses(style, tailored=False, female=0.0):
    """`tailored` places chest gear on the anatomical pilot, which is slimmer than the legacy torso,
    and leaves the head to the pilot's own hat patches. Over a female bust the bib and its straps
    stand forward so they lie on the bust instead of sinking into it."""
    head = ("head",)
    chest = ("spine_02", "spine_03")
    hips = ("pelvis",)
    if style == 3:
        # A woven sun hat with a domed crown, broad brim and raised band.
        field = [
            _blob((0, .010, 1.712), (.115, .132, .096), head, k=.009),
            _blob((0, -.012, 1.681), (.212, .197, .026), head, k=.006),
            _blob((0, .008, 1.703), (.119, .136, .024), head, k=.005),
            _blob((-.132, .015, 1.010), (.065, .057, .085), hips, k=.010),
            _blob((.095, -.103, 1.192), (.041, .015, .060), chest, k=.006),
        ]
        if not tailored:
            return field
        # The patch pocket is sewn flat to the left chest, tilted with the ribs under it.
        return [field[3], _blob((.0934, -.060, 1.193), (.040, .011, .056), chest, axis=(.33, -.93, -.16), k=.006)]
    if style == 4:
        # Crossed apron straps and pockets follow the torso; the rolled ledger sits at the hip.
        apron = [
            _blob((0, -.109, 1.170), (.127, .032, .172), chest, k=.015),
            _blob((0, -.090, .975), (.142, .038, .095), hips, k=.013),
            _blob((0, .104, 1.606), (.079, .079, .066), head, k=.010),
        ]
        if tailored:
            # The bib hangs flat a finger off the chest instead of ballooning in front of it.
            apron[0] = _blob((0, -.087 - .008 * female, 1.170), (.127, .022, .172), chest, k=.015)
            # The pilot storekeeper's bun is a coiled hair patch (survivor.hair).
            del apron[2]
        for sign in (-1, 1):
            if tailored:
                apron += _strap([(sign*.104, -.058, 1.40), (sign*.085, -.079 - .016 * female, 1.32),
                                 (sign*.066, -.090 - .024 * female, 1.245)], .018, chest)
            else:
                apron.append(_cone((sign*.104, -.089, 1.40),(sign*.063,-.125,1.236),.019,.023,chest,k=.005))
            apron.append(_blob((sign*.071,-.127,1.031),(.047,.024,.043),hips,k=.007))
        return apron
    # A driver's turned cap with a visor, high collar, shoulder yoke and strapped rear satchel.
    driver = [
        _blob((0, .010, 1.709), (.109, .127, .069), head, k=.010),
        _blob((0, -.098, 1.681), (.102,.080,.017), head, k=.004),
        _blob((0,.012,1.455),(.115,.110,.050),chest,k=.012),
        _blob((0,.117,1.184),(.139,.066,.126),chest,k=.008),
        _blob((-.137,.005,.981),(.054,.043,.062),hips,k=.012),
        _cone((.137,-.103,1.397),(-.119,-.116,1.025),.020,.022,chest,k=.008),
    ]
    if not tailored:
        return driver
    # The satchel strap follows the chest from the left shoulder to the right hip.
    return driver[2:5] + _strap([(.137, -.045, 1.397), (.073, -.078, 1.304), (.009, -.088, 1.211),
                                 (-.055, -.084, 1.118), (-.119, -.056, 1.025)], .020, chest)


def surface(n, style, base, coords, x, y, z, appearance, bandolier, grain):
    """Reference-metre farm clothing paint; returns the colour and its leather and woven masks."""
    cloth, trim, leather = (color(appearance, name) for name in ("tunic", "pattern", "leather"))
    def band(value, low, high, edge=.004):
        return n.math("MULTIPLY", n.ramp(value, low-edge, low), n.ramp(value, high+edge, high))
    def multiply(a, b):
        return n.math("MULTIPLY", a, b)
    torso = band(z, .94, 1.45)
    if style == 3:
        # Indigo field shirt, woven crown, chest placket and a dark leather hatband.
        straw = n.mix(multiply(grain,.55), trim, cloth)
        hat = n.ramp(z, 1.670, 1.681)
        base = n.mix(hat, base, straw)
        hatband = band(z,1.693,1.709)
        base = n.mix(hatband,base,leather)
        placket = multiply(torso,multiply(band(x,-.014,.014),n.ramp(y,-.081,-.11)))
        return n.mix(placket,base,trim), hatband, n.math("MAXIMUM", hat, placket)
    if style == 4:
        apron = multiply(band(z,.896,1.315),multiply(band(x,-.130,.130),n.ramp(y,-.07,-.095)))
        dyed = n.mix(multiply(grain,.43), leather, trim)
        base = n.mix(apron,base,dyed)
        seam = multiply(apron,band(z,1.04,1.055))
        return n.mix(seam,base,cloth), apron, seam
    yoke = multiply(band(z,1.26,1.44),band(x,-.28,.28))
    base = n.mix(yoke,base,trim)
    cap = n.ramp(z,1.668,1.684)
    base = n.mix(cap,base,leather)
    strap = multiply(bandolier,torso)
    return n.mix(strap,base,leather), n.math("MAXIMUM", cap, strap), yoke
