"""Report which local generative models this machine can run, without downloading anything."""

import os
import shutil
from pathlib import Path

from factory.paths import CACHE

# Voices use Qwen3-TTS (Apache-2.0). Stable Audio 3 Small SFX is gated: its owner
# must accept the model terms on Hugging Face and sign in before the weights load.
MODELS = {
    "Qwen/Qwen3-TTS-12Hz-1.7B-VoiceDesign": "voice identity design (Apache-2.0)",
    "Qwen/Qwen3-TTS-12Hz-1.7B-Base": "consistent lines from the approved reference (Apache-2.0)",
    "stabilityai/stable-audio-3-small-sfx": "text-to-SFX candidates (gated, Stability AI Community License)",
}


def hub() -> Path:
    return Path(os.environ.get("HF_HOME", CACHE / "hf")) / "hub"


def cached(repo: str) -> bool:
    return (hub() / f"models--{repo.replace('/', '--')}" / "snapshots").exists()


def tts_python() -> Path:
    """Interpreter of the separate environment that carries the TTS stack."""
    return Path(os.environ.get("TBG_TTS_PYTHON", CACHE / "venv-tts/bin/python"))


def report() -> list[str]:
    lines = [f"tts interpreter  {'ok' if tts_python().exists() else 'missing'}  {tts_python()}"]
    lines.append(f"hf sign-in       {'present' if shutil.which('hf') and (Path.home() / '.cache/huggingface/token').exists() else 'absent (gated models unavailable)'}")
    for repo, role in MODELS.items():
        lines.append(f"  {'cached ' if cached(repo) else 'absent '} {repo}: {role}")
    return lines
