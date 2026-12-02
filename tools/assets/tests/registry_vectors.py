"""Shared registry vectors: the factory and the client must classify each one alike (ART-011-I09).

Run `python3 -m tests.registry_vectors` from tools/assets to rewrite the file
after a schema change; both test suites read the committed JSON.
"""

import copy
import json
from pathlib import Path

from tests.test_registry import DIGEST, sample

VECTORS = Path(__file__).resolve().parent / "vectors" / "registry.json"


def _entry(document):
    return document["assets"]["raptor_forest"]


def _equipment(with_attach):
    document = sample()
    entry = _entry(document)
    entry.update(type="equipment")
    for key in ("rig", "animations", "locomotion_mm_per_s", "sockets"):
        del entry[key]
    entry["definitions"] = []
    entry["provenance"]["path"] = "equipment/raptor_forest/provenance.json"
    entry["lods"]["lod0"]["path"] = "equipment/raptor_forest/lod0.glb"
    if with_attach:
        entry["attach"] = {"mode": "socket", "socket": "saddle", "rigs": ["theropod_light_v1"]}
    return document


def _placeholder_static():
    document = sample()
    entry = _entry(document)
    entry["placeholder"] = True
    for key in ("rig", "animations", "locomotion_mm_per_s", "sockets"):
        del entry[key]
    return document


def _mutated(mutate):
    document = sample()
    mutate(document)
    return document


def _twin(document):
    twin = copy.deepcopy(_entry(document))
    twin["provenance"]["path"] = "creatures/raptor_twin/provenance.json"
    twin["lods"]["lod0"]["path"] = "creatures/raptor_twin/lod0.glb"
    document["assets"]["raptor_twin"] = twin


def _rename(document, new_id):
    document["assets"][new_id] = document["assets"].pop("raptor_forest")


def build():
    text = lambda document: json.dumps(document, sort_keys=True)  # noqa: E731
    lod = lambda document: _entry(document)["lods"]["lod0"]  # noqa: E731
    cases = [
        ("valid_creature", "ok", sample()),
        ("valid_equipment", "ok", _equipment(True)),
        ("unsupported_version", "registry.unsupported_version", _mutated(lambda d: d.update(schema_version=2))),
        ("unknown_top_level_field", "registry.unknown_field", _mutated(lambda d: d.update(generated_by="x"))),
        ("unknown_entry_field", "registry.unknown_field", _mutated(lambda d: _entry(d).update(script="run.py"))),
        ("missing_entry_field", "registry.unknown_field", _mutated(lambda d: _entry(d).pop("license"))),
        ("path_traversal", "registry.unsafe_path", _mutated(lambda d: lod(d).update(path="../creatures/raptor_forest/lod0.glb"))),
        ("path_absolute", "registry.unsafe_path", _mutated(lambda d: lod(d).update(path="/creatures/raptor_forest/lod0.glb"))),
        ("path_other_asset", "registry.unsafe_path", _mutated(lambda d: lod(d).update(path="creatures/other/lod0.glb"))),
        ("invalid_id", "registry.invalid_id", _mutated(lambda d: _rename(d, "Raptor-Forest"))),
        ("retired_id_reused", "registry.retired_id", _mutated(lambda d: d.update(retired=["old_probe", "raptor_forest"]))),
        ("definition_bound_twice", "registry.dangling_reference", _mutated(_twin)),
        ("creature_without_rig", "registry.malformed", _mutated(lambda d: _entry(d).pop("rig"))),
        ("placeholder_creature_without_rig", "ok", _placeholder_static()),
        ("socket_node_mismatch", "registry.malformed", _mutated(lambda d: _entry(d)["sockets"].update(rider="rider_node"))),
        ("clip_name_not_pascal_case", "registry.malformed", _mutated(lambda d: _entry(d)["animations"].update(idle="idle"))),
        ("lods_not_from_zero", "registry.malformed",
         _mutated(lambda d: _entry(d).update(lods={"lod1": dict(lod(d), path="creatures/raptor_forest/lod1.glb")}))),
        ("empty_file", "asset.size_exceeded", _mutated(lambda d: lod(d).update(bytes=0))),
        ("hd_creature_glb", "ok", _mutated(lambda d: lod(d).update(bytes=16 * 1024**2))),
        ("external_glb_above_hard_bound", "asset.size_exceeded",
         _mutated(lambda d: lod(d).update(bytes=32 * 1024**2 + 1))),
        ("missing_license", "license.missing", _mutated(lambda d: _entry(d).update(license=""))),
        ("equipment_without_attach", "registry.malformed", _equipment(False)),
    ]
    vectors = [{"name": name, "expect": expect, "text": text(document)} for name, expect, document in cases]
    duplicate_asset = text(sample()).replace('"assets": {', '"assets": {"raptor_forest": {}, ', 1)
    duplicate_field = text(sample()).replace('"bytes": 1024', '"bytes": 1024, "bytes": 2048', 1)
    vectors.append({"name": "duplicate_asset_key", "expect": "json.malformed", "text": duplicate_asset})
    vectors.append({"name": "duplicate_nested_key", "expect": "json.malformed", "text": duplicate_field})
    assert DIGEST in vectors[0]["text"]
    return (json.dumps(vectors, indent=2) + "\n").encode("ascii")


if __name__ == "__main__":
    VECTORS.write_bytes(build())
