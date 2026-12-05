"""Check the crest tube and the dedicated hadrosaur and ceratopsian creature voices."""

import unittest

import numpy as np

from factory.paths import RATE
from game_bank import creature_voices, creatures, crest_voice, horned_voice


def _level(spectrum: np.ndarray, hz: float) -> float:
    centre = round(hz)
    return float(np.max(spectrum[centre - 2:centre + 3]))


class CrestTubeTest(unittest.TestCase):
    def test_closed_open_tube_resonates_at_odd_multiples_only(self):
        impulse = np.zeros(RATE)
        impulse[0] = 1.0
        # One second of response gives 1 Hz bins.
        spectrum = np.abs(np.fft.rfft(crest_voice.crest_tube(impulse, RATE, 71.0)))
        for odd in (1, 3, 5, 7):
            for even in (odd - 1, odd + 1):
                if even:
                    with self.subTest(odd=odd, even=even):
                        ratio = _level(spectrum, 71.0 * odd) / _level(spectrum, 71.0 * even)
                        self.assertGreater(20 * np.log10(ratio), 10.0)

    def test_hoot_keeps_odd_partials_above_even_ones(self):
        profile = creatures.PROFILES["parasaurolophus"]
        wave = creature_voices.render(profile, "call", round(2.3 * RATE), 7, RATE)
        middle = wave[round(0.9 * RATE):round(1.7 * RATE)]
        spectrum = np.abs(np.fft.rfft(middle * np.hanning(len(middle))))
        bins = len(middle) / RATE
        low = slice(round(55 * bins), round(85 * bins))
        fundamental = (np.argmax(spectrum[low]) + low.start) / bins

        def energy(harmonic: int) -> float:
            near = slice(round((harmonic * fundamental - 4) * bins),
                         round((harmonic * fundamental + 4) * bins))
            return float(np.max(spectrum[near])) ** 2

        odd = sum(energy(k) for k in (3, 5, 7))
        even = sum(energy(k) for k in (2, 4, 6))
        self.assertGreater(odd / even, 3.0)


class DedicatedVoiceTest(unittest.TestCase):
    def test_every_event_is_reproducible_finite_and_seed_dependent(self):
        count = round(0.9 * RATE)
        for entity, module in (("parasaurolophus", crest_voice), ("triceratops", horned_voice)):
            profile = creatures.PROFILES[entity]
            for event in module.GESTURES:
                with self.subTest(entity=entity, event=event):
                    first = creature_voices.render(profile, event, count, 41, RATE)
                    again = creature_voices.render(profile, event, count, 41, RATE)
                    other = creature_voices.render(profile, event, count, 42, RATE)
                    self.assertEqual(first.shape, (count,))
                    self.assertTrue(np.isfinite(first).all())
                    self.assertGreater(float(np.sqrt(np.mean(first**2))), 1e-3)
                    self.assertTrue(np.array_equal(first, again))
                    self.assertFalse(np.array_equal(first, other))


if __name__ == "__main__":
    unittest.main()
