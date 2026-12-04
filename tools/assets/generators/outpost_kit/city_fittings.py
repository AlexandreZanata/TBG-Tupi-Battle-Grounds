"""City-era fittings for the three established buildings, using their original trimsheet."""



def _leaflet(b, x, y, z, width, height):
    b.prism(
        [
            (x - width / 2, z - height / 2),
            (x + width / 2, z - height / 2 + 0.03),
            (x + width / 2 - 0.015, z + height / 2),
            (x - width / 2, z + height / 2 - 0.04),
        ],
        y,
        y + 0.023,
        "rope",
    )


def lodge(b):
    # Cartographer's board fills the left porch bay, visible below its old eave.
    b.box((-2.01, -2.40, 1.80), (1.54, 0.12, 0.95), "timber")
    for x in (-2.73, -1.29):
        b.post((x, -2.39, 0.50), (x, -2.39, 2.30), 0.061, 0.052, "timber", sides=6, segments=1)
    _leaflet(b, -2.23, -2.478, 1.82, 0.76, 0.64)
    _leaflet(b, -1.60, -2.481, 1.88, 0.26, 0.43)
    for a, c in (
        ((-2.51, 1.70), (-2.39, 1.91)),
        ((-2.39, 1.91), (-2.20, 1.86)),
        ((-2.20, 1.86), (-2.02, 2.03)),
    ):
        b.post((a[0], -2.49, a[1]), (c[0], -2.49, c[1]), 0.017, 0.017, "leather", sides=5, segments=1)
    for x in (1.91, 2.12, 2.34):
        b.post((x, -1.78, 1.27), (x + 0.23, -2.07, 1.27), 0.058, 0.062, "rope", sides=8, segments=1)


def stable(b):
    # Hung saddle skirts and stirrup irons on a rack apart from the active central bay.
    for x in (2.04, 2.65):
        b.post((x, -0.85, 0.02), (x, -0.78, 0.94), 0.061, 0.050, "timber", sides=7, segments=1)
    b.post((1.87, -0.82, 1.01), (2.83, -0.82, 1.01), 0.13, 0.11, "leather", sides=9, segments=2, crook=0.1)
    for x in (2.08, 2.56):
        b.prism(
            [(x - 0.22, 1.11), (x + 0.20, 1.13), (x + 0.19, 0.77), (x + 0.04, 0.64), (x - 0.18, 0.72)],
            -1.01,
            -0.88,
            "leather",
        )
        b.post((x, -1.05, 0.78), (x, -1.05, 0.59), 0.025, 0.026, "iron", sides=6, segments=1)
        for dx in (-0.075, 0.075):
            b.post((x, -1.05, 0.6), (x + dx, -1.05, 0.48), 0.023, 0.020, "iron", sides=5, segments=1)
        b.box((x, -1.05, 0.46), (0.19, 0.07, 0.045), "iron")


def vault(b):
    # A stack of sealed ledger boxes and a riveted teller grille behind the strongbox.
    for i, (x, z, w) in enumerate(((-1.59, 0.81, 0.78), (-1.62, 1.31, 0.63), (1.48, 0.80, 0.75))):
        b.box((x, -0.23, z), (w, 0.59, 0.48), "planks")
        for dx in (-0.26, 0.26):
            b.box((x + dx, -0.23, z + 0.008), (0.055, 0.62, 0.51), "iron")
        b.box((x, 0.085, z + 0.009), (0.14, 0.043, 0.12), "sign")
    for i in range(7):
        x = -1.51 + i * 0.50
        b.post((x, -0.98, 1.59), (x, -0.98, 2.67), 0.030, 0.030, "iron", sides=6, segments=1)
    for z in (1.68, 2.54):
        b.box((0, -0.98, z), (3.23, 0.075, 0.075), "iron")
    b.barrel((1.94, -0.58, 0.86), 0.31, 0.70)
