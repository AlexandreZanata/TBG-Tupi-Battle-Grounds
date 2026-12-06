"""SR12 gait planning: planted feet never slide, loops close, the reference walk keeps its timing."""

from math import atan2, cos, degrees, hypot, radians, sin
import unittest

from generators import gait, limb_ik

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


class AnatomicalLimbIk(unittest.TestCase):
    @staticmethod
    def _lateral_deg(vec):
        return degrees(atan2(vec[0], max(hypot(vec[1], vec[2]), 1e-9)))

    def test_raptor_run_forward_reach_stays_parasagittal_without_side_kick(self):
        # Reference raptor_forest left hind limb (theropod_sr/skeleton.py).
        hip_rest = (0.135, 0.30, 1.04)
        knee_rest = (0.175, 0.06, 0.665)
        ankle_rest = (0.165, 0.43, 0.255)
        # Forward reach during Run places ankle directly along the old femur line.
        hip = (0.145, 0.27, 0.96)
        for dy in (-0.52, -0.40, -0.25, 0.0, 0.25, 0.42):
            target = (ankle_rest[0], ankle_rest[1] + dy, ankle_rest[2] + (0.12 if dy < -0.3 else 0.0))
            knee, _ = limb_ik.solve_two_bone(hip, target, hip_rest, knee_rest, ankle_rest, max_lateral_deg=2.5)
            thigh = (knee[0] - hip[0], knee[1] - hip[1], knee[2] - hip[2])
            self.assertLess(abs(self._lateral_deg(thigh)), 5.0, f"lateral kick at dy={dy}: {thigh}")
            # Knee must always stay forward (-Y) relative to the hip->ankle chord.
            self.assertLess(knee[1], (hip[1] + target[1]) * 0.5)

    def test_quadruped_forward_reach_never_inverts_or_kicks_sideways(self):
        # Capybara hind limb (previously reached 74 deg sideways & inverted on Run).
        hip_rest = (0.105, 0.30, 0.38)
        knee_rest = (0.125, 0.19, 0.24)
        ankle_rest = (0.118, 0.355, 0.110)
        for dy in (-0.26, -0.18, -0.10, 0.0, 0.18):
            target = (ankle_rest[0], ankle_rest[1] + dy, ankle_rest[2] + (0.04 if dy < -0.1 else 0.0))
            knee, _ = limb_ik.solve_two_bone(hip_rest, target, hip_rest, knee_rest, ankle_rest, max_lateral_deg=4.0)
            thigh = (knee[0] - hip_rest[0], knee[1] - hip_rest[1], knee[2] - hip_rest[2])
            self.assertLess(abs(self._lateral_deg(thigh)), 6.0)
            self.assertLess(knee[1], (hip_rest[1] + target[1]) * 0.5)

    def test_triceratops_semi_erect_forelimb_caps_elbow_flare_and_turtle_keeps_sprawl(self):
        # Triceratops adult left forelimb: 45-deg rest bend plane capped to 14-deg semi-erect clearance.
        sh_rest = (0.291, -0.55, 0.72)
        el_rest = (0.423, -0.42, 0.45)
        wr_rest = (0.385, -0.50, 0.14)
        pole_capped = limb_ik.anatomical_bend_pole(sh_rest, el_rest, wr_rest, max_lateral_deg=14.0)
        self.assertLessEqual(self._lateral_deg(pole_capped), 14.1)
        self.assertGreater(pole_capped[1], 0.9)  # elbow still bends cleanly backward (+Y)

        # Sprawling turtle (max_lateral_deg=None) preserves its full lateral sprawl plane.
        pole_sprawl = limb_ik.anatomical_bend_pole(sh_rest, el_rest, wr_rest, max_lateral_deg=None)
        self.assertGreater(self._lateral_deg(pole_sprawl), 35.0)

    def test_parent_tilt_strips_locomotion_yaw_but_preserves_death_roll(self):
        # Pure +15 deg yaw around +Z should be stripped completely.
        half_yaw = radians(15.0) * 0.5
        yaw_q = (cos(half_yaw), 0.0, 0.0, sin(half_yaw))
        tilt_yaw = limb_ik.parent_tilt_quat(yaw_q, (1.0, 0.0, 0.0, 0.0))
        self.assertAlmostEqual(abs(tilt_yaw[0]), 1.0, places=5)

        # +80 deg roll around forward (-Y) during Death must be preserved.
        half_roll = radians(80.0) * 0.5
        roll_q = (cos(half_roll), 0.0, -sin(half_roll), 0.0)
        tilt_roll = limb_ik.parent_tilt_quat(roll_q, (1.0, 0.0, 0.0, 0.0))
        self.assertAlmostEqual(abs(tilt_roll[0]), abs(roll_q[0]), places=5)
        self.assertAlmostEqual(abs(tilt_roll[2]), abs(roll_q[2]), places=5)
