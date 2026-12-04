"""Check the pilot's waveforms, reproducibility and isolated candidate storage."""

import tempfile
import unittest
from concurrent.futures import ThreadPoolExecutor
from dataclasses import replace
from pathlib import Path

import numpy as np

from factory.paths import ASSETS, RATE
from procedural import effects, quality, specs, store, voice


class SynthesisTest(unittest.TestCase):
    def test_voice_behaviors_are_reproducible_and_distinct(self):
        for target, events in voice.SPECIES.items():
            for behavior in events:
                variants = []
                for method in voice.METHODS:
                    with self.subTest(target=target, behavior=behavior, method=method):
                        first = voice.render_species(target, behavior, 61, method, RATE)
                        same = voice.render_species(target, behavior, 61, method, RATE)
                        self.assertTrue(np.array_equal(first, same))
                        self.assertEqual(quality.checked_array(first, 1).ndim, 1)
                        self.assertLess(float(np.max(np.abs(first))), 1.0)
                        for other in variants:
                            frames = min(len(other), len(first))
                            a, b = other[:frames], first[:frames]
                            cosine = abs(np.dot(a, b)) / (np.linalg.norm(a) * np.linalg.norm(b))
                            self.assertLess(cosine, 0.9999)
                        variants.append(first)

    def test_effects_cover_stereo_and_seamless_loops(self):
        for target, profile in effects.EFFECTS.items():
            for method in effects.EFFECT_METHODS:
                with self.subTest(target=target, method=method):
                    audio = effects.render_effect(target, 72, method, RATE)
                    second = effects.render_effect(target, 73, method, RATE)
                    samples = quality.checked_array(audio, profile.channels)
                    self.assertEqual(len(samples), round(RATE * profile.seconds))
                    self.assertFalse(np.array_equal(samples, second))
                    if profile.channels == 2:
                        self.assertFalse(np.array_equal(audio[:, 0], audio[:, 1]))
                    if profile.loop:
                        self.assertLessEqual(
                            float(np.max(np.abs(audio[-1] - audio[0]))),
                            float(np.max(np.abs(np.diff(audio, axis=0)))),
                        )

    def test_pilot_resolves_soundgen_only_for_vocal_sources_and_baselines_for_matched_calls(self):
        soundgen = specs.plan("species", "all", method=voice.SOUNDGEN_METHOD, primary_only=True)
        self.assertEqual({cue.target for cue in soundgen}, set(voice.SOUNDGEN_SPECIES))
        call = specs.Candidate("species", "austroraptor", "call", "hybrid", 481209)
        self.assertEqual(specs.configuration(call)["baseline_path"], specs.BASELINES[call.target])
        self.assertIsNone(specs.configuration(replace(call, behavior="alert"))["baseline_path"])

    def test_quality_rejects_silence_nonfinite_and_mismatched_shape(self):
        for values in (np.zeros(RATE), np.full(RATE, np.nan), np.full(RATE, np.inf)):
            with self.assertRaises(ValueError):
                quality.checked_array(values, 1)
        with self.assertRaises(ValueError):
            quality.checked_array(np.ones((RATE, 1)), 2)

    def test_vocal_and_stereo_artifacts_are_bit_exact_across_workspaces(self):
        selections = [
            specs.Candidate("species", "austroraptor", "call", "hybrid", 481209),
            specs.Candidate("effect", "rain", "", "physical", 481209),
        ]
        for spec in selections:
            with self.subTest(spec=spec), tempfile.TemporaryDirectory() as first, tempfile.TemporaryDirectory() as second:
                original, cached = store.build(Path(first), spec)
                repeat, _ = store.build(Path(second), spec)
                self.assertFalse(cached)
                self.assertEqual(original["id"], repeat["id"])
                self.assertEqual(original["files"], repeat["files"])
                self.assertEqual(store.validate(Path(first), [original]), [])
                changed = replace(spec, seed=spec.seed + 1)
                self.assertNotEqual(
                    specs.fingerprint(specs.configuration(spec)),
                    specs.fingerprint(specs.configuration(changed)),
                )


class StorageTest(unittest.TestCase):
    def test_concurrent_builds_publish_one_receipt_and_detect_tampering(self):
        spec = specs.Candidate("effect", "interface_confirm", "", "hybrid", 31)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            with ThreadPoolExecutor(max_workers=2) as workers:
                parallel = list(workers.map(lambda _: store.build(root, spec), range(2)))
            self.assertEqual(sorted(reused for _, reused in parallel), [False, True])
            [record] = store.records(root)
            paths = store.artifacts(root, record)
            self.assertEqual(parallel[0][0], parallel[1][0])
            payload = bytearray(paths["ogg"].read_bytes())
            payload[-1] ^= 1
            paths["ogg"].write_bytes(payload)
            with self.assertRaisesRegex(ValueError, "SHA-256"):
                store.build(root, spec)

    def test_candidate_storage_rejects_shipped_paths_and_external_provenance(self):
        with self.assertRaisesRegex(ValueError, "outside shipped"):
            store.workspace(ASSETS / "candidate")
        spec = specs.Candidate("effect", "interface_confirm", "", "physical", 9)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            record, _ = store.build(root, spec)
            record["external_samples"] = ["recording.wav"]
            with self.assertRaisesRegex(ValueError, "procedural-only"):
                store.validate(root, [record])


if __name__ == "__main__":
    unittest.main()
