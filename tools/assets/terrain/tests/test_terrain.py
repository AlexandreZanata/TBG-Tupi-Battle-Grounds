"""Terrain library contract: seamless, deterministic layers in the agreed
stacked format (docs/assets/TERRAIN-TEXTURES.md).

    PYTHONPATH=tools/assets python3 -m unittest discover -s tools/assets/terrain/tests
"""

import hashlib
import io
import json
import unittest

import numpy as np

from terrain import build, maps

try:
    from PIL import Image
except ImportError:  # pragma: no cover - the published checks need Pillow
    Image = None

SIZE = 1024


def periodic_field(seed, size=128):
    """A random field that is periodic by construction (sum of integer-frequency waves)."""
    random = np.random.default_rng(seed)
    axis = np.arange(size) / size
    u, v = np.meshgrid(axis, axis)
    field = np.zeros((size, size))
    for _ in range(24):
        a, b = random.integers(-6, 7, size=2)
        field += random.random() * np.cos(2 * np.pi * (a * u + b * v) + random.random() * 6.28)
    return (field - field.min()) / (field.max() - field.min())


class Processing(unittest.TestCase):
    def test_filters_keep_a_seamless_field_seamless(self):
        field = periodic_field(1)
        self.assertLess(maps.seam_ratio(field), 1.6)
        normal = maps.normal_from_height(field * 0.02, 0.01)
        occlusion = maps.occlusion_from_height(field)
        self.assertLess(maps.seam_ratio(normal), 1.6)
        self.assertLess(maps.seam_ratio(occlusion), 1.6)

    def test_seam_metric_catches_a_broken_edge(self):
        field = periodic_field(2)
        broken = field.copy()
        broken[:, : field.shape[1] // 2] += 0.4
        self.assertGreater(maps.seam_ratio(broken), 3.0)

    def test_normal_follows_the_green_up_convention(self):
        # Height rising toward the image top faces the surface downhill: -Y.
        rows = np.linspace(1.0, 0.0, 64)[:, None] * np.ones((1, 64))
        normal = maps.normal_from_height(rows * 0.1, 0.01)
        interior = normal[2:-2, 2:-2]
        self.assertTrue(np.all(interior[..., 1] < 0.0))
        self.assertTrue(np.allclose(interior[..., 0], 0.0))

    def test_png_encoding_is_deterministic_and_lossless(self):
        random = np.random.default_rng(3)
        image = random.integers(0, 256, size=(32, 48, 4), dtype=np.uint8)
        first, second = maps.png_bytes(image), maps.png_bytes(image)
        self.assertEqual(first, second)
        if Image is not None:
            decoded = np.asarray(Image.open(io.BytesIO(first)))
            self.assertTrue(np.array_equal(decoded, image))

    def test_processing_is_deterministic(self):
        random = np.random.default_rng(4)
        raw = {}
        for layer in build.LAYERS:
            raw[f"{layer}_albedo"] = random.random((SIZE, SIZE, 3)) * 0.4
            fields = random.random((SIZE, SIZE, 3))
            fields[..., 1] = 0.8
            raw[f"{layer}_fields"] = fields
        first = build.process("a", raw)
        second = build.process("a", raw)
        for name in build.FILES:
            self.assertEqual(maps.png_bytes(first[name]), maps.png_bytes(second[name]))
            self.assertEqual(first[name].shape[:2], (SIZE * len(build.LAYERS), SIZE))


class Recipes(unittest.TestCase):
    def test_every_proposal_describes_the_same_layers(self):
        keys = None
        for proposal in build.PROPOSALS:
            _, document = build.recipe(proposal)
            self.assertEqual(tuple(document["layers"]), tuple(sorted(build.LAYERS)))
            shape = {layer: sorted(values) for layer, values in document["layers"].items()}
            keys = keys or shape
            self.assertEqual(shape, keys, proposal)
            self.assertGreater(document["layers"]["grass"]["height"][1],
                               document["layers"]["wet_soil"]["height"][1])


@unittest.skipUnless(Image is not None and (build.OUTPUT / "manifest.json").exists(), "library not built")
class Published(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.manifest = json.loads((build.OUTPUT / "manifest.json").read_text(encoding="utf-8"))

    def images(self, proposal):
        for name, record in self.manifest["proposals"][proposal]["files"].items():
            path = build.OUTPUT.parent / record["path"]
            data = path.read_bytes()
            yield name, record, data, np.asarray(Image.open(io.BytesIO(data)))

    def test_files_match_the_manifest_and_the_stacked_format(self):
        self.assertEqual(self.manifest["layer_order"], list(build.LAYERS))
        for proposal in ("A", "B", "C"):
            for name, record, data, image in self.images(proposal):
                with self.subTest(proposal=proposal, file=name):
                    self.assertEqual(hashlib.sha256(data).hexdigest(), record["sha256"])
                    self.assertEqual(len(data), record["bytes"])
                    channels = 4 if name == "albedo_height" else 3
                    self.assertEqual(image.shape, (SIZE * 4, SIZE, channels))

    def test_every_layer_tiles_without_a_seam(self):
        for proposal in ("A", "B", "C"):
            for name, _, _, image in self.images(proposal):
                for index, layer in enumerate(build.LAYERS):
                    tile = image[index * SIZE:(index + 1) * SIZE].astype(np.float64)
                    with self.subTest(proposal=proposal, file=name, layer=layer):
                        self.assertLess(maps.seam_ratio(tile), 1.6)

    def test_surface_values_stay_natural(self):
        for proposal in ("A", "B", "C"):
            images = {name: image for name, _, _, image in self.images(proposal)}
            orm, albedo = images["orm"], images["albedo_height"]
            self.assertEqual(int(orm[..., 2].max()), 0, "metallic is always zero")
            means = {layer: albedo[i * SIZE:(i + 1) * SIZE, :, 3].mean() / 255 for i, layer in enumerate(build.LAYERS)}
            rough = {layer: orm[i * SIZE:(i + 1) * SIZE, :, 1].mean() / 255 for i, layer in enumerate(build.LAYERS)}
            with self.subTest(proposal=proposal):
                self.assertGreater(means["grass"], means["dirt_path"])
                self.assertGreater(means["dirt_path"], means["wet_soil"])
                self.assertLess(rough["wet_soil"], rough["forest_soil"])
                self.assertTrue(all(0.4 <= value <= 1.0 for value in rough.values()))


if __name__ == "__main__":
    unittest.main()
