"""Find and fetch Freesound recordings through the public site, recording licence and author.

Freesound serves a lossy preview of every sound under the sound's own licence.
The factory uses those previews because original files need a signed-in account.
"""

import html
import re
import time
import urllib.parse
import urllib.request

AGENT = "tbg-audio-factory/1 (game audio research; polite single-thread fetch)"
LICENSES = {"cc0": "Creative Commons 0", "by": "Attribution"}
_last_request = 0.0


def _get(url: str) -> bytes:
    global _last_request
    wait = 1.2 - (time.monotonic() - _last_request)
    if wait > 0:
        time.sleep(wait)
    request = urllib.request.Request(url, headers={"User-Agent": AGENT})
    with urllib.request.urlopen(request, timeout=40) as response:
        data = response.read()
    _last_request = time.monotonic()
    return data


def search(query: str, license_key: str = "cc0", pages: int = 1, sort: str = "") -> list[dict]:
    """Return search hits with id, title, author, duration and preview locations."""
    hits = []
    for page in range(1, pages + 1):
        params = {"q": query, "f": f'license:"{LICENSES[license_key]}"', "page": page}
        if sort:
            params["s"] = sort
        text = _get("https://freesound.org/search/?" + urllib.parse.urlencode(params)).decode("utf-8", "replace")
        blocks = re.findall(r'<div\s+class="bw-player"(.*?)tabindex', text, re.S)
        for block in blocks:
            field = lambda name: html.unescape((re.search(rf'data-{name}="([^"]*)"', block) or [None, ""])[1])
            if not field("sound-id"):
                continue
            hits.append(
                {
                    "id": int(field("sound-id")),
                    "title": field("title"),
                    "author": field("username"),
                    "duration_s": round(float(field("duration") or 0), 2),
                    "downloads": int(field("num-downloads") or 0),
                    "preview": field("ogg").replace("-lq.", "-hq."),
                    "spectrum": field("spectrum").replace("_M.", "_L."),
                    "license": license_key,
                }
            )
        if len(blocks) < 15:
            break
    return hits


def describe(sound_id: int, author: str) -> dict:
    """Read the public sound page: licence link, tags and the author's description."""
    url = f"https://freesound.org/people/{urllib.parse.quote(author)}/sounds/{sound_id}/"
    text = _get(url).decode("utf-8", "replace")
    licence = re.search(r'href="(https?://creativecommons\.org/[^"]+)"', text)
    description = re.search(r'<div id="soundDescriptionSection"[^>]*>(.*?)</div>', text, re.S)
    tags = re.findall(r'/browse/tags/([^/"]+)/"', text)
    clean = re.sub(r"<[^>]+>", " ", description[1]) if description else ""
    return {
        "page": url,
        "license_url": licence[1] if licence else "",
        "tags": sorted(set(tags)),
        "description": " ".join(html.unescape(clean).split())[:400],
    }


def fetch(url: str) -> bytes:
    return _get(url)
