"""Measure base-mip material sampling on the Mount Stable kit and three dry raptor skins."""

import argparse
import io
import json
from pathlib import Path
import subprocess
import sys

import cv2
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / 'tools/assets'))
from validators.glb import Glb

ASSETS = ('outpost_stable_a', 'outpost_lodge_a', 'raptor_forest', 'raptor_forest_a', 'raptor_forest_c')


def texture(glb, reference):
    image = glb.doc['images'][glb.doc['textures'][reference['index']]['source']]
    view = glb.doc['bufferViews'][image['bufferView']]
    start = view.get('byteOffset', 0)
    with Image.open(io.BytesIO(glb.bin[start:start + view['byteLength']])) as source:
        return np.asarray(source.convert('RGB')).astype(np.float32) / 255


def skin_mask(glb, side, baseline_roughness):
    primitive = glb.doc['meshes'][0]['primitives'][0]
    uv = np.asarray(glb.accessor(primitive['attributes']['TEXCOORD_0']), dtype=np.float32)
    index = np.asarray(glb.accessor(primitive['indices'])).reshape(-1, 3)
    corners = np.rint(uv * (side - 1) * 16).astype(np.int32)
    mask = np.zeros((side, side), dtype=np.uint8)
    for triangle in index:
        cv2.fillConvexPoly(mask, corners[triangle], 255, shift=4)
    inside = cv2.erode(mask, np.ones((7, 7), dtype=np.uint8)) > 0
    return inside & (cv2.resize(baseline_roughness, (side, side)) >= 0.42)


def regions(glb, side, baseline_roughness):
    if baseline_roughness is not None:
        return {'skin': skin_mask(glb, side, baseline_roughness)}
    rows = slice(round(0.022 * side), round(0.478 * side))
    trims = (('timber', 0, 0.34), ('planks', 0.34, 0.68), ('thatch', 0.68, 1.0))
    return {name: (rows, slice(round((left + 0.022) * side), round((right - 0.022) * side)))
            for name, left, right in trims}


def measure(glb, baseline_roughness):
    material = glb.doc['materials'][0]
    pbr = material['pbrMetallicRoughness']
    normal = texture(glb, material['normalTexture']) * 2 - 1
    normal /= np.maximum(1e-7, np.linalg.norm(normal, axis=2, keepdims=True))
    side = normal.shape[0]
    color = cv2.resize(texture(glb, pbr['baseColorTexture']), (side, side), interpolation=cv2.INTER_AREA)
    roughness = cv2.resize(texture(glb, pbr['metallicRoughnessTexture'])[:, :, 1], (side, side))
    luma = color @ np.array([0.2126, 0.7152, 0.0722], dtype=np.float32)
    light = np.array([0.52, 0.38, 0.765], dtype=np.float32)
    diffuse = 0.32 + 0.68 * np.maximum(0, normal @ (light / np.linalg.norm(light)))
    highlight = np.maximum(0, normal @ np.array([0.31, 0.23, 0.922], dtype=np.float32))
    signal = np.sqrt(luma**2.2 * diffuse + 0.09 * (1 - roughness) * highlight**12)
    residual = signal - cv2.blur(signal, (7, 7))
    angle = np.degrees(np.arccos(np.clip(normal[:, :, 2], -1, 1)))
    return {name: {
        'phase_error_rms': round(float(np.sqrt(np.mean(residual[mask]**2))), 5),
        'normal_tilt_90_deg': round(float(np.quantile(angle[mask], 0.9)), 2),
        'roughness_median': round(float(np.median(roughness[mask])), 3),
        'samples': int(angle[mask].size),
    } for name, mask in regions(glb, side, baseline_roughness).items()}


def compare(name, revision):
    is_raptor = name.startswith('raptor')
    category = 'creatures' if is_raptor else 'environment'
    path = Path('assets', category, name, 'lod0.glb')
    before = Glb(subprocess.check_output(['git', 'show', f'{revision}:{path.as_posix()}'], cwd=ROOT))
    after = Glb((ROOT / path).read_bytes())
    dry_source = None
    if is_raptor:
        orm = before.doc['materials'][0]['pbrMetallicRoughness']['metallicRoughnessTexture']
        dry_source = texture(before, orm)[:, :, 1]
    return {'before': measure(before, dry_source), 'after': measure(after, dry_source)}


if __name__ == '__main__':
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--baseline', default='0cdeebde', help='Git revision with the original embedded materials')
    args = cli.parse_args()
    print(json.dumps({name: compare(name, args.baseline) for name in ASSETS}, indent=2))
