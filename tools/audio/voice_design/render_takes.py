"""Generate voice takes with Qwen3-TTS VoiceDesign. Runs in the TTS environment.

    $TBG_TTS_PYTHON tools/audio/voice_design/render_takes.py [profile ...]

Each line gets several seeded takes: voice description plus the event's acting
direction. The text model never sees the direction as text to speak.
"""

import glob
import hashlib
import json
import os
import sys
from pathlib import Path

import soundfile
import torch
from qwen_tts import Qwen3TTSModel

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get("TBG_AUDIO_CACHE", Path.home() / ".cache/tbg-audio-factory"))
LANGUAGE = {"pt-BR": "Portuguese", "en-US": "English"}


def snapshot(repo: str) -> str:
    hub = Path(os.environ.get("HF_HOME", CACHE / "hf")) / "hub"
    return sorted(glob.glob(str(hub / f"models--{repo.replace('/', '--')}/snapshots/*")))[-1]


def seed_for(*parts) -> int:
    return int.from_bytes(hashlib.sha256("/".join(map(str, parts)).encode()).digest()[:4], "little")


def main() -> None:
    spec = json.loads((HERE / "voices.json").read_text())
    wanted = sys.argv[1:] or list(spec["profiles"])
    model = Qwen3TTSModel.from_pretrained(snapshot(spec["model"]["design"]), device_map="cuda:0", dtype=torch.bfloat16)
    for name in wanted:
        profile = spec["profiles"][name]
        out = CACHE / "voices/takes" / name
        index = []
        for column, locale in enumerate(("pt-BR", "en-US")):
            folder = out / locale
            folder.mkdir(parents=True, exist_ok=True)
            voice = profile["voice"][locale]
            jobs = [("reference", 0, profile["reference"][locale], "Calm, natural storytelling to a friend.")]
            for event, lines in profile["lines"].items():
                jobs += [(event, number + 1, pair[column], spec["acting"][event]) for number, pair in enumerate(lines)]
            for event, number, text, acting in jobs:
                for take in range(1 if event == "reference" else spec["takes"]):
                    seed = seed_for(name, locale, event, number, take)
                    target = folder / f"{event}_{number:02d}_t{take + 1}.wav"
                    if not target.exists():
                        torch.manual_seed(seed)
                        wavs, rate = model.generate_voice_design(text=text, language=LANGUAGE[locale], instruct=f"{voice} {acting}")
                        soundfile.write(target, wavs[0], rate)
                    index.append({"file": str(target.relative_to(out)), "locale": locale, "event": event, "number": number,
                                  "take": take + 1, "seed": seed, "text": text, "instruct": f"{voice} {acting}"})
                print(f"{name} {locale} {event}_{number:02d}", flush=True)
        (out / "index.json").write_text(json.dumps(index, indent=1, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main()
