"""ADR-0061 ancestral portal cues: determinism, loops, levels and manifest coverage."""

from functools import lru_cache
import unittest

import numpy as np

from factory import catalog
from factory.paths import ASSETS, RATE
from game_bank import ancestral_portal, loop_synth, portal_bank as bank, rendering
from procedural import quality
from processing import dsp, encode

PORTAL_SECONDS = {"portal_charge_01": 0.3, "portal_dissolve_01": 1.2, "portal_dissolve_02": 1.2,
                  "portal_absorb_01": 0.35, "portal_materialize_01": 1.3,
                  "portal_materialize_02": 1.3, "portal_abort_01": 0.6}
SEAM_WINDOW = int(0.020 * RATE)


@lru_cache(maxsize=1)
def shipped() -> tuple[dict, dict]:
    manifest, registry = catalog.load_manifest(), catalog.load_registry()
    return {row["id"]: row for row in manifest["assets"]}, registry


@lru_cache(maxsize=None)
def decoded(identifier: str) -> np.ndarray:
    row = shipped()[0][identifier]
    return encode.read_ogg(ASSETS / row["path"], row["channels"])


def family_cues():
    for cue in bank.cues(bank.PORTAL):
        yield bank.PORTAL, cue


def rms_db(audio: np.ndarray) -> float:
    return dsp.db(float(np.sqrt(np.mean(audio**2))))


class SynthesisTest(unittest.TestCase):
    def render(self, synth, seconds, seed):
        time = np.arange(round(seconds * RATE)) / RATE
        return synth(time, RATE, np.random.default_rng(seed))

    def test_each_family_renders_identically_for_one_seed(self):
        for synth, seconds in ((ancestral_portal.hum_city, 8.0), (ancestral_portal.dissolve_a, 1.2),
                               (ancestral_portal.absorb, 0.35)):
            with self.subTest(synth=synth.__name__):
                first, again = self.render(synth, seconds, 11), self.render(synth, seconds, 11)
                self.assertTrue(np.array_equal(first, again))
                self.assertFalse(np.array_equal(first, self.render(synth, seconds, 12)))

    def test_circular_helpers_wrap_without_a_seam(self):
        rng = np.random.default_rng(5)
        size = 2 * RATE
        filtered = loop_synth.sos(rng.standard_normal(size), RATE, "lowpass", 400.0)
        step = np.abs(np.diff(filtered))
        self.assertLessEqual(abs(filtered[0] - filtered[-1]), np.percentile(step, 99.9))
        bed = loop_synth.room(filtered, RATE, rng, 0.8, 3000.0, 0.5)
        self.assertLessEqual(abs(bed[0] - bed[-1]), np.percentile(np.abs(np.diff(bed)), 99.9))
        tone = loop_synth.tone(np.arange(size) / RATE, RATE, 61.3)
        self.assertAlmostEqual(tone[-1] + (tone[1] - tone[0]), tone[0], delta=1e-3)


class InstalledBankTest(unittest.TestCase):
    def test_manifest_and_provenance_cover_every_cue(self):
        rows, registry = shipped()
        for family, cue in family_cues():
            identifier = cue.row["id"]
            with self.subTest(cue=identifier):
                self.assertIn(identifier, rows)
                row, receipt = rows[identifier], registry[identifier]
                for field in ("path", "category", "entity_key", "event", "region_key", "channels",
                              "sample_rate", "generator_mode", "class", "max_distance_m", "priority"):
                    self.assertEqual(row.get(field), cue.row.get(field), field)
                self.assertEqual(rendering.digest(ASSETS / row["path"]), row["sha256"])
                self.assertEqual((ASSETS / row["path"]).stat().st_size, row["size_bytes"])
                self.assertEqual((receipt["origin"], receipt["generator"], receipt["sha256"]),
                                 ("procedural_synthesis", family.generator, row["sha256"]))
                self.assertEqual(receipt["sources"] + receipt["external_samples"] + receipt["ai_models"], [])
                self.assertEqual(receipt["loop"], cue.loop)
        self.assertEqual(sum(row["generator_mode"] == bank.PORTAL.mode for row in rows.values()), 11)

    def test_durations_match_the_manifest_and_the_brief(self):
        for _, cue in family_cues():
            identifier = cue.row["id"]
            with self.subTest(cue=identifier):
                seconds = len(decoded(identifier)) / RATE
                # Loops keep every frame; one-shots may differ by the codec's 1024-frame tolerance.
                tolerance = 0.001 if cue.loop else 1024 / RATE
                self.assertAlmostEqual(seconds, shipped()[0][identifier]["duration_s"], delta=tolerance)
                if cue.loop:
                    self.assertAlmostEqual(seconds, 8.0, delta=0.001)
                else:
                    self.assertAlmostEqual(seconds, PORTAL_SECONDS[identifier], delta=1024 / RATE)

    def test_loops_are_seamless(self):
        for _, cue in family_cues():
            if not cue.loop:
                continue
            identifier = cue.row["id"]
            with self.subTest(cue=identifier):
                audio = decoded(identifier)
                head, tail = audio[:SEAM_WINDOW], audio[-SEAM_WINDOW:]
                self.assertLess(abs(rms_db(head) - rms_db(tail)), 1.0)
                steps = np.abs(np.diff(audio, axis=0))
                self.assertLessEqual(float(np.max(np.abs(audio[0] - audio[-1]))),
                                     float(np.percentile(steps, 99.9)))

    def test_short_cues_have_headroom_and_clean_edges(self):
        for _, cue in family_cues():
            identifier = cue.row["id"]
            audio = decoded(identifier)
            with self.subTest(cue=identifier):
                self.assertLess(dsp.db(quality.true_peak(audio, cue.loop)), -1.5)
                if not cue.loop:
                    self.assertLess(dsp.db(float(np.max(np.abs(audio[: RATE // 1000])))), -40.0)
                    self.assertLess(dsp.db(float(np.max(np.abs(audio[-RATE // 200:])))), -40.0)

    def test_portal_layers_keep_their_own_bands(self):
        def centroid(identifier):
            return quality.metrics(decoded(identifier), False)["spectral_centroid_hz"]

        hums = [centroid(f"portal_hum_{biome}_loop") for biome in ("city", "forest", "basin", "highlands")]
        self.assertLess(centroid("portal_absorb_01"), 120.0)
        self.assertTrue(all(120.0 < hz < 600.0 for hz in hums), hums)
        for identifier in ("portal_dissolve_01", "portal_dissolve_02", "portal_materialize_01",
                           "portal_materialize_02", "portal_charge_01", "portal_abort_01"):
            self.assertGreater(centroid(identifier), 1200.0, identifier)


if __name__ == "__main__":
    unittest.main()
