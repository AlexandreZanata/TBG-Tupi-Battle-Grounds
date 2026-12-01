"""The rider's seat on the light theropod mount (AF07, ART-007).

Shared, engine-free numbers for three generators: the raptor places its
`socket_saddle` and `socket_rider` from them, the saddle is shaped to the
measured back, and the rider's mounted clips straddle the same back.

Authoring space is Blender's: +Z up, front toward -Y, the animal's left
toward +X (glTF +X). A rider mounts from the left, like a horse.
"""

# The saddle sits this far along spine_01, from the hip toward the chest.
SEAT_ALONG = 0.37
# The seat surface stands this high above the saddle's attachment point.
SADDLE_SEAT_M = 0.055
# A rider stands this far to the mount's left of the seat to climb on (S).
MOUNT_SIDE_M = 0.85

# The back of raptor_forest at the saddle (scale 1), measured on the built
# mesh: the top of the back at the seat station sits `BACK_TOP_M` above the
# ground, and the cross-section is close to an ellipse of half width
# `BARREL_HALF_WIDTH_M` whose top half is `BARREL_UPPER_M` tall; below its
# widest line the belly closes `BARREL_LOWER_M` further down.
BACK_TOP_M = 1.425
BARREL_HALF_WIDTH_M = 0.25
BARREL_UPPER_M = 0.40
BARREL_LOWER_M = 0.25
# The height of `socket_rider` above the ground at rest, scale 1 (H_ref):
# the attachment point sits on the back, the seat `SADDLE_SEAT_M` higher.
SEAT_HEIGHT_M = BACK_TOP_M + SADDLE_SEAT_M
