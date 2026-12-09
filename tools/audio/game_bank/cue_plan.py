"""Plan creature cue rows for profiled species that have none yet.

A newly profiled species names a template species in its ``cues`` entry. The plan copies the
template's runtime routing (events, variant counts, class, priority, distance and gain) under
the new entity key, optionally drops events the species never plays and stretches its voice
lengths. Planned rows exist only in memory until the creature bank installs them; afterwards
the species has rows of its own and planning leaves it alone.
"""

import math

PREFIX = "sfx/creatures/"
# Footsteps keep the template's length: their timing belongs to the gait, not the voice.
FIXED_CLASSES = frozenset({"footstep"})
# Rendering fills these in; until then a planned row carries no measured values.
UNRENDERED = {"sha256": "", "size_bytes": 0, "rms_db": 0.0, "peak_db": 0.0, "generator_mode": ""}


def _stem(entity: str, event: str, number: str) -> str:
    return f"{entity.replace('-', '_')}_{event}_{number}"


def _stretch(spec: dict, row: dict) -> float:
    if row.get("class") in FIXED_CLASSES:
        return 1.0
    stretch = spec.get("stretch", {})
    factor = float(stretch.get(row["event"], stretch.get("*", 1.0)))
    if not 0.5 <= factor <= 2.5:
        raise ValueError(f"cue stretch {factor} out of range for {row['entity_key']}")
    return factor


def planned(entity: str, spec: dict, rows: list[dict], registry: dict) -> list[tuple[dict, dict]]:
    """Rows and placeholder provenance for ``entity`` derived from its template's rows."""
    template = spec["template"]
    omit = set(spec.get("omit", ()))
    source = [row for row in rows if row["entity_key"] == template and row["path"].startswith(PREFIX)]
    if not source:
        raise ValueError(f"cue template {template!r} for {entity!r} has no creature rows")
    unknown = omit - {row["event"] for row in source}
    if unknown:
        raise ValueError(f"{entity!r} omits events its template lacks: {sorted(unknown)}")
    plan = []
    for row in source:
        if row["event"] in omit:
            continue
        number = row["path"].rsplit("_", 1)[1].removesuffix(".ogg")
        stem = _stem(entity, row["event"], number)
        game_input = registry.get(row["id"], {}).get("game_input", {})
        duration = float(game_input.get("duration_s", row["duration_s"])) * _stretch(spec, row)
        loudness = float(game_input.get("lufs_m", row["lufs_m"]))
        if not .05 <= duration <= 30. or not math.isfinite(loudness):
            raise ValueError(f"invalid planned cue length or level for {stem}")
        duration = round(duration, 3)
        cue = {**row, **{field: UNRENDERED[field] for field in row if field in UNRENDERED}}
        cue.update(id=f"sfx_{stem}", path=f"{PREFIX}{stem}.ogg", entity_key=entity,
                   duration_s=duration, lufs_m=loudness)
        plan.append((cue, {"game_input": {"duration_s": duration, "lufs_m": loudness}}))
    return plan


def extend(entries: list[dict], registry: dict, profiles: dict) -> int:
    """Append planned rows after the creature block, in profile order; returns the count."""
    present = {row["entity_key"] for row in entries if row["path"].startswith(PREFIX)}
    rows = []
    for entity, profile in profiles.items():
        spec = profile.get("cues")
        if spec is None or entity in present:
            continue
        for cue, record in planned(entity, spec, entries, registry):
            if cue["id"] in registry:
                raise ValueError(f"planned cue {cue['id']} already has provenance")
            rows.append(cue)
            registry[cue["id"]] = record
    if rows:
        last = max(index for index, row in enumerate(entries) if row["path"].startswith(PREFIX))
        entries[last + 1:last + 1] = rows
    return len(rows)
