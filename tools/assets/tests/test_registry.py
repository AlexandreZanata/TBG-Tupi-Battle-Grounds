"""Registry schema v1 contract: strict parsing, safe paths and stable identity (ART-011)."""

import copy
import tempfile
import unittest
from pathlib import Path

from factory import registry
from factory.log import FactoryError

DIGEST = "ab" * 32


def sample():
    return {
        "schema_version": 1,
        "revision": 3,
        "retired": ["old_probe"],
        "assets": {
            "raptor_forest": {
                "type": "creature",
                "rig": "theropod_light_v1",
                "placeholder": False,
                "visual_review": "pending",
                "license": "LicenseRef-TBG-Visible-Attribution-1.0",
                "provenance": {"path": "creatures/raptor_forest/provenance.json", "sha256": DIGEST},
                "definitions": [{"kind": "creature", "id": "forest-creature"}],
                "lods": {"lod0": {"path": "creatures/raptor_forest/lod0.glb", "media_type": "model/gltf-binary",
                                  "bytes": 1024, "sha256": DIGEST, "triangles": 12}},
                "animations": {"idle": "Idle", "walk": "Walk"},
                "locomotion_mm_per_s": {"walk": 1400},
                "sockets": {"rider": "socket_rider"},
            }
        },
    }


def codes(document):
    return {item["code"] for item in registry.validate(document)}


class RegistryContract(unittest.TestCase):
    def test_valid_registry_has_no_findings_and_round_trips_canonically(self):
        document = sample()
        self.assertEqual(registry.validate(document), [])
        raw = registry.render_canonical(document)
        self.assertEqual(registry.render_canonical(registry.parse_strict(raw)), raw)

    def test_art011_i09_duplicate_keys_are_rejected_at_every_depth(self):
        for raw in (b'{"assets": {"a": 1, "a": 2}}', b'{"schema_version": 1, "schema_version": 1}'):
            with self.assertRaises(FactoryError) as caught:
                registry.parse_strict(raw)
            self.assertEqual(caught.exception.code, "json.malformed")

    def test_art011_i09_unknown_version_and_fields_reject_the_registry(self):
        document = sample()
        document["schema_version"] = 2
        self.assertEqual(codes(document), {"registry.unsupported_version"})
        document = sample()
        document["assets"]["raptor_forest"]["script"] = "run.py"
        self.assertEqual(codes(document), {"registry.unknown_field"})

    def test_art011_i08_paths_stay_inside_the_asset_directory(self):
        for path in ("../secrets/lod0.glb", "/etc/lod0.glb", "creatures/other/lod0.glb",
                     "creatures\\raptor_forest\\lod0.glb", "https://example.test/lod0.glb"):
            document = sample()
            document["assets"]["raptor_forest"]["lods"]["lod0"]["path"] = path
            self.assertIn("registry.unsafe_path", codes(document), path)

    def test_art011_i11_ids_follow_the_grammar_and_retired_ids_stay_reserved(self):
        document = sample()
        document["assets"]["Raptor-Forest"] = document["assets"].pop("raptor_forest")
        self.assertIn("registry.invalid_id", codes(document))
        document = sample()
        document["assets"]["old_probe"] = copy.deepcopy(document["assets"]["raptor_forest"])
        self.assertIn("registry.retired_id", codes(document))

    def test_art011_i10_a_gameplay_definition_binds_to_one_asset(self):
        document = sample()
        twin = copy.deepcopy(document["assets"]["raptor_forest"])
        twin["provenance"]["path"] = "creatures/raptor_twin/provenance.json"
        twin["lods"]["lod0"]["path"] = "creatures/raptor_twin/lod0.glb"
        document["assets"]["raptor_twin"] = twin
        self.assertEqual(codes(document), {"registry.dangling_reference"})

    def test_art011_i10_bindings_must_exist_in_the_gameplay_catalog(self):
        document = sample()
        self.assertEqual(registry.validate_bindings(document), [])
        document["assets"]["raptor_forest"]["definitions"][0]["id"] = "missing-creature"
        self.assertEqual(registry.validate_bindings(document)[0]["code"], "registry.dangling_reference")

    def test_art011_i08_files_must_match_recorded_size_and_hash(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            folder = root / "creatures" / "raptor_forest"
            folder.mkdir(parents=True)
            (folder / "lod0.glb").write_bytes(b"glTF" + b"\0" * 1020)
            (folder / "provenance.json").write_bytes(b"{}\n")
            document = sample()
            entry = document["assets"]["raptor_forest"]
            entry["lods"]["lod0"]["sha256"] = registry.file_digest(folder / "lod0.glb")
            entry["provenance"]["sha256"] = registry.file_digest(folder / "provenance.json")
            self.assertEqual(registry.validate_files(document, root), [])
            (folder / "lod0.glb").write_bytes(b"glTF" + b"\1" * 1020)
            self.assertEqual(registry.validate_files(document, root)[0]["code"], "asset.hash_mismatch")
            (folder / "lod0.glb").unlink()
            self.assertEqual(registry.validate_files(document, root)[0]["code"], "asset.file_missing")

    def test_published_registry_is_canonical_and_matches_its_files(self):
        document = registry.load()
        self.assertEqual(registry.REGISTRY.read_bytes(), registry.render_canonical(document))
        self.assertEqual(registry.validate_files(document) + registry.validate_bindings(document), [])


if __name__ == "__main__":
    unittest.main()


class SharedVectors(unittest.TestCase):
    def test_art011_i09_the_factory_classifies_every_shared_vector_as_recorded(self):
        import json

        from tests import registry_vectors

        self.assertEqual(registry_vectors.VECTORS.read_bytes(), registry_vectors.build(),
                         "run: python3 -m tests.registry_vectors (from tools/assets)")
        for vector in json.loads(registry_vectors.VECTORS.read_bytes()):
            try:
                found = codes(registry.parse_strict(vector["text"].encode("ascii"))) or {"ok"}
            except FactoryError as error:
                found = {error.code}
            self.assertEqual(found, {vector["expect"]}, vector["name"])
