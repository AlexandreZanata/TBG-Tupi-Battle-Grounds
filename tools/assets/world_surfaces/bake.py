#!/usr/bin/env python3
"""Bake GLB world mip tails with Pillow/NumPy, or verify the published pack with standard Python."""
import argparse
from collections import Counter
from hashlib import sha256
import io
import inspect
import json
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[3]
ASSETS = ROOT / 'assets'
DEST = ASSETS / 'world_mips'
GROUPS = ('characters', 'creatures', 'environment', 'equipment', 'fixtures')


def png_stamp(source):
    """Fingerprint PNG chunk checksums without a second linear pass through large IDAT chunks."""
    pos, value = 8, 2166136261
    while pos < len(source):
        length = int.from_bytes(source[pos:pos + 4], 'big')
        end = pos + 12 + length
        if end > len(source):
            raise ValueError('truncated embedded PNG')
        for span in (source[pos:pos + 8], source[end - 4:end]):
            for item in span:
                value = ((value ^ item) * 16777619) & 0xffffffff
        pos = end
    return value


def glb(path):
    raw = path.read_bytes()
    length = struct.unpack_from('<I', raw, 12)[0]
    document = json.loads(raw[20:20 + length])
    payload = memoryview(raw)[28 + length:]
    embedded = []
    for image in document.get('images', []):
        view = document['bufferViews'][image['bufferView']]
        start = view.get('byteOffset', 0)
        if view['buffer'] != 0 or image['mimeType'] != 'image/png':
            raise ValueError(f'{path}: expected embedded PNG')
        embedded.append(payload[start:start + view['byteLength']])
    return document, embedded


def material_roles(document):
    roles = {}

    def assign(tex, role, cutoff=0, normal=None, scale=1, factor=1):
        if tex is None:
            return
        index = tex['index']
        spec = (role, cutoff, normal, scale, factor)
        if index in roles and spec != roles[index]:
            raise ValueError(f'conflicting glTF roles for texture {index}')
        roles[index] = spec

    for mat in document.get('materials', []):
        pbr = mat.get('pbrMetallicRoughness', {})
        cutoff = 0.0
        if mat.get('alphaMode') == 'MASK':
            factor = pbr.get('baseColorFactor', [1] * 4)[3]
            cutoff = mat.get('alphaCutoff', 0.5) / factor if factor > 0 else 2
        assign(pbr.get('baseColorTexture'), 'cutout' if cutoff else 'albedo', cutoff)
        normal = mat.get('normalTexture')
        assign(normal, 'normal')
        orm = pbr.get('metallicRoughnessTexture')
        assign(orm, 'orm', normal=normal['index'] if normal and orm and normal.get('texCoord', 0) == orm.get('texCoord', 0) else None,
               scale=(normal or {}).get('scale', 1), factor=pbr.get('roughnessFactor', 1))
        occlusion = mat.get('occlusionTexture')
        if occlusion and (orm is None or occlusion['index'] != orm['index']):
            assign(occlusion, 'occlusion')
        assign(mat.get('emissiveTexture'), 'emissive')
    return sorted(roles.items())


