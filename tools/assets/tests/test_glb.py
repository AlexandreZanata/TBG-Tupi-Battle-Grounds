"""The independent GLB checks must reject each structural defect they claim to catch (ART-012)."""

import copy
import json
import struct
import unittest

from factory.paths import ASSETS, CONFIG, LIMITS
from factory.templates import expectation
from validators import glb

BUDGET = CONFIG["budgets"]["fixture"]


def published(asset_id):
    return (ASSETS / "fixtures" / asset_id / "lod0.glb").read_bytes()


def repack(data, mutate):
    """Rewrite the JSON chunk of a GLB after applying `mutate` to its document."""
    size = struct.unpack_from("<I", data, 12)[0]
    document = json.loads(data[20 : 20 + size])
    mutate(document)
    text = json.dumps(document, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    rest = data[20 + size + (-size % 4) :]
    body = struct.pack("<I4s", len(text), b"JSON") + text + rest
    return b"glTF" + struct.pack("<II", 2, 12 + len(body)) + body


def node(document, name):
    return next(item for item in document["nodes"] if item.get("name") == name)


def codes(data, template, budget=BUDGET):
    return {item["code"] for item in glb.inspect(data, expectation(template), budget, LIMITS)[1]}


class HumanoidSeatTests(unittest.TestCase):
    def test_art007_i04_and_i07_reject_detached_seat_aliases(self):
        original = (ASSETS / "characters" / "human_base" / "lod0.glb").read_bytes()
        expected = expectation("humanoid_base_v1")

        def offset(doc, names):
            for name in names:
                item = node(doc, name)
                item["translation"][1] += 3.0

        for names in (("socket_saddle",), ("socket_seat", "socket_saddle")):
            with self.subTest(names=names):
                data = repack(original, lambda doc: offset(doc, names))
                findings = []
                glb._check_human_seat(glb.Glb(data), expected, 0, findings)
                self.assertEqual([f["code"] for f in findings], ["sockets.seat_contact"])


class OrientationProbe(unittest.TestCase):
    template = "probe_orientation_v1"

    def setUp(self):
        self.data = published("fixture_orientation_probe")

    def test_art011_i05_published_probe_matches_its_declared_axes(self):
        metrics, findings, checks = glb.inspect(self.data, expectation(self.template), BUDGET, LIMITS)
        self.assertEqual(findings, [])
        self.assertEqual(checks["orientation"], "passed")
        self.assertEqual(metrics["aabb"], {"min": [-0.1, -0.1, -0.1], "max": [0.5, 2.0, 1.0]})

    def test_art011_i05_a_front_marker_on_the_wrong_side_is_rejected(self):
        mutated = repack(self.data, lambda doc: node(doc, "probe_front").update(translation=[0.0, 0.0, -1.0]))
        self.assertEqual(codes(mutated, self.template), {"orientation.marker"})

    def test_art011_i05_swapped_up_and_front_axes_are_rejected(self):
        def swap(doc):
            node(doc, "probe_front").update(translation=[0.0, 1.0, 0.0])
            node(doc, "probe_up").update(translation=[0.0, 0.0, 2.0])
        self.assertEqual(codes(repack(self.data, swap), self.template), {"orientation.marker"})

    def test_art003_i01_a_mirrored_mesh_is_rejected_as_inverted(self):
        mutated = repack(self.data, lambda doc: node(doc, "body").update(scale=[-1.0, 1.0, 1.0]))
        self.assertEqual(codes(mutated, self.template), {"mesh.inverted", "orientation.bounds"})

    def test_art011_i02_a_transformed_root_is_rejected(self):
        mutated = repack(self.data, lambda doc: node(doc, "asset_root").update(rotation=[0.0, 1.0, 0.0, 0.0]))
        self.assertIn("orientation.root_transform", codes(mutated, self.template))

    def test_art011_i06_external_data_and_extensions_are_rejected(self):
        self.assertIn("glb.external_uri", codes(repack(self.data, lambda doc: doc["buffers"][0].update(uri="a.bin")),
                                                self.template))
        mutated = repack(self.data, lambda doc: doc.update(extensionsUsed=["KHR_draco_mesh_compression"]))
        self.assertIn("glb.extension", codes(mutated, self.template))

    def test_art010_budgets_and_truncated_files_are_rejected(self):
        tight = copy.deepcopy(BUDGET) | {"triangles": [10, 10, 10, 10]}
        self.assertEqual(codes(self.data, self.template, tight), {"budget.exceeded"})
        self.assertEqual(codes(self.data[:-8], self.template), {"glb.unreadable"})


class RigProbe(unittest.TestCase):
    template = "probe_rig_v1"

    def setUp(self):
        self.data = published("fixture_rig_probe")

    def test_published_probe_has_its_family_bones_clips_and_socket(self):
        metrics, findings, checks = glb.inspect(self.data, expectation(self.template), BUDGET, LIMITS)
        self.assertEqual(findings, [])
        self.assertEqual((metrics["bones"], metrics["sockets"]), (4, ["socket_tip"]))
        self.assertEqual(sorted(metrics["animations"]), ["Idle", "Wave"])
        self.assertEqual({checks[key] for key in ("rig", "animations", "sockets")}, {"passed"})

    def test_art005_a_renamed_joint_breaks_the_family_contract(self):
        mutated = repack(self.data, lambda doc: node(doc, "seg_03").update(name="seg_3"))
        self.assertEqual(codes(mutated, self.template), {"rig.bones", "sockets.missing"})

    def test_art006_clip_names_and_targets_are_exact(self):
        mutated = repack(self.data, lambda doc: doc["animations"][0].update(name="idle"))
        self.assertIn("animations.clips", codes(mutated, self.template))

        def animate_root(doc):
            root = next(i for i, item in enumerate(doc["nodes"]) if item.get("name") == "root")
            doc["animations"][0]["channels"][0]["target"]["node"] = root
        self.assertIn("animations.channel", codes(repack(self.data, animate_root), self.template))

    def test_art007_i03_sockets_keep_unit_scale(self):
        mutated = repack(self.data, lambda doc: node(doc, "socket_tip").update(scale=[2.0, 2.0, 2.0]))
        self.assertEqual(codes(mutated, self.template), {"sockets.scale"})


if __name__ == "__main__":
    unittest.main()
