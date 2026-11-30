# AF05 — Theropod animation library

## Dependencies

AF04. AF01 for playback evidence.

## Objective

Give the raptor its required clips, authored by Python on the Control Rig and baked to the Game Rig.

## Contracts

ART-006 and ART-005.

## Affected files

`tools/assets/animations/`, the theropod template and its recipes.

## Work order

1. Author Idle, Walk, Run, Attack, Hit and Death, then Roar, TurnLeft, TurnRight and AttackSpecial.
2. Use keyframes, IK, motion curves, tail follow-through, breathing, anticipation and recovery.
3. Keep locomotion in place and record the ground speed each cycle implies.
4. Bake to the Game Rig and read the file back for clips and channels.
5. Add foot contact, sliding and transition checks.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. Play every clip in the Asset Lab and capture representative frames.

## Acceptance

The raptor idles, walks, runs, attacks, reacts to damage and dies with exported clips played in the client.

## Evidence

`docs/assets/evidence/AF05-ANIMATION.md`.

## Limitations

How the client learns of hits and deaths is a P10 and P11 wire decision. No clip result is authoritative.

## Next phase

AF06.
