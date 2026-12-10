"""Titan mesh and attachment checks under ART-007-I07 and ART-010-I02."""

from pathlib import Path
import unittest

import numpy as np

from validators.glb import Glb


ASSETS = Path(__file__).resolve().parents[3] / "assets"


def named_transforms(path):
    glb = Glb(path.read_bytes())
    poses = glb.world_matrices()
    return {
        node["name"]: np.array(poses[i]).reshape(4, 4, order="F")
        for i, node in enumerate(glb.nodes) if "name" in node
    }


def body_extent(path):
    glb = Glb(path.read_bytes())
    body = next(i for i, material in enumerate(glb.doc["materials"]) if "_CR_Skin" in material["name"])
    primitive = next(
        primitive for mesh in glb.doc["meshes"] for primitive in mesh["primitives"]
        if primitive["material"] == body
    )
    return glb.doc["accessors"][primitive["attributes"]["POSITION"]]


class TitanMountFitTests(unittest.TestCase):
    def test_saddle_treads_are_within_the_stock_explorer_leg_chain(self):
        # ART-007-I07: the apparent seat and both exported stirrups must be usable together.
        human = named_transforms(ASSETS / "characters/human_base/lod0.glb")
        seat_to_actor = np.linalg.inv(human["socket_seat"])
        for family in ("tyrannosaurus", "brontosaurus"):
            mount = named_transforms(ASSETS / f"creatures/{family}_mount/lod0.glb")
            saddle = named_transforms(ASSETS / f"equipment/{family}_saddle/lod0.glb")
            actor = mount["socket_rider"] @ seat_to_actor
            for side, socket in (("l", "left"), ("r", "right")):
                with self.subTest(family=family, side=side):
                    hip, knee, foot = [human[f"{bone}_{side}"][:3, 3] for bone in ("thigh", "shin", "foot")]
                    leg_length = np.linalg.norm(knee - hip) + np.linalg.norm(foot - knee)
                    ankle_target = (mount["socket_saddle"] @ saddle[f"socket_stirrup_{socket}"]
                                    @ np.array([0.0, 0.065, 0.0, 1.0]))[:3]
                    world_hip = (actor @ human[f"thigh_{side}"])[:3, 3]
                    self.assertLess(np.linalg.norm(world_hip - ankle_target), leg_length)

    def test_distance_mesh_keeps_the_brontosaurus_head_neck_and_tail(self):
        # ART-010-I02: LOD simplification retains the neck, torso and tail silhouette.
        for species, count in (("brontosaurus_mount", 3), ("ancestral_brontosaurus", 4)):
            folder = ASSETS / "creatures" / species
            close = body_extent(folder / "lod0.glb")
            for lod in range(1, count):
                with self.subTest(species=species, lod=lod):
                    distance = body_extent(folder / f"lod{lod}.glb")
                    for edge, sign in (("min", -1), ("max", 1)):
                        self.assertGreater(sign * distance[edge][2], 0.85 * sign * close[edge][2])
                    self.assertGreater(distance["max"][1], 0.85 * close["max"][1])
