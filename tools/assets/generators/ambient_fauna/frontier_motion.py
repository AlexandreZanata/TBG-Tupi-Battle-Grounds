"""Quick gaits for the far-biome ground fauna (Seamless Frontier): a scurrying gecko and a lemming.

Both reuse their relative's clip library and only shorten the gait cycles, so the stance
feet stay planted at the faster template speeds (`GROUND_MM_PER_S`): a stride never runs
much longer than the short legs can reach. Idle, Look, Sniff and Hop are inherited.
"""

from math import cos, sin, tau

from .tetrapod_motion import HALF_BOUND, LATERAL, TROT, LizardClips, MammalClips


class GeckoClips(LizardClips):
    """Gobekko: the lizard trot at a scurry, body held a little higher, tail lifted when it runs."""

    def walk(self):
        count = 10
        duty = 0.65
        stride = self.distance("walk", count) * duty

        def pose(p, t, _f):
            b = self.body(p)
            self._trot(b, t, 10.0, 0.14, 0.0, 5.0)
            self.gait(b, t, TROT, duty, stride, 0.005, roll=22.0)

        return count, True, pose

    def run(self):
        cycle = 7
        count = 2 * cycle
        duty = 0.42
        stride = self.distance("run", cycle) * duty

        def pose(p, t, _f):
            q = (2.0 * t) % 1.0
            b = self.body(p)
            self._trot(b, q, 12.0, 0.30, 10.0, 6.0)
            self.gait(b, q, TROT, duty, stride, 0.007, roll=30.0)

        return count, True, pose


class LemmingClips(MammalClips):
    """Dicrostonyx: short, quick steps with a round body that barely rolls; a low bound when it flees."""

    def walk(self):
        count = 12
        duty = 0.62
        stride = self.distance("walk", count) * duty

        def pose(p, t, _f):
            b = self.body(p)
            b.trunk(pitch=-1.0, roll=1.5 * sin(tau * t), lift=0.02 * self.hip * cos(2 * tau * t))
            b.spine(yaw=3.0 * sin(tau * t), arch=0.6)
            b.head(yaw=-2.0 * sin(tau * t), pitch=2.0 + 1.0 * cos(2 * tau * t))
            b.tail(phase=t, wave=2.0, pitch=4.0)
            self.gait(b, t, LATERAL, duty, stride, 0.0050)

        return count, True, pose

    def run(self):
        cycle = 7
        count = 2 * cycle
        duty = 0.30
        stride = self.distance("run", cycle) * duty

        def pose(p, t, _f):
            q = (2.0 * t) % 1.0
            b = self.body(p)
            b.trunk(pitch=-3.0 * sin(tau * q), lift=0.05 * self.hip * (0.5 + 0.5 * cos(tau * (q - 0.72))))
            b.spine(arch=6.0 * cos(tau * (q - 0.95)))
            b.head(pitch=3.0 * sin(tau * q) - 3.0)
            b.tail(phase=q, wave=2.0, pitch=6.0)
            self.gait(b, q, HALF_BOUND, duty, stride, 0.0070, roll=20.0)

        return count, True, pose
