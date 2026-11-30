# ART-013 — Procedural generation

**ID** — `ART-013`

**Version** — 0.1.0

**Status** — Partially implemented. The CLI, recipes, headless Blender runner, cache, host lock and two fixture templates work. No anatomical template exists yet.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Agents producing assets and the CI.

## Objective and scope

Define how an asset is produced from a declarative recipe through Blender
in background mode, without a graphical session, paid service or runtime
dependency. Blender and Python never run inside the game.

## Inputs and outputs

- **Input** — One recipe at `asset_source/<type directory>/<asset id>.json`,
  the template it names and
  [`config/factory.json`](../../../tools/assets/config/factory.json).
- **Output** — Published files and a registry entry under ART-011, a report
  under ART-012, structured logs and an exit code.

## Data format

```json
{
  "schema_version": 1,
  "id": "fixture_rig_probe",
  "template": "probe_rig_v1",
  "seed": 0,
  "dimensions": { "segment_length_m": 0.5 }
}
```

Required keys are `schema_version`, `id`, `template` and `seed`. Optional
keys are `placeholder`, `definitions` and the sections the template
declares, each a flat object of bounded numbers. A template declares its
type, rig, parameter ranges and defaults, bones, clips, sockets and markers
in [`factory/templates.py`](../../../tools/assets/factory/templates.py).

| Command | Effect |
| --- | --- |
| `doctor` | Checks Python, Blender and its series, the bundled glTF exporter, directories and the registry. |
| `list` | Lists recipes and published assets with review and report state. |
| `build <id>…`, `build --changed`, `--force` | Generates, validates and publishes. Unchanged inputs are skipped. |
| `validate <id>…`, `validate --all` | Re-checks published files without Blender. |
| `inspect <id> [--lod N]` | Prints metrics read from a published file. |
| `registry [--check] [--refresh]` | Verifies structure, files, bindings and canonical encoding, or rewrites the encoding. |
| `report <id>` | Prints the latest report. |
| `preview <id>` | Imports the published file and renders front, side, back, perspective and wireframe views with Cycles on the CPU. |

Run them as `python3 tools/assets/cli.py <command>`. Results are JSON on
standard output. Progress and failures are JSON lines on standard error.

| Exit code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | The asset or registry failed validation |
| 2 | Invalid command line, recipe or schema input |
| 3 | Blender or a required directory is unavailable |
| 4 | A step exceeded its time limit |
| 5 | The generator failed unexpectedly |
| 75 | The factory host lock is busy. Retry later and never wait |

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-013-I01` | All geometry, rigs, clips, textures and exports are produced in Blender through its Python API in background mode with factory settings, offline mode and script auto-execution disabled. No step needs the graphical interface. |
| `ART-013-I02` | A recipe is strict, bounded data. Unknown keys, out-of-range values, a mismatched ID or location, and an unknown template reject the recipe. Defaults come from the template. |
| `ART-013-I03` | A recipe selects a template by name from a fixed table. It carries no code, path, URL or expression, and nothing in it is evaluated. |
| `ART-013-I04` | One factory build runs per host at a time, under a nonblocking lock, with a time limit and a bounded thread count. A busy lock is a deferral with exit code 75. |
| `ART-013-I05` | The same recipe, generator sources and Blender version reproduce the same structure and metrics. Byte identity is claimed only for an environment where it was observed. |
| `ART-013-I06` | Provenance records the recipe hash, template, seed, generator version and source digest, Blender version and the applied export settings. It carries no timestamp. |
| `ART-013-I07` | The cache key covers the recipe bytes, every generator source, the generator version and the Blender version. A change to any of them rebuilds the asset. |
| `ART-013-I08` | A new asset of an existing template needs only a recipe. A new template adds generator code and a table entry, with no change to the registry, CLI or client. |

## Limits and open decisions

Proposed values are Blender 4.5 LTS as the only supported series, two
threads, 600 seconds per build, 16 KiB per recipe and Python 3.11 or newer
on the host with the standard library only.

- `preview` uses a provisional light and background. ART-001 review
  replaces them with the reference lighting once it exists.
- The factory needs `TBG_BLENDER` or a `blender` on `PATH`. The host used
  for evidence has no permanent Blender installation.
- Scripts that call Blender's Python API may fall under Blender's GPL
  guidance when distributed. ART-014 records that owner decision.

## Compatibility

`generator_version` follows semantic versioning. A change that alters
exported bytes bumps it. A recipe schema change bumps the recipe
`schema_version`, and the factory rejects versions it does not know.

## Errors

Codes include `recipe.invalid`, `blender.missing`, `blender.unsupported`,
`blender.timeout`, `blender.failed`, `factory.busy`, `asset.rejected` and
`path.unsafe`. Each carries a hint that names the file to read or the
command to run. Blender's own output is kept in the work directory.

## Acceptance and required tests

An agent builds and validates a test asset from the terminal alone:
`doctor`, `build --changed`, `validate --all` and `registry --check`. The
recipe tests reject out-of-range values, unknown keys, code-like fields and
unknown templates. The end-to-end test rebuilds the fixtures with `--force`
and expects the registry bytes unchanged. It skips with a stated reason
when Blender is absent.

## Implementation paths

[`cli.py`](../../../tools/assets/cli.py),
[`factory/`](../../../tools/assets/factory/),
[`generators/`](../../../tools/assets/generators/) and
[`asset_source/`](../../../asset_source/).

## Evidence and limitations

[AF02 evidence](../evidence/AF02-FACTORY.md) records the commands and
results with Blender 4.5.17 LTS on Linux. Two forced rebuilds reproduced
identical bytes on that host. No other host, Blender build or operating
system was tested, and the templates so far are plain boxes and a tube.
