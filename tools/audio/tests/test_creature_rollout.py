"""Check that creature promotion preserves the released ambience."""

import hashlib
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from game_bank import catalogue, rollout


class CreatureRolloutTest(unittest.TestCase):
    def test_install_rejects_changed_ambience_before_replacing_creatures(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            shipped = root / "shipped"
            staging = root / "staging"
            creature_path = "sfx/creatures/raptor_call_01.ogg"
            ambience_path = "ambient/forest.ogg"
            ambience = b"released ambience"
            old_creature = b"old call"
            new_creature = b"procedural call"

            files = [(shipped / ambience_path, ambience), (shipped / creature_path, old_creature),
                     (staging / "audio" / creature_path, new_creature)]
            for path, content in files:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(content)

            creature = {"id": "call", "path": creature_path, "sha256": hashlib.sha256(old_creature).hexdigest()}
            forest = {"id": "forest", "path": ambience_path, "sha256": hashlib.sha256(ambience).hexdigest()}
            shipped_manifest = {"schema_version": 2, "assets": [creature, forest]}
            shipped_registry = {"call": {}, "forest": {"origin": "release"}}
            registry = shipped / "registry.json"
            catalogue.write(shipped / "manifest.json", shipped_manifest)
            catalogue.write(registry, shipped_registry)

            sha256 = hashlib.sha256(new_creature).hexdigest()
            revised = {**creature, "sha256": sha256, "generator_mode": catalogue.MODE,
                       "size_bytes": len(new_creature)}
            receipt = {"origin": catalogue.ORIGIN, "sources": [], "external_samples": [],
                       "ai_models": [], "sha256": sha256}
            catalogue.write(staging / "audio/manifest.json", {**shipped_manifest, "assets": [revised, forest]})
            catalogue.write(staging / "registry.json", {**shipped_registry, "call": receipt})

            with patch.multiple(rollout, ASSETS=shipped, REGISTRY=registry), patch.object(
                catalogue, "game_inputs", return_value=(shipped_manifest, shipped_registry, [])
            ):
                (shipped / ambience_path).write_bytes(b"changed ambience")
                with self.assertRaisesRegex(ValueError, "out-of-scope audio changed: forest"):
                    rollout.install(staging)
                self.assertEqual((shipped / creature_path).read_bytes(), old_creature)
                self.assertEqual(catalogue.read(registry), shipped_registry)

                (shipped / ambience_path).write_bytes(ambience)
                self.assertEqual(rollout.install(staging), (1, 1))
                self.assertEqual((shipped / ambience_path).read_bytes(), ambience)
                self.assertEqual((shipped / creature_path).read_bytes(), new_creature)
