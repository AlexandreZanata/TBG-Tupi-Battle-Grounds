# AF02 — CLI and headless Blender

## Dependencies

AF00. A Blender 4.5 LTS executable through `TBG_BLENDER` or `PATH`.

## Objective

Give agents one terminal entry point that generates, validates and publishes assets through Blender in background mode.

## Contracts

ART-013 for recipes and commands, ART-012 for checks and reports, ART-011 for export and the registry, ART-014 for provenance.

## Affected files

`tools/assets/`, `asset_source/`, `assets/` and `.gitattributes`.

## Work order

1. `doctor` checks Python, Blender, the exporter, directories and the registry.
2. Recipes are strict bounded JSON that select a template from a fixed table.
3. Blender runs with factory settings, offline, without script auto-execution, under a time limit and a host lock.
4. An independent reader validates the exported file.
5. Publish only after every structural check passes, then update the registry atomically.
6. Cache by recipe, generator sources, generator version and Blender version.
7. Ship two fixtures: the orientation probe and the rig probe.
8. Render previews of the published file.

## Tests and scoped verification

```sh
python3 tools/assets/cli.py doctor
python3 tools/assets/cli.py build --changed
python3 tools/assets/cli.py validate --all
python3 tools/assets/cli.py registry --check
python3 -m unittest discover -s tools/assets/tests -t tools/assets
```

Blender builds take the factory lock, not the Cargo validation lock.

## Acceptance

An agent generates and validates a test asset from the terminal alone.

## Evidence

[Factory evidence](../evidence/AF02-FACTORY.md).

## Limitations

One host and one Blender build. No permanent Blender installation. Templates are test geometry.

## Next phase

AF01.
