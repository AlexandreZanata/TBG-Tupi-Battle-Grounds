"""Named rest-pose stations for the light theropod family (ART-002)."""

# Station name, longitudinal center, elevation, half width and half height.
# The first three collar and hip stations also bound the welded limb roots.
SPINE = (
    ("snout_tip", -1.27, 1.48, .035, .052),
    ("snout", -1.19, 1.46, .105, .092),
    ("jaw_front", -1.06, 1.46, .130, .122),
    ("jaw_hinge", -.89, 1.51, .162, .170),
    ("skull_base", -.74, 1.53, .149, .184),
    ("neck_high", -.62, 1.46, .118, .145),
    ("neck_mid", -.55, 1.31, .112, .143),
    ("neck_low", -.45, 1.20, .137, .178),
    ("collar_front", -.34, 1.11, .176, .213),
    ("shoulder", -.22, 1.07, .228, .248),
    ("collar_back", -.10, 1.05, .249, .280),
    ("ribcage", .07, 1.07, .280, .294),
    ("hip_front", .22, 1.09, .297, .283),
    ("hip", .38, 1.10, .295, .267),
    ("hip_back", .54, 1.13, .234, .213),
    ("tail_root", .70, 1.18, .148, .148),
    ("tail_base", .90, 1.20, .110, .109),
    ("tail_lower", 1.15, 1.21, .082, .079),
    ("tail_mid", 1.44, 1.19, .059, .053),
    ("tail_upper", 1.72, 1.16, .041, .034),
    ("tail_sweep", 1.96, 1.14, .025, .023),
    ("tail_tip", 2.16, 1.17, .008, .010),
)

# Side-specific paths use positive X as anatomical left. Every named joint
# has flanking stations for deformation without adapting topology to a preset.
LEG = (
    ("thigh", .299, .327, .805, .135, .163),
    ("knee_high", .331, .173, .647, .106, .127),
    ("knee", .343, .117, .584, .094, .115),
    ("knee_low", .343, .142, .513, .078, .097),
    ("shin", .339, .280, .386, .069, .077),
    ("ankle_high", .335, .407, .261, .061, .067),
    ("ankle", .335, .432, .212, .060, .070),
    ("ankle_low", .335, .407, .166, .056, .070),
    ("foot_high", .337, .344, .116, .065, .077),
    ("foot", .340, .288, .078, .086, .137),
    ("toes", .341, .242, .043, .089, .139),
)

ARM = (
    ("upper_arm", .226, -.238, .825, .071, .088),
    ("elbow_high", .246, -.267, .737, .057, .065),
    ("elbow", .250, -.291, .704, .052, .061),
    ("elbow_low", .253, -.321, .676, .046, .058),
    ("wrist_high", .255, -.384, .633, .041, .055),
    ("wrist", .256, -.412, .614, .039, .053),
    ("wrist_low", .254, -.440, .600, .037, .049),
    ("fingers", .253, -.471, .593, .031, .039),
)


def spine_stations(anatomy):
    """Resolve width, skull, neck, tail and leg proportions in authoring space."""
    for index, (name, y, z, width, depth) in enumerate(SPINE):
        if index < 5:
            head = anatomy["head_scale"]
            y = -.62 + (y + .62) * head
            z = 1.46 + (z - 1.46) * head
            width, depth = width * head, depth * head
        if index < 8:
            y = -.34 + (y + .34) * anatomy["neck_length_scale"]
        if index > 14:
            y = .54 + (y - .54) * anatomy["tail_length_scale"]
        z += 0.30 * (anatomy["leg_length_scale"] - 1.0)
        yield name, (0, y, z), width * anatomy["body_width_scale"], depth


def limb_stations(chain, anatomy, side):
    """Resolve the shared limb center and cross sections for a mirrored pair."""
    width = anatomy["body_width_scale"]
    legs = anatomy["leg_length_scale"]
    for name, x, y, z, across, length in chain:
        if chain is LEG:
            z += 0.30 * (legs - 1.0) * max(0.0, z - .08) / .725
        else:
            z += 0.30 * (legs - 1.0)
        yield name, (side * x * width, y, z), across * width, length
