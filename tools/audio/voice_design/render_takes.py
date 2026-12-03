"""Design one reference voice per character, then speak every line from it. Runs in the TTS environment.

    $TBG_TTS_PYTHON tools/audio/voice_design/render_takes.py [profile ...]

1. Qwen3-TTS VoiceDesign renders several candidates of the English reference
   from the character description. The candidate whose pitch is nearest the
   profile's target becomes the anchor.
2. Qwen3-TTS Base speaks the Portuguese reference and every line from that
   anchor, with seeded takes. Identity comes from the anchor, not from a new
   description per line, so it cannot drift between lines or languages.
"""

import gc
import glob
import hashlib
import json
import os
import sys
from pathlib import Path

import numpy as np
import soundfile
import torch
from qwen_tts import Qwen3TTSModel

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from processing.dsp import median_f0  # noqa: E402

CACHE = Path(os.environ.get("TBG_AUDIO_CACHE", Path.home() / ".cache/tbg-audio-factory"))
LANGUAGE = {"pt-BR": "Portuguese", "en-US": "English"}


def snapshot(repo: str) -> str:
    hub = Path(os.environ.get("HF_HOME", CACHE / "hf")) / "hub"
    return sorted(glob.glob(str(hub / f"models--{repo.replace('/', '--')}/snapshots/*")))[-1]


def seed_for(*parts) -> int:
    return int.from_bytes(hashlib.sha256("/".join(map(str, parts)).encode()).digest()[:4], "little")


def pitch(path: Path) -> float:
    audio, rate = soundfile.read(path, dtype="float64")
    return median_f0(audio if audio.ndim == 1 else audio.mean(axis=1), rate)


def distance(hz: float, target: float) -> float:
    return abs(12.0 * np.log2(hz / target)) if hz > 0 else 99.0


def design_anchors(spec: dict, wanted: list[str]) -> None:
    model = Qwen3TTSModel.from_pretrained(snapshot(spec["model"]["design"]), device_map="cuda:0", dtype=torch.bfloat16)
    for name in wanted:
        profile = spec["profiles"][name]
        folder = CACHE / "voices/takes" / name / "anchor"
        folder.mkdir(parents=True, exist_ok=True)
        instruct = f"{profile['voice']['en-US']} {spec['anchor_style']}"
        candidates = []
        for number in range(spec["anchor_candidates"]):
            target = folder / f"candidate_{number + 1}.wav"
            if not target.exists():
                torch.manual_seed(seed_for(name, "anchor", number))
                wavs, rate = model.generate_voice_design(text=profile["reference"]["en-US"], language="English", instruct=instruct)
                soundfile.write(target, wavs[0], rate)
            candidates.append((distance(pitch(target), profile["pitch_hz"]), number + 1, round(pitch(target), 1)))
        _, chosen, hz = min(candidates)
        (folder / "anchor.json").write_text(json.dumps(
            {"candidate": chosen, "f0_hz": hz, "target_hz": profile["pitch_hz"], "instruct": instruct,
             "candidates_f0_hz": [c[2] for c in sorted(candidates, key=lambda c: c[1])]}, indent=1) + "\n")
        print(f"{name}: anchor candidate {chosen} at {hz} Hz (target {profile['pitch_hz']})", flush=True)
    del model
    gc.collect()
    torch.cuda.empty_cache()


def speak(spec: dict, wanted: list[str]) -> None:
    model = Qwen3TTSModel.from_pretrained(snapshot(spec["model"]["speaker"]), device_map="cuda:0", dtype=torch.bfloat16)
    for name in wanted:
        profile = spec["profiles"][name]
        out = CACHE / "voices/takes" / name
        anchor = json.loads((out / "anchor/anchor.json").read_text())
        english = out / "anchor" / f"candidate_{anchor['candidate']}.wav"
        index = []

        def clone(text: str, locale: str, reference: Path, reference_text: str, target: Path, seed: int) -> None:
            if target.exists():
                return
            torch.manual_seed(seed)
            audio, rate = soundfile.read(reference, dtype="float32")
            wavs, out_rate = model.generate_voice_clone(text=text, language=LANGUAGE[locale], ref_audio=(audio, rate),
                                                        ref_text=reference_text)
            target.parent.mkdir(parents=True, exist_ok=True)
            soundfile.write(target, wavs[0], out_rate)

        # The Portuguese reference is the same voice speaking Portuguese: lines in each
        # language then continue a reference in their own language.
        tries = []
        for take in range(3):
            target = out / "pt-BR" / f"reference_00_t{take + 1}.wav"
            clone(profile["reference"]["pt-BR"], "pt-BR", english, profile["reference"]["en-US"], target, seed_for(name, "pt-ref", take))
            tries.append((distance(pitch(target), anchor["f0_hz"]), target))
        references = {"en-US": (english, profile["reference"]["en-US"]), "pt-BR": (min(tries)[1], profile["reference"]["pt-BR"])}
        for column, locale in enumerate(("pt-BR", "en-US")):
            reference, reference_text = references[locale]
            kept = out / locale / "reference_00_anchor.wav"
            kept.parent.mkdir(parents=True, exist_ok=True)
            kept.write_bytes(reference.read_bytes())
            index.append({"file": str(kept.relative_to(out)), "locale": locale, "event": "reference", "number": 0, "take": 1,
                          "seed": 0, "text": reference_text, "instruct": anchor["instruct"]})
            for event, lines in profile["lines"].items():
                for number, pair in enumerate(lines, start=1):
                    for take in range(spec["takes"]):
                        seed = seed_for(name, locale, event, number, take, "clone")
                        target = out / locale / f"{event}_{number:02d}_c{take + 1}.wav"
                        clone(pair[column], locale, reference, reference_text, target, seed)
                        index.append({"file": str(target.relative_to(out)), "locale": locale, "event": event, "number": number,
                                      "take": take + 1, "seed": seed, "text": pair[column],
                                      "instruct": f"voice clone of the profile anchor ({anchor['instruct']})"})
                    print(f"{name} {locale} {event}_{number:02d}", flush=True)
        (out / "index.json").write_text(json.dumps(index, indent=1, ensure_ascii=False) + "\n")


def main() -> None:
    spec = json.loads((HERE / "voices.json").read_text())
    wanted = sys.argv[1:] or list(spec["profiles"])
    design_anchors(spec, wanted)
    speak(spec, wanted)


if __name__ == "__main__":
    main()
