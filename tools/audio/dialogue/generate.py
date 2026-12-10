#!/usr/bin/env python3
"""Generate, audition and verify local ZONOS dialogue candidates without publishing them."""

import argparse
import hashlib
from html import escape
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import urllib.error
import urllib.request

from content import CALIBRATION, LOCALES, catalogue, pronunciation, read
from media import encode, profile_sample

ROOT = Path(__file__).resolve().parents[3]
SERVER = "http://127.0.0.1:1919/v2"
OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}))
LIMIT = 64 * 1024 * 1024
MAX_WAV = 4 * 1024 * 1024
BATCH_TRIES = 4
ENCODER_VERSION = 1
MODEL = "zonos3-mini-ggml"


def json_bytes(value):
    return (json.dumps(value, ensure_ascii=False, sort_keys=True, indent=2) + "\n").encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def file_digest(path):
    with path.open("rb") as handle:
        return hashlib.file_digest(handle, "sha256").hexdigest()


def write_atomic(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as handle:
        temporary = Path(handle.name)
        handle.write(data)
    temporary.replace(path)


def request(endpoint, payload=None):
    query = urllib.request.Request(SERVER + "/" + endpoint, data=None if payload is None else json_bytes(payload),
                                    headers={"Content-Type": "application/json"})
    with OPENER.open(query, timeout=75 if payload else 8) as response:
        response_data = response.read(MAX_WAV+1)
    if len(response_data) > MAX_WAV:
        raise ValueError(f"{endpoint}: response exceeds the audio bound")
    return response_data if payload else json.loads(response_data)


def render(payload):
    for attempt in range(BATCH_TRIES):
        try:
            if request("health").get("status") != "ok":
                raise OSError("ZONOS health is not ready")
            sound = request("generate", payload)
            if len(sound) < 44 or sound[:4] != b"RIFF" or sound[8:12] != b"WAVE":
                raise OSError("ZONOS did not return a complete WAV")
            return sound
        except (OSError, urllib.error.URLError) as problem:
            if isinstance(problem, urllib.error.HTTPError) and problem.code not in (408, 429, 500, 502, 503, 504):
                raise
            if attempt + 1 == BATCH_TRIES:
                raise
            time.sleep(2 ** (attempt+1))
    raise AssertionError("unreachable")


def work_items(profiles, rows, options):
    for (npc, cue), text in sorted(rows.items(), key=lambda pair: (pair[0][1] != "calibration", pair[0])):
        if options.npc and npc not in options.npc:
            continue
        if options.samples_only and cue != "calibration":
            continue
        if options.quest and "--" in cue and not any(cue.startswith(q+"--") for q in options.quest):
            continue
        for locale in LOCALES:
            yield npc, cue, locale, text[locale], profiles[npc]


def generation_request(npc, cue, locale, text, profile, table):
    profile_settings = profile["locales"][locale]
    seed = int(digest(f"{profile['seed']}:{locale}:{cue}".encode())[:8], 16)
    payload = {"text": pronunciation(text, table, locale), "language": locale, "stream": False, "format": "wav", "seed": seed,
               "speaker_mode": "embedding", "speaker_embedding_id": profile_settings["speaker_id"],
               "controls": profile_settings["controls"], "condition_values": profile_settings["condition_values"]}
    if blend := profile_settings.get("blend"):
        payload.pop("speaker_embedding_id")
        payload.update(speaker_blend_embedding_id_a=profile_settings["speaker_id"],
                       speaker_blend_embedding_id_b=blend["speaker_id"], speaker_blend_t=blend["weight"])
    return payload


def encode_one(output, npc, cue, locale, text, profile, table, gguf):
    payload = generation_request(npc, cue, locale, text, profile, table)
    spoken = payload["text"]
    seed = payload["seed"]
    rel = Path(locale, npc, cue + ".ogg")
    path = output / rel
    receipt = path.with_suffix(".json")
    meta = {"model": MODEL, "gguf": gguf, "locale": locale, "npc": npc, "cue": cue,
            "text": text, "text_sha256": digest(text.encode()), "spoken_sha256": digest(spoken.encode()),
            "configuration": payload, "encoder": ENCODER_VERSION}
    cache_key = digest(json_bytes(meta))
    if path.is_file() and receipt.is_file():
        previous = read(receipt)
        if previous["cache_key"] == cache_key and previous["file_sha256"] == file_digest(path):
            return False
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output, prefix=".zonos-") as temp:
        source, encoded = Path(temp, "raw.wav"), Path(temp, "processed.ogg")
        for take in range(3):
            attempt = {**payload, "seed": (seed + take * 104729) % (2 ** 32)}
            try:
                source.write_bytes(render(attempt))
                metrics = encode(source, encoded, spoken)
                break
            except (ValueError, subprocess.SubprocessError):
                if take == 2:
                    raise
        already = sum(f.stat().st_size for f in output.glob("*/*/*.ogg"))
        if already + encoded.stat().st_size - (path.stat().st_size if path.exists() else 0) > LIMIT:
            raise ValueError(f"candidate dialogue exceeds {LIMIT} bytes")
        meta.update({"cache_key": cache_key, "configuration": attempt, "take": take + 1, "file_sha256": file_digest(encoded), "metrics": metrics,
                     "path": rel.as_posix(), "status": "pending_owner_review",
                     "generated_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())})
        encoded.replace(path)
        write_atomic(receipt, json_bytes(meta))
    return True


def receipts(output):
    for receipt in sorted(output.glob("*/*/*.json")):
        row = read(receipt)
        wanted = Path(row["locale"], row["npc"], row["cue"] + ".ogg")
        if receipt != (output/wanted).with_suffix(".json") or row["path"] != wanted.as_posix():
            raise ValueError(f"invalid receipt identity: {receipt.name}")
        path = output / wanted
        if not path.is_file() or file_digest(path) != row["file_sha256"]:
            raise ValueError(f"missing or changed audio: {wanted}")
        yield row


def playlist(output, profiles):
    items = list(receipts(output))
    groups = {}
    for row in sorted(items, key=lambda r: (r["npc"], r["locale"], r["cue"])):
        locale, npc = row["locale"], row["npc"]
        title = f"{profiles[npc]['name']} · {npc} · {locale}"
        body = (f"<li><p><strong>{escape(row['cue'])}</strong> {escape(row['text'])}</p>"
                f'<audio controls preload="none" src="{escape(row["path"], quote=True)}"></audio>'
                f'<div><code>{escape(row["file_sha256"])}</code></div></li>')
        groups.setdefault(title, []).append(body)
    sections = "\n".join(f"<details><summary>{escape(name)} ({len(clip)})</summary><ul>{''.join(clip)}</ul></details>"
                         for name, clip in groups.items())
    doc = f"""<!doctype html>
<html lang="pt-BR">
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>TBG Origins — revisão de voz</title>
<style>body{{max-width:60rem;margin:2rem auto;padding:0 1rem;color:#e8e6e0;background:#181b19;font:1rem system-ui}}summary{{cursor:pointer;padding:.55rem}}li{{margin:.85rem 0}}p{{margin:.3rem 0}}code{{font-size:.7rem;overflow-wrap:anywhere}}</style>
<h1>Revisão de voz dos NPCs</h1>
<p>{len(items)} clipes locais aguardam revisão do dono. Cada gravação tem o texto e o SHA-256 do áudio.</p>
{sections}
</html>
"""
    write_atomic(output / "review.html", doc.encode())
    playable = [row for row in items if row["cue"] != "calibration"]
    write_atomic(output / "review-index.json", json_bytes({"version": 1, "entries": playable}))
    return len(items)


def generate(options, profiles, rows):
    import fcntl

    output = options.out.resolve()
    assets = (ROOT / "assets").resolve()
    if output.is_relative_to(assets):
        raise ValueError("review files must be kept out of distributable assets")
    output.mkdir(parents=True, exist_ok=True)
    table = read(ROOT / "content/audio/npc_pronunciation.json")
    items = list(work_items(profiles, rows, options))
    if not items:
        raise ValueError("the selection contains no voice lines")
    gguf = {p.name: file_digest(p) for p in options.gguf}
    if len(gguf) != len(options.gguf):
        raise ValueError("GGUF basenames must be unique")
    failed = []
    paused = False
    with Path("/tmp/tbg-zonos-1919.lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        service_names = {row["id"] for row in request("speakers")["speakers"]}
        directions = request("controls")["directions"]
        can_blend = request("capabilities").get("speaker_embedding_blend", False)
        for npc, _, locale, _, profile in items:
            preset = profile["locales"][locale]
            blend = preset.get("blend")
            if (preset["speaker_id"] not in service_names or not preset["controls"].keys() <= directions.keys()
                    or (blend and (not can_blend or blend["speaker_id"] not in service_names))):
                raise ValueError(f"{npc}/{locale}: ZONOS API does not expose the authored preset")
        try:
            for index, item in enumerate(items, 1):
                if options.pause_if and options.pause_if.exists():
                    paused = True
                    break
                try:
                    fresh = encode_one(output, *item, table, gguf)
                    if fresh or index % 50 == 0:
                        print(f"{index}/{len(items)} {'rendered' if fresh else 'cached'}: {'/'.join(item[:3])}", flush=True)
                except (ValueError, subprocess.SubprocessError) as problem:
                    failed.append({"npc": item[0], "cue": item[1], "locale": item[2], "reason": str(problem)})
                    print(f"{index}/{len(items)} needs retake: {'/'.join(item[:3])}", flush=True)
                if index % 60 == 0:
                    playlist(output, profiles)
        finally:
            written = playlist(output, profiles)
            write_atomic(output / "retakes.json", json_bytes(failed))
    print(f"Review: {written} clips, {len(failed)} retakes, {output/'review.html'}")
    if paused:
        print("Paused between requests; rerun the command to resume.", flush=True)
        return 75
    return bool(failed)


def measure(output, profiles):
    output = output.resolve()
    result = {}
    for npc, profile in profiles.items():
        for locale in LOCALES:
            path = output / locale / npc / "calibration.ogg"
            if path.is_file():
                result[npc, locale] = profile_sample(path, CALIBRATION[locale])
    measurements = [{"npc": npc, "locale": locale, **value} for (npc, locale), value in sorted(result.items())]
    from math import log, sqrt
    overlaps = []
    for index, (npc, locale) in enumerate(result):
        left = result[npc, locale]
        for peer, other in list(result)[index+1:]:
            if other != locale or profiles[peer]["region"] != profiles[npc]["region"]:
                continue
            right = result[peer, other]
            distance = sqrt(sum((log(left[key]/right[key])/unit)**2 for key, unit in
                                (("f0_hz", .06), ("centroid_hz", .10), ("bytes_per_voiced_second", .08))))
            if distance < 1:
                overlaps.append({"locale": locale, "first": npc, "second": peer, "distance": round(distance, 3)})
    write_atomic(output / "casting-measurements.json", json_bytes({"profiles": measurements, "below_proposed_minimum": overlaps}))
    print(f"Measured {len(measurements)} local profiles; {len(overlaps)} pairs below the proposed separation")
    return bool(overlaps)


def verify_review(output, profiles, authored):
    found = {(row["npc"], row["cue"], row["locale"]): row for row in receipts(output)}
    table = read(ROOT / "content/audio/npc_pronunciation.json")
    missing = []
    expected = 0
    for (npc, cue), translations in authored.items():
        for locale, text in translations.items():
            expected += 1
            row = found.get((npc, cue, locale))
            config = generation_request(npc, cue, locale, text, profiles[npc], table)
            take = row.get("take", 1) if row else 1
            config["seed"] = (config["seed"] + (take-1)*104729) % (2**32)
            if (not row or row["text_sha256"] != digest(text.encode())
                    or row["configuration"] != config or row["status"] != "pending_owner_review"):
                missing.append({"npc": npc, "cue": cue, "locale": locale})
    total = sum((output/row["path"]).stat().st_size for row in found.values())
    write_atomic(output / "coverage.json", json_bytes({"expected": expected, "valid": expected-len(missing),
                                                      "missing_or_stale": missing, "ogg_bytes": total}))
    print(f"Review: {expected-len(missing)}/{expected} current files, {total} Ogg bytes")
    return bool(missing or total > LIMIT or len(found) != expected)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    gen = commands.add_parser("generate")
    gen.add_argument("--out", type=Path, required=True)
    gen.add_argument("--gguf", type=Path, required=True, action="append")
    gen.add_argument("--npc", action="append")
    gen.add_argument("--quest", action="append")
    gen.add_argument("--samples-only", action="store_true")
    gen.add_argument("--pause-if", type=Path, help="exit 75 between utterances when this file exists")
    for name in ("playlist", "measure", "verify-review"):
        commands.add_parser(name).add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    profiles, rows = catalogue(ROOT)
    if args.command == "check":
        print(f"{len(profiles)} cast members and {len(rows)} bilingual cues")
    elif args.command == "generate":
        return generate(args, profiles, rows)
    elif args.command == "measure":
        return measure(args.out, profiles)
    elif args.command == "verify-review":
        return verify_review(args.out.resolve(), profiles, rows)
    else:
        print(f"Review: {playlist(args.out.resolve(), profiles)} clips")
    return False


if __name__ == "__main__":
    raise SystemExit(main())
