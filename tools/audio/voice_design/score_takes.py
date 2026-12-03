"""Score voice takes: does the take say its line, and does it sound like the profile's reference?

    $TBG_TTS_PYTHON tools/audio/voice_design/score_takes.py [profile ...]

Runs in the TTS environment. Speech recognition catches a model reading its
acting direction or dropping words; the speaker embedding catches identity drift.
"""

import difflib
import glob
import json
import os
import re
import sys
import unicodedata
from pathlib import Path

import numpy as np
import soundfile
import torch
from scipy.signal import resample_poly

HERE = Path(__file__).resolve().parent
CACHE = Path(os.environ.get("TBG_AUDIO_CACHE", Path.home() / ".cache/tbg-audio-factory"))
WHISPER = os.environ.get("TBG_WHISPER_MODEL", "mobiuslabsgmbh/faster-whisper-large-v3-turbo")


def snapshot(repo: str) -> str:
    hub = Path(os.environ.get("HF_HOME", CACHE / "hf")) / "hub"
    return sorted(glob.glob(str(hub / f"models--{repo.replace('/', '--')}/snapshots/*")))[-1]


def plain(text: str) -> str:
    text = unicodedata.normalize("NFKD", text.lower())
    return re.sub(r"[^a-z0-9 ]+", "", "".join(ch for ch in text if not unicodedata.combining(ch))).strip()


def main() -> None:
    spec = json.loads((HERE / "voices.json").read_text())
    wanted = sys.argv[1:] or list(spec["profiles"])
    from faster_whisper import WhisperModel

    local = sorted(glob.glob(str(Path.home() / f".cache/huggingface/hub/models--{WHISPER.replace('/', '--')}/snapshots/*")))
    # CPU keeps the recognizer independent of the CUDA build the TTS stack ships with.
    listener = WhisperModel(local[-1] if local else WHISPER, device="cpu", compute_type="int8", cpu_threads=12)
    heard = {}
    for name in wanted:
        root = CACHE / "voices/takes" / name
        # Takes scored by an earlier run keep their transcript: only new files are recognized.
        earlier = root / "scores.json"
        known = {(row["file"], row["text"]): row["heard"] for row in json.loads(earlier.read_text())} if earlier.exists() else {}
        for item in json.loads((root / "index.json").read_text()):
            if (item["file"], item["text"]) in known:
                heard[(name, item["file"])] = known[(item["file"], item["text"])]
                continue
            # Decode here: the recognizer only needs 16 kHz mono samples.
            audio, rate = soundfile.read(root / item["file"], dtype="float32")
            audio = resample_poly(audio, 16000, rate).astype(np.float32)
            segments, _ = listener.transcribe(audio, language=item["locale"][:2], beam_size=2,
                                              condition_on_previous_text=False)
            heard[(name, item["file"])] = " ".join(segment.text for segment in segments).strip()
    del listener
    torch.cuda.empty_cache()

    from qwen_tts import Qwen3TTSModel

    speaker = Qwen3TTSModel.from_pretrained(snapshot(spec["model"]["speaker"]), device_map="cuda:0", dtype=torch.bfloat16)

    def embedding(path: Path) -> np.ndarray:
        audio, rate = soundfile.read(path, dtype="float32")
        prompt = speaker.create_voice_clone_prompt(ref_audio=(audio, rate), x_vector_only_mode=True)[0]
        vector = prompt.ref_spk_embedding.float().cpu().numpy().ravel()
        return vector / (np.linalg.norm(vector) + 1e-9)

    for name in wanted:
        root = CACHE / "voices/takes" / name
        index = json.loads((root / "index.json").read_text())
        anchors = {item["locale"]: embedding(root / item["file"]) for item in index if item["event"] == "reference"}
        scores = []
        for item in index:
            audio, rate = soundfile.read(root / item["file"], dtype="float32")
            said = heard[(name, item["file"])]
            scores.append({
                **item,
                "heard": said,
                "text_match": round(difflib.SequenceMatcher(None, plain(item["text"]), plain(said)).ratio(), 3),
                "speaker_match": round(float(embedding(root / item["file"]) @ anchors[item["locale"]]), 3),
                "cross_language_match": round(float(anchors["pt-BR"] @ anchors["en-US"]), 3),
                "duration_s": round(len(audio) / rate, 2),
            })
        (root / "scores.json").write_text(json.dumps(scores, indent=1, ensure_ascii=False) + "\n")
        print(f"{name}: {len(scores)} takes scored", flush=True)


if __name__ == "__main__":
    main()
