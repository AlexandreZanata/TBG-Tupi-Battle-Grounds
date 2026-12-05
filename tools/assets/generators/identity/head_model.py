"""The canonical head and eyes as closed-form functions of the survivor fit (survivor/head.py).

The runtime head keeps one topology for every face: a face target is the difference of two fits of the
same source points, so every head vertex moves exactly as the survivor pipeline would place it. MakeHuman
targets and facial action units enter as source-space (hm08 decimetre) movements of those points.
"""

from pathlib import Path

import numpy as np

from generators import identity_family
from generators.humanoid.survivor import head

SOURCE = Path(__file__).resolve().parents[4] / "asset_source/characters"
RUNTIME = SOURCE / "anatomical-head-runtime.npz"
MAKEHUMAN = SOURCE / "identity-makehuman.npz"


class HeadModel:
    def __init__(self):
        with np.load(RUNTIME) as source:
            self.source = {name: source[name] for name in source.files}
        with np.load(MAKEHUMAN) as library:
            self.library = {name: library[name] for name in library.files}
        self.points = self.source["points"].astype(float)
        # Eyes in patch order: right (x < 0) then left, nine rings each.
        self.globes = [np.concatenate(head.globe_coords(side)) for side in (-1, 1)]
        self.neutral = dict(identity_family.NEUTRAL_ANATOMY)

    def unit(self, name):
        """A facial action unit (both sides where the unit is sided)."""
        return head.unit(self.source, name)

    def face(self, name):
        """A MakeHuman face target carried onto the runtime head, and its eyeball shifts."""
        return self.library[f"face__{name}"].astype(float), self.library[f"eye__{name}"].astype(float)

    def positions(self, anatomy=None, movement=None, eye_shift=None):
        """(head points, globe points) in reference space for an anatomy and a source-space movement."""
        anatomy = {**self.neutral, **(anatomy or {})}
        rest = head.rest_movement(self.source, anatomy)
        moved = self.points + rest + (0 if movement is None else movement)
        shifts = np.zeros((2, 3)) if eye_shift is None else eye_shift
        globes = np.concatenate([head.fit(globe + shift, anatomy) for globe, shift in zip(self.globes, shifts)])
        return head.fit(moved, anatomy), globes
