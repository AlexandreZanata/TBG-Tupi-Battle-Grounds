"""Recipe loading: strict schema, bounded values and resolved defaults (ART-013)."""

import hashlib
import math

from .log import EXIT_USAGE, FactoryError
from .paths import ASSET_SOURCE, LIMITS, TYPE_DIRECTORIES, is_asset_id
from .registry import BINDABLE_KINDS, parse_strict
from .templates import TEMPLATES

SCHEMA_VERSION = 1
_REQUIRED = {"schema_version", "id", "template", "seed"}
_OPTIONAL = {"placeholder", "definitions"}


def _fail(asset_id, message, hint=""):
    raise FactoryError("recipe.invalid", message, hint, EXIT_USAGE, asset_id=asset_id)


def find(asset_id):
    """Locate the single recipe file for an asset ID without listing arbitrary paths."""
    if not is_asset_id(asset_id):
        _fail(asset_id, f"{asset_id!r} is not a valid asset ID", "use [a-z][a-z0-9_]{0,63}")
    matches = [ASSET_SOURCE / directory / f"{asset_id}.json" for directory in TYPE_DIRECTORIES.values()]
    matches = [path for path in matches if path.is_file()]
    if len(matches) != 1:
        _fail(asset_id, f"expected exactly one recipe for {asset_id!r}, found {len(matches)}",
              "create asset_source/<type directory>/<id>.json")
    return matches[0]


def all_ids():
    return sorted(
        path.stem
        for directory in TYPE_DIRECTORIES.values()
        for path in (ASSET_SOURCE / directory).glob("*.json")
        if is_asset_id(path.stem)
    )


def _resolve_sections(asset_id, recipe, template):
    resolved = {}
    for section, specs in template["sections"].items():
        given = recipe.get(section, {})
        if not isinstance(given, dict) or set(given) - set(specs):
            _fail(asset_id, f"section {section!r} accepts only {sorted(specs)}")
        resolved[section] = {}
        for name, (low, high, default) in specs.items():
            value = given.get(name, default)
            if type(value) not in (int, float) or not math.isfinite(value) or not low <= value <= high:
                _fail(asset_id, f"{section}.{name} must be a number in [{low}, {high}]",
                      f"the template default is {default}")
            if section == "anatomy" and name == "survivor" and int(value) != value:
                _fail(asset_id, "anatomy.survivor must be one of the four discrete style IDs (0 through 3)")
            resolved[section][name] = float(value)
    return resolved


def load(asset_id):
    """Return the resolved recipe: validated input plus defaults and provenance hashes."""
    path = find(asset_id)
    raw = path.read_bytes()
    recipe = parse_strict(raw, LIMITS["recipe_bytes"])
    if not isinstance(recipe, dict):
        _fail(asset_id, "the recipe must be a JSON object")
    template = TEMPLATES.get(recipe.get("template"))
    if template is None:
        _fail(asset_id, f"unknown template {recipe.get('template')!r}", f"choose one of {sorted(TEMPLATES)}")
    allowed = _REQUIRED | _OPTIONAL | set(template["sections"])
    if not _REQUIRED <= set(recipe) or set(recipe) - allowed:
        _fail(asset_id, f"keys must include {sorted(_REQUIRED)} and stay within {sorted(allowed)}")
    if recipe["schema_version"] != SCHEMA_VERSION or recipe["id"] != asset_id:
        _fail(asset_id, f"schema_version must be {SCHEMA_VERSION} and id must equal the file name")
    if path.parent.name != TYPE_DIRECTORIES[template["type"]]:
        _fail(asset_id, f"{template['type']} recipes live in asset_source/{TYPE_DIRECTORIES[template['type']]}/")
    if type(recipe["seed"]) is not int or not 0 <= recipe["seed"] < 2**31:
        _fail(asset_id, "seed must be an integer in [0, 2^31)")
    definitions = recipe.get("definitions", [])
    if not isinstance(definitions, list) or any(
        not isinstance(item, dict) or set(item) != {"kind", "id"} or item["kind"] not in BINDABLE_KINDS
        for item in definitions
    ):
        _fail(asset_id, f"definitions must list kind and id pairs with kind in {list(BINDABLE_KINDS)}")
    if type(recipe.get("placeholder", False)) is not bool:
        _fail(asset_id, "placeholder must be a boolean")
    return {
        "schema_version": SCHEMA_VERSION,
        "id": asset_id,
        "type": template["type"],
        "template": recipe["template"],
        "seed": recipe["seed"],
        "placeholder": recipe.get("placeholder", False),
        "definitions": definitions,
        "sections": _resolve_sections(asset_id, recipe, template),
        "source": {"path": path.relative_to(ASSET_SOURCE.parent).as_posix(), "sha256": hashlib.sha256(raw).hexdigest()},
    }