def encode(document, embedded):
    import numpy as np
    from PIL import Image
    from filter import colors, linear, normal_tail, packed

    textures = document.get('textures', [])
    def source(idx):
        return embedded[textures[idx]['source']]
    def read(idx):
        with Image.open(io.BytesIO(source(idx))) as image:
            return np.asarray(image.convert('RGBA')).astype(np.float32) / 255
    rows, tails, widest = [], [], 1
    for idx, (role, cutoff, normal_idx, scale, factor) in material_roles(document):
        original = read(idx)
        height, width = original.shape[:2]
        widest = max(widest, width // 2)
        if role in ('albedo', 'emissive', 'cutout'):
            levels = colors(original, cutoff)
        elif role == 'normal':
            levels = normal_tail(original)
        elif role == 'orm':
            levels = packed(original, read(normal_idx) if normal_idx is not None else None, scale, factor)
        else:
            levels = linear(original)
        rows.append(dict(index=idx, role=role, width=width, height=height, stamp=png_stamp(source(idx))))
        tails.extend(level.reshape(-1, 4) for level in levels)
    if not tails:
        return None
    pixels = np.concatenate(tails)
    rows_needed = (len(pixels) + widest - 1) // widest
    atlas = np.zeros((rows_needed * widest, 4), dtype=np.uint8)
    atlas[:len(pixels)] = pixels
    pic = Image.fromarray(atlas.reshape(rows_needed, widest, 4))
    out = io.BytesIO()
    pic.save(out, format='PNG', compress_level=8)
    content = out.getvalue()
    filename = sha256(content).hexdigest()[:24] + '.png'
    return dict(file=filename, textures=rows), content


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--check', action='store_true', help='verify all input and packed file checksums')
    cli.add_argument('--rebuild', action='store_true', help='recompute all filter outputs even when input checksums match')
    args = cli.parse_args()
    DEST.mkdir(exist_ok=True)
    index_path = DEST / 'index.json'
    previous = json.loads(index_path.read_text()) if index_path.exists() else {}
    cache = {} if args.rebuild else {v['recipe']: v for v in previous.values() if 'recipe' in v}
    # Hash the real filters and packing recipe with normalized source newlines on all targets.
    algorithm = Path(__file__).with_name('filter.py').read_text()
    algorithm += ''.join(inspect.getsource(fn) for fn in (glb, png_stamp, material_roles, encode))
    method = sha256(algorithm.encode()).digest()
    index, files, checked = {}, set(), set()
    for path in sorted(p for group in GROUPS for p in (ASSETS / group).rglob('*.glb')):
        doc, embedded = glb(path)
        if not embedded:
            continue
        # Equal material inputs on different LODs reuse the exact same tail on disk.
        fingerprint = sha256(method + json.dumps(material_roles(doc), separators=(',', ':')).encode())
        for tex in doc.get('textures', []):
            fingerprint.update(sha256(embedded[tex['source']]).digest())
        key = fingerprint.hexdigest()
        if key in cache:
            entry = cache[key]
            filename = entry['file']
            out = DEST / filename
            if filename not in checked:
                if not out.exists() or sha256(out.read_bytes()).hexdigest()[:24] + '.png' != filename:
                    if args.check:
                        sys.exit(f'Invalid mip pack: {out}')
                    del cache[key]
                else:
                    checked.add(filename)
        if key not in cache:
            if args.check and not args.rebuild:
                sys.exit(f'Unbaked or stale world mip recipe: {path}')
            built = encode(doc, embedded)
            if built is None:
                continue
            entry, data = built
            entry['recipe'] = key
            out = DEST / entry['file']
            if not out.exists() or out.read_bytes() != data:
                if args.check:
                    sys.exit(f'Missing or changed mip tail for {path}: {out}')
                out.write_bytes(data)
            cache[key] = entry
        files.add(entry['file'])
        index[path.relative_to(ASSETS).as_posix()] = entry
    manifest = json.dumps(index, indent=1, sort_keys=True) + '\n'
    if args.check:
        if index_path.read_text() != manifest:
            sys.exit('Stale world mip index')
    else:
        index_path.write_text(manifest)
    for out in DEST.glob('*.png'):
        if out.name not in files:
            if args.check:
                sys.exit(f'Unused world mip tail: {out.name}')
            out.unlink()
    unique = {row['file']: row for row in index.values()}.values()
    textures = [t for row in unique for t in row['textures']]
    print(f'{len(index)} GLBs, {len(files)} packed tails, {len(textures)} texture chains, '
          f'{sum((DEST / f).stat().st_size for f in files):,} PNG bytes. Roles: {dict(Counter(t["role"] for t in textures))}')

if __name__ == '__main__':
    main()
