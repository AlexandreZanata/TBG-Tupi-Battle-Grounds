"""Build the bilingual recording list from the authoritative world and Chronicles catalogs."""

from collections import defaultdict
import json
from pathlib import Path
import re

LOCALES = ("pt_br", "en_us")
STAGES = ("offer", "active", "ready", "done")
KEY = re.compile(r"[a-z][a-z0-9_-]{0,63}\Z")
CALIBRATION = {
    "pt_br": "O vento muda na fronteira. Escute antes de escolher a trilha.",
    "en_us": "The wind shifts on the frontier. Listen before choosing a trail.",
}


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def bilingual(text, where):
    if not isinstance(text, dict) or set(text) != set(LOCALES):
        raise ValueError(f"{where}: both locales are required")
    for locale, line in text.items():
        if not isinstance(line, str) or not line.strip() or len(line) > 220 or any(ord(c) < 32 for c in line):
            raise ValueError(f"{where}/{locale}: expected one nonempty line of at most 220 characters")
    return text


def residents(root):
    world = {}
    for path in sorted((root / "content/regions").glob("*.json")):
        region = read(path)
        npcs = [service["npc"] for service in region.get("settlement_services", [])]
        for npc in [*npcs, *region.get("farmers", [])]:
            npc_id = npc["id"]
            if npc_id in world:
                raise ValueError(f"duplicate resident {npc_id}")
            world[npc_id] = region["id"], npc
    return world


def profile_check(world, profiles):
    if world.keys() != profiles.keys():
        raise ValueError(f"voice casting mismatch: world-only {sorted(world.keys() - profiles.keys())}, "
                         f"profile-only {sorted(profiles.keys() - world.keys())}")
    distinct = defaultdict(set)
    for npc_id, profile in profiles.items():
        region, npc = world[npc_id]
        if not KEY.fullmatch(npc_id) or profile["region"] != region or profile["name"] != npc["name"]:
            raise ValueError(f"{npc_id}: wrong resident identity")
        if npc.get("voice_profile_id") != npc_id:
            raise ValueError(f"{npc_id}: missing matching voice profile")
        for field in ("gender", "age_band", "temperament"):
            if profile[field] != npc.get(field):
                raise ValueError(f"{npc_id}: inconsistent {field}")
        if profile["gender"] not in ("male", "female", "nonbinary") or profile["age_band"] not in ("young", "adult", "elder"):
            raise ValueError(f"{npc_id}: unsupported casting labels")
        bilingual(profile["role"], npc_id)
        barks = profile["barks"]
        if not 3 <= len(barks) <= 5:
            raise ValueError(f"{npc_id}: expected 3–5 barks")
        for index, bark in enumerate(barks, 1):
            bilingual(bark, f"{npc_id}/bark-{index}")
        if set(profile["locales"]) != set(LOCALES):
            raise ValueError(f"{npc_id}: voice presets need both locales")
        for locale, preset in profile["locales"].items():
            if not re.fullmatch(r"default_[0-9a-f]{16}", preset["speaker_id"]):
                raise ValueError(f"{npc_id}/{locale}: expected a shipped ZONOS voice")
            if not 6.5 <= preset["condition_values"]["speaking_rate"] <= 29:
                raise ValueError(f"{npc_id}/{locale}: speaking rate out of range")
            if blend := preset.get("blend"):
                if (not re.fullmatch(r"default_[0-9a-f]{16}", blend["speaker_id"])
                        or blend["speaker_id"] == preset["speaker_id"] or not 0 < blend["weight"] < 1):
                    raise ValueError(f"{npc_id}/{locale}: invalid shipped-voice blend")
            signature = json.dumps(preset, sort_keys=True)
            if signature in distinct[region, locale]:
                raise ValueError(f"{npc_id}/{locale}: duplicate voice settings in {region}")
            distinct[region, locale].add(signature)


def quest_lines(root, world):
    seen = set()
    cues = read(root / "content/audio/npc_cues.json")
    for name in ("accept", "refused"):
        bilingual(cues[name], name)
    for path in sorted((root / "content/backend/quests").glob("*.json")):
        for quest in read(path).get("quests", []):
            key, giver, receiver = quest["id"], quest.get("giver"), quest.get("turn_in")
            if not KEY.fullmatch(key) or key in seen:
                raise ValueError(f"invalid or duplicate quest {key}")
            seen.add(key)
            if receiver is None or receiver not in world or (giver and giver not in world):
                raise ValueError(f"{key}: invalid settlement giver or turn-in")
            active_npcs = {giver or receiver, receiver}
            for step in quest["steps"]:
                for objective in step["objectives"]:
                    target = objective["target"]
                    if objective["kind"] == "interact_with_npc" and target not in world:
                        raise ValueError(f"{key}: Talk target {target} is not a resident")
                    if objective["kind"] == "deliver_item":
                        npc = (objective.get("waypoint") or {}).get("at", {}).get("npc")
                        if npc:
                            if npc not in world:
                                raise ValueError(f"{key}: delivery target {npc} is not a resident")
                            active_npcs.add(npc)
            sources = {"offer": {giver or receiver}, "active": active_npcs, "ready": {receiver},
                       "done": {giver or receiver, receiver}}
            for stage in STAGES:
                line = bilingual(quest["dialogue"][stage], f"{key}/{stage}")
                for npc in sorted(sources[stage]):
                    yield npc, f"{key}--{stage}", line
            # The shared confirmation and refusal cues are recorded once for each speaker.
            # A quest selects these only after the authoritative action result.
            yield giver or receiver, "accept", cues["accept"]
            yield giver or receiver, "refused", cues["refused"]
            yield receiver, "refused", cues["refused"]


def catalogue(root):
    world = residents(root)
    voices = read(root / "content/audio/npc_voices.json")
    if voices["version"] != 1:
        raise ValueError("unsupported casting version")
    profiles = voices["profiles"]
    profile_check(world, profiles)
    rows = {(npc, line_id): line for npc, line_id, line in quest_lines(root, world)}
    for npc, profile in profiles.items():
        for index, bark in enumerate(profile["barks"], 1):
            rows[npc, f"bark-{index}"] = bark
        rows[npc, "calibration"] = CALIBRATION
    return profiles, rows


def pronunciation(line, table, locale):
    for written, locales in table.items():
        spoken = locales.get(locale)
        if spoken:
            line = re.sub(r"(?<!\w)" + re.escape(written) + r"(?!\w)", spoken, line)
    return line
