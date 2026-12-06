"""Read, curate and register BodyParts3D surface meshes without importing materials."""

from collections import defaultdict
import csv
from pathlib import Path
import re
import zipfile

from mathutils import Vector


BONES = re.compile(
    r"(?:skull|mandible|hyoid bone|sternum|sacrum|coccyx|.* vertebra|"
    r"(?:left|right) (?:clavicle|scapula|hip bone|humerus|radius|ulna|femur|"
    r"patella|tibia|fibula|talus|calcaneus|scaphoid|lunate|triquetral|pisiform|"
    r"trapezium|trapezoid|capitate|hamate|cuboid bone|.* rib|"
    r".* costal cartilage|.* (?:metacarpal|metatarsal|cuneiform) bone)|"
    r".* phalanx of (?:left|right) .*|navicular bone of (?:left|right) foot)"
)

EYE_PARTS = {"left iris", "right iris", "left sclera", "right sclera"}
MUSCLE = re.compile(
    r"(?:left|right) (?:sternocleidomastoid|pectoralis major|deltoid|"
    r"biceps brachii|triceps brachii|brachialis|brachioradialis|"
    r"extensor digitorum|flexor carpi radialis|trapezius|latissimus dorsi|"
    r"serratus anterior|external oblique|rectus abdominis|"
    r"gluteus maximus|gluteus medius|sartorius|rectus femoris|"
    r"vastus lateralis|vastus medialis|vastus intermedius|adductor longus|"
    r"biceps femoris|semitendinosus|tibialis anterior|gastrocnemius|"
    r"lateral head of gastrocnemius|medial head of gastrocnemius|soleus|fibularis longus)|"
    r"(?:short|long|medial|lateral) head of (?:left|right) (?:biceps brachii|triceps brachii|biceps femoris|gastrocnemius)|"
    r"(?:clavicular|acromial|spinal|ascending|transverse|descending) part of (?:left|right) (?:deltoid|trapezius)"
)


def surface(data):
    """Read the position and polygon records of the archive's single-part OBJs."""
    points = []
    faces = []
    for line in data.decode("ascii", errors="ignore").splitlines():
        if line.startswith("v "):
            points.append(tuple(map(float, line.split()[1:4])))
        elif line.startswith("f "):
            face = [int(token.partition("/")[0]) for token in line.split()[1:]]
            faces.append(tuple(index - 1 if index > 0 else len(points) + index for index in face))
    if not points or not faces:
        raise ValueError("Missing OBJ vertices or faces")
    return points, faces


def bounds(points):
    """Return the opposite corners of a point set's bounding box."""
    xyz = tuple(zip(*points))
    return Vector(tuple(map(min, xyz))), Vector(tuple(map(max, xyz)))


def atlas_parts(pairs):
    """Select anatomical structures using the official FMA to element tables."""
    elements = {}
    concepts = defaultdict(set)
    for archive, catalog in pairs:
        with zipfile.ZipFile(archive) as data:
            for name in data.namelist():
                if name.endswith(".obj"):
                    elements.setdefault(Path(name).stem, (archive, name))
        with catalog.open(encoding="utf-8-sig") as source:
            for row in csv.DictReader(source, delimiter="\t"):
                name = row["name"].strip().lower()
                if name == "skin" or name in EYE_PARTS or BONES.fullmatch(name) or MUSCLE.fullmatch(name):
                    concepts[name].add(row["element file id"])
    skin_id = "FJ2810"
    skin = {"skin": [skin_id]}
    bones = {name: sorted(ids & elements.keys()) for name, ids in concepts.items() if BONES.fullmatch(name)}
    muscles = {name: sorted(ids & elements.keys()) for name, ids in concepts.items() if MUSCLE.fullmatch(name)}
    # The skull group in 4.0 also includes separate orbital soft-tissue surfaces.
    nonbone = {"FJ1282", "FJ1285", "FJ1286", "FJ1289", "FJ1297", "FJ1299", "FJ1305", "FJ1317",
               "FJ1320", "FJ1331", "FJ1336", "FJ1337", "FJ1340", "FJ1348", "FJ1350", "FJ1356",
               "FJ1368", "FJ1371", "FJ1382"}
    bones["skull"] = [item for item in bones["skull"] if item not in nonbone]
    eyes = {name: sorted(concepts[name] & elements.keys()) for name in EYE_PARTS}
    return elements, skin, bones, muscles, eyes


def read_layer(elements, groups):
    """Build one named part per concept and avoid repeated component surfaces."""
    result = {}
    used = set()
    archives = {}
    try:
        for part, ids in sorted(groups.items(), key=lambda item: (len(item[1]), item[0])):
            points = []
            faces = []
            components = []
            for identifier in ids:
                if identifier in used:
                    continue
                archive, member = elements[identifier]
                if archive not in archives:
                    archives[archive] = zipfile.ZipFile(archive)
                vertices, polygons = surface(archives[archive].read(member))
                offset = len(points)
                points.extend(vertices)
                faces.extend(tuple(index + offset for index in polygon) for polygon in polygons)
                components.append(identifier)
                used.add(identifier)
            if points:
                result[part] = points, faces, components
    finally:
        for archive in archives.values():
            archive.close()
    return result


def normalize_layers(skin, *layers):
    """Convert millimeters to meters and set the native atlas foot level to zero."""
    floor = bounds(skin["skin"][0])[0].z
    for layer in (skin, *layers):
        for name, (vertices, faces, ids) in layer.items():
            layer[name] = (
                [Vector((x * 0.001, (y + 73.0) * 0.001, (z - floor) * 0.001)) for x, y, z in vertices],
                faces,
                ids,
            )
