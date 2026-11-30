# AF06 — Humanoid generator

## Dependencies

AF05, so the shared rigging and animation modules are stable.

## Objective

Build `humanoid_v1`, a base body prepared for masculine and feminine variations, with its skeleton and clips.

## Contracts

ART-004, ART-002, ART-003, ART-006 and ART-001.

## Affected files

`tools/assets/generators/humanoid/`, `asset_source/characters/` and `assets/characters/`.

## Work order

1. Build continuous topology with joint loops and fix the joint list of ART-004.
2. Vary height, width, proportions, face, skin color and hair by parameters and shape keys applied before export.
3. Reject variations that break the family topology or joints.
4. Author Idle, Walk, Run, Attack, Hit, Death and the four mounted clips.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. Two body variations must share the joint set and topology signature.

## Acceptance

An animated humanoid is exported with at least two body variations from one generator.

## Evidence

`docs/assets/evidence/AF06-HUMANOID.md`.

## Limitations

Faces and hands are the hardest regions for a procedural body. Hair and clothing start minimal.

## Next phase

AF07.
