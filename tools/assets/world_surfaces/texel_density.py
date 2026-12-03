"""Compare each GLB color map's texel density with the pixels a 1080-row camera resolves."""

import argparse
import math
from pathlib import Path
import struct
import sys

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/assets'))
from validators.glb import Glb

FOLLOW_M = math.hypot(8.3, 10.6)  # scene follow-camera offset behind and above the rider
DISTANCES_M = (FOLLOW_M, 3.0, 1.2)
DEFAULT = ('creatures/raptor_forest', 'environment/outpost_stable_a', 'environment/outpost_lodge_a',
           'characters/human_base', 'environment/forest_fern_a', 'environment/forest_tree_a')


def pixels_per_metre(distance, rows=1080, fov_deg=45.0):
    return rows / (2 * distance * math.tan(math.radians(fov_deg / 2)))


def color_size(glb, material):
    reference = material.get('pbrMetallicRoughness', {}).get('baseColorTexture')
    if reference is None:
        return None
    image = glb.doc['images'][glb.doc['textures'][reference['index']]['source']]
    start = glb.doc['bufferViews'][image['bufferView']].get('byteOffset', 0)
    return struct.unpack_from('>II', glb.bin, start + 16)  # PNG IHDR width and height


def densities(glb):
    """Per material: texels per metre of every triangle, from UV area over surface area."""
    ratios = {}
    for mesh in glb.doc['meshes']:
        for primitive in mesh['primitives']:
            attributes = primitive['attributes']
            if 'TEXCOORD_0' not in attributes or 'material' not in primitive or 'indices' not in primitive:
                continue
            position = np.array(glb.accessor(attributes['POSITION']))
            uv = np.array(glb.accessor(attributes['TEXCOORD_0']))
            a, b, c = np.array(glb.accessor(primitive['indices'])).reshape(-1, 3).T
            surface = 0.5 * np.linalg.norm(np.cross(position[b] - position[a], position[c] - position[a]), axis=1)
            edge_b, edge_c = uv[b] - uv[a], uv[c] - uv[a]
            mapped = 0.5 * np.abs(edge_b[:, 0] * edge_c[:, 1] - edge_b[:, 1] * edge_c[:, 0])
            keep = surface > 1e-10
            ratios.setdefault(primitive['material'], []).append(np.sqrt(mapped[keep] / surface[keep]))
    return {index: np.concatenate(parts) for index, parts in ratios.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('models', nargs='*', default=DEFAULT, help='asset folders under assets/, without lod0.glb')
    args = parser.parse_args()
    reach = ', '.join(f'{pixels_per_metre(d):.0f} px/m at {d:.1f} m' for d in DISTANCES_M)
    print(f'A 45 degree lens over 1080 rows resolves {reach}.')
    print('| Model | Material | Color map | Median texels per metre | '
          + ' | '.join(f'Level at {d:.1f} m' for d in DISTANCES_M) + ' |')
    print('|---|---|---|---:|' + '---:|' * len(DISTANCES_M))
    for model in args.models:
        glb = Glb((ROOT / 'assets' / model / 'lod0.glb').read_bytes())
        for index, ratio in sorted(densities(glb).items()):
            material = glb.doc['materials'][index]
            size = color_size(glb, material)
            if size is None:
                continue
            median = float(np.median(ratio)) * math.sqrt(size[0] * size[1])
            levels = ' | '.join(f'{max(0.0, math.log2(median / pixels_per_metre(d))):.1f}' for d in DISTANCES_M)
            print(f"| {model} | {material.get('name', index)} | {size[0]} x {size[1]} | {median:,.0f} | {levels} |")


if __name__ == '__main__':
    main()
