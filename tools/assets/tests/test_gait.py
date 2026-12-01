"""SR12 gait planning: planted feet never slide, loops close, the reference walk keeps its timing."""

import unittest

from generators import gait

FPS = 30


class GaitPlanning(unittest.TestCase):
    def test_sr12_reference_raptor_keeps_its_authored_walk_and_gets_a_run(self):
        # The built 1.8 m raptor's hip stands 1.104 m high (theropod_sr/motion.py).
        self.assertEqual(gait.cycle_frames(1.4, 1.104, FPS), 30)
        self.assertEqual(gait.cycle_frames(3.0, 1.104, FPS), 22)

    def test_sr12_larger_animals_take_longer_slower_strides(self):
        small, reference, large = (gait.cycle_frames(1.4, hip, FPS) for hip in (0.8, 1.104, 1.4))
        self.assertLess(small, reference)
        self.assertLess(reference, large)

    def test_sr12_stance_moves_back_at_exactly_the_locomotion_speed(self):
        for speed, hip, duty in ((1.4, 1.104, 0.56), (3.0, 1.104, 0.42), (1.2, 0.36, 0.68), (2.8, 0.36, 0.38)):
            with self.subTest(speed=speed, hip=hip):
                frames = gait.cycle_frames(speed, hip, FPS)
                travel = gait.stance_travel(speed, frames, FPS, duty)
                stance = [gait.foot_track(index / frames, travel, duty, 0.1) for index in range(frames)
                          if index / frames < duty]
                for (back, up, _, _), (after, _, _, _) in zip(stance, stance[1:]):
                    self.assertEqual(up, 0.0)
                    self.assertAlmostEqual((after - back) * FPS, speed, places=9)

    def test_sr12_swing_meets_the_ground_at_ground_speed_and_the_loop_closes(self):
        travel, duty = 0.9, 0.42
        speed = travel / duty  # root-space speed per unit of cycle
        step = 1e-6
        for phase in (duty, 1.0 - step):
            back, _, _, _ = gait.foot_track(phase, travel, duty, 0.2)
            later, _, _, _ = gait.foot_track(phase + step if phase < 1.0 - step else 0.0, travel, duty, 0.2)
            if phase < 1.0 - step:
                self.assertAlmostEqual((later - back) / step, speed, places=3)
        self.assertAlmostEqual(gait.foot_track(1.0 - 1e-9, travel, duty, 0.2)[0], -travel / 2, places=6)
        self.assertEqual(gait.foot_track(0.0, travel, duty, 0.2)[0], -travel / 2)
        self.assertAlmostEqual(gait.foot_track(duty, travel, duty, 0.2)[1], 0.0, places=9)
