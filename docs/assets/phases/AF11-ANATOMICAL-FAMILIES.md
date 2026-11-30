# AF11 — More anatomical families

## Dependencies

AF03 to AF08 proven on the raptor and the humanoid.

## Objective

Show that a new family runs the whole pipeline without rewriting shared modules, starting with a quadruped.

## Contracts

ART-005 and every contract a family touches.

## Affected files

`tools/assets/generators/quadruped/`, its recipes and assets, and `factory/templates.py`.

## Work order

1. Write the anatomical contract of `quadruped_v1` and its template, skeleton, weights, clips, sockets, limits, validator rules and presets.
2. Build a stylized triceratops or an original equivalent as its canonical model.
3. Keep `theropod_heavy_v1`, `sauropod_v1` and `flying_creature_v1` as roadmap entries until they can be produced and validated.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. Confirm the registry, CLI, equipment rules and Asset Lab are unchanged.

## Acceptance

An independent family runs the same complete pipeline and the universal modules stay compatible.

## Evidence

`docs/assets/evidence/AF11-FAMILIES.md`.

## Limitations

No single skeleton serves incompatible anatomies. Each family needs its own approved canonical model.

## Next phase

Continuous production under the workflow in [asset pipeline](../../ASSET-PIPELINE.md).
