"""Render field-guard and relic-scout voice profiles from licensed bilingual explorer recordings."""

import array
import hashlib
import json
import math
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2] / "assets/audio"
PROFILES = {
    "field_guard": "rubberband=pitch=0.89:tempo=1.06:formant=shifted,highpass=f=88,equalizer=f=980:t=q:w=1.1:g=1.3",
    "relic_scout": "rubberband=pitch=1.27:tempo=1.02:formant=shifted,highpass=f=118,equalizer=f=3200:t=q:w=1.3:g=1.5",
}
EVENTS = ("greeting", "combat", "mount", "hurt", "victory", "idle")


def render(source, profile, treatment):
    relative = source["path"].replace("/explorer_default/", f"/{profile}/")
    path = ROOT / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", str(ROOT / source["path"]),
                    "-af", treatment + ",alimiter=limit=0.75:level=0", "-ar", "48000", "-ac", "1",
                    "-map_metadata", "-1", "-flags:a", "+bitexact", "-fflags", "+bitexact", "-c:a", "libvorbis",
                    "-q:a", "4", str(path)], check=True)
    pcm = array.array("f", subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(path), "-f", "f32le", "-"]))
    row = {**source, "id": source["id"].replace("explorer", profile), "path": relative,
           "character_id": profile, "duration_s": round(len(pcm) / 48000, 3),
           "size_bytes": path.stat().st_size, "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
           "generator_mode": "roster:licensed_voice_variation",
           "peak_db": round(20 * math.log10(max(map(abs, pcm))), 1),
           "rms_db": round(10 * math.log10(sum(x*x for x in pcm)/len(pcm)), 1)}
    return row


if __name__ == "__main__":
    file = ROOT / "manifest.json"
    doc = json.loads(file.read_text())
    resources = {entry["id"]: entry for entry in doc["assets"]}
    for entry in list(resources.values()):
        if entry.get("character_id") == "explorer_default" and entry["event"] in EVENTS and entry["id"].endswith("_01"):
            for profile, filtergraph in PROFILES.items():
                cue = render(entry, profile, filtergraph)
                resources[cue["id"]] = cue
    doc["assets"] = sorted(resources.values(), key=lambda entry: entry["id"])
    file.write_text(json.dumps(doc, indent=2, ensure_ascii=False) + "\n")
