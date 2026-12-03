"""Regression probes for role-specific mip filtering, independent of the renderer."""
import unittest

import numpy as np

from filter import colors, normal_tail, packed


class SurfaceFilterTests(unittest.TestCase):
    def test_linear_light_preserves_average_luminance(self):
        base = np.zeros((2, 2, 4), np.float32)
        base[:, 0, :3] = 1
        base[:, :, 3] = 1
        self.assertEqual(next(colors(base, 0))[0, 0].tolist(), [188, 188, 188, 255])

    def test_smaller_orm_uses_unrenormalized_normal_footprint(self):
        normal = np.ones((8, 8, 4), np.float32)
        normal[:, ::2, 0] = 0.2
        normal[:, 1::2, 0] = 0.8
        normal[:, :, 1:3] = (0.5, 0.9)
        orm = np.full((4, 4, 4), 0.25, np.float32)
        normal_mips = list(normal_tail(normal))
        orm_mips = list(packed(orm, normal))
        self.assertEqual(normal_mips[-1][0, 0, :3].tolist(), [128, 128, 255])
        for level in orm_mips:
            pixel = level[0, 0].tolist()
            self.assertGreater(pixel[1], 0.25 * 255)
            self.assertEqual([pixel[i] for i in (0, 2, 3)], [64, 64, 64])
        self.assertEqual(orm_mips[0][0, 0, 1], orm_mips[-1][0, 0, 1])

    def test_transparent_fringe_keeps_leaf_pigment_and_coverage(self):
        base = np.zeros((16, 16, 4), np.float32)
        base[:8, :8] = (0.3, 0.8, 0.2, 1)
        first = next(colors(base, 0.45))
        self.assertEqual(np.mean(first[:, :, 3] >= 115), 0.25)
        self.assertEqual(first[4, 1, 3], 0)
        self.assertEqual(first[4, 1, :3].tolist(), first[3, 1, :3].tolist())


if __name__ == '__main__':
    unittest.main()
