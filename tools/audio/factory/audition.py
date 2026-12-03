"""Write a self-contained audition page: every new cue beside the cue it replaces."""

import base64
import html
import json
import os
import subprocess
from pathlib import Path

from factory import catalog
from factory.paths import ASSETS, REPO

STYLE = """
:root{color-scheme:light dark;--bg:#f6f4ef;--card:#fff;--ink:#1f2421;--muted:#667067;--line:#d9d5ca;--accent:#2f6b4f;--old:#8a5a2b}
@media (prefers-color-scheme:dark){:root{--bg:#161a17;--card:#1f2521;--ink:#e8ece6;--muted:#9aa59c;--line:#2f3832;--accent:#7fcfa4;--old:#d9a56b}}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--ink);font:15px/1.45 system-ui,sans-serif}
main{max-width:1080px;margin:0 auto;padding:20px 16px 60px}h1{font-size:22px;margin:0 0 4px}h2{font-size:18px;margin:34px 0 4px}
p{margin:4px 0 10px;color:var(--muted)}section{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:12px 14px;margin:10px 0}
h3{font-size:15px;margin:0 0 8px}.row{display:flex;flex-wrap:wrap;gap:8px 14px;align-items:center;margin:6px 0}
.tag{font-size:12px;color:var(--muted);min-width:150px}.new .tag b{color:var(--accent)}.old .tag b{color:var(--old)}
audio{height:32px;width:250px;max-width:100%}small{color:var(--muted)}nav a{margin-right:12px;color:var(--accent)}
"""


def _data(raw: bytes) -> str:
    return "data:audio/ogg;base64," + base64.b64encode(raw).decode()


def _base() -> str:
    """The commit whose audio counts as "before": where this branch left the main line."""
    wanted = os.environ.get("TBG_AUDITION_BASE", "origin/main")
    done = subprocess.run(["git", "-C", str(REPO), "merge-base", "HEAD", wanted], capture_output=True, text=True)
    return done.stdout.strip() if done.returncode == 0 and done.stdout.strip() else "HEAD"


def _head(path: str) -> bytes | None:
    done = subprocess.run(["git", "-C", str(REPO), "show", f"{_base()}:assets/audio/{path}"], capture_output=True)
    return done.stdout if done.returncode == 0 else None


def _player(label: str, detail: str, raw: bytes, kind: str) -> str:
    return (f'<div class="row {kind}"><span class="tag"><b>{html.escape(label)}</b><br>{html.escape(detail)}</span>'
            f'<audio controls preload="none" src="{_data(raw)}"></audio></div>')


def write(recipes: list[str], out: Path) -> Path:
    """Build `audition.html` for the given recipes, or for every factory cue."""
    manifest, registry = catalog.load_manifest(), catalog.load_registry()
    previous = json.loads(_head("manifest.json") or b'{"assets": []}')["assets"]
    groups: dict[str, dict[tuple, list[dict]]] = {}
    for row in manifest["assets"]:
        mode = row.get("generator_mode", "")
        if not mode.startswith("factory:"):
            continue
        recipe = mode[len("factory:"):].split("@")[0]
        if recipes and recipe not in recipes:
            continue
        if row["category"] == "voice":
            key = (row["character_id"], row["locale"], row["event"])
        elif row["category"] == "ambient":
            key = (row["region_key"], "ambience loop", "")
        else:
            key = (row["entity_key"], row["event"], row.get("surface", ""))
        groups.setdefault(recipe, {}).setdefault(key, []).append(row)
    parts = [f"<!doctype html><html lang='en'><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'>"
             f"<title>TBG audio audition</title><style>{STYLE}</style><main><h1>TBG Origins audio audition</h1>"
             "<p>New cues (green) beside the cue they replace on the main line (brown). Every file is embedded; the page works offline.</p><nav>"]
    parts += [f'<a href="#{html.escape(recipe)}">{html.escape(recipe)}</a>' for recipe in sorted(groups)]
    parts.append("</nav>")
    for recipe in sorted(groups):
        parts.append(f'<h2 id="{html.escape(recipe)}">{html.escape(recipe)}</h2>')
        for key, rows in sorted(groups[recipe].items()):
            first = rows[0]
            sources = {used["key"]: used for row in rows for used in registry.get(row["id"], {}).get("sources", [])}
            credit = ", ".join(f"{used['title']} ({used['author']}, {used['license']})" for used in sources.values())
            model = registry.get(first["id"], {}).get("model")
            parts.append(f"<section><h3>{html.escape(' · '.join(part for part in key if part))}</h3>")
            for row in sorted(rows, key=lambda item: item["id"]):
                text = registry.get(row["id"], {}).get("text", "")
                detail = f"{row['duration_s']:.2f}s · peak {row['peak_db']} dB · {row.get('lufs_m', '?')} LUFS-M"
                parts.append(_player(text or row["id"], detail, (ASSETS / row["path"]).read_bytes(), "new"))
            for old in previous:
                same = (old["category"] == first["category"] and old.get("entity_key") == first.get("entity_key")
                        and old.get("character_id") == first.get("character_id") and old.get("locale") == first.get("locale")
                        and (old.get("event") == first.get("event") or first["category"] == "ambient")
                        and old.get("region_key", "") == first.get("region_key", "")
                        and not old.get("generator_mode", "").startswith("factory:"))
                raw = _head(old["path"]) if same else None
                if raw:
                    parts.append(_player(f"before: {old['id']}", old.get("generator_mode", ""), raw, "old"))
            origin = f"Model: {model}" if model else f"Sources: {credit}" if credit else "Synthesis layers only"
            parts.append(f"<small>{html.escape(origin)}</small></section>")
    parts.append("</main></html>")
    out.mkdir(parents=True, exist_ok=True)
    target = out / "audition.html"
    target.write_text("".join(parts))
    return target
