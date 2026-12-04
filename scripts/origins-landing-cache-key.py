#!/usr/bin/env python3
"""Stamps one release key on the landing's stylesheets, scripts and modules.

Usage: origins-landing-cache-key.py SITE_DIR KEY

Browsers keep /assets for hours (the CDN's browser cache TTL), so a new landing read with an
old stylesheet breaks for returning visitors. Every page link to /assets/*.css or *.js and
every relative module import gets ?v=KEY; i18n.js forwards its own query to the dictionaries.
"""
import re
import sys
from pathlib import Path

PAGE_ASSET = re.compile(r'((?:href|src)=")(/assets/[^"?#]+\.(?:css|js))(")')
MODULE_IMPORT = re.compile(r'((?:\bfrom|\bimport)\s*\(?\s*["\'])(\.{1,2}/[^"\'?#]+\.js)(["\'])')


def stamp(path, pattern, key):
    text = path.read_text(encoding="utf-8")
    stamped, count = pattern.subn(lambda m: f"{m[1]}{m[2]}?v={key}{m[3]}", text)
    path.write_text(stamped, encoding="utf-8")
    return count


def main():
    if len(sys.argv) != 3 or not re.fullmatch(r"[0-9A-Za-z.-]+", sys.argv[2]):
        sys.exit(__doc__)
    site, key = Path(sys.argv[1]), sys.argv[2]
    pages = sum(stamp(page, PAGE_ASSET, key) for page in sorted(site.rglob("*.html")))
    modules = sum(stamp(module, MODULE_IMPORT, key) for module in sorted(site.glob("assets/js/*.js")))
    if not pages or not modules:
        sys.exit(f"Nothing to stamp in {site}: {pages} page assets, {modules} module imports")
    print(f"Stamped {pages} page assets and {modules} module imports with ?v={key}")


if __name__ == "__main__":
    main()
