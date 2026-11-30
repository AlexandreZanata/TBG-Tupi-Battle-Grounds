# SR03 — Idle, Walk and Attack refinement

**State** — Implemented.

## Dependencies

SR01.

## Owning module

AF05 animation library (`theropod_light_v1` clips). SR phases refine these owners; they do not duplicate them.

## Objective

Natural Idle, Walk and Attack on the new rest pose without changing authoritative timing.

## Affected files

`tools/assets/generators/theropod_sr/motion.py`.

## Work order

1. Idle: breathing, weight shift with planted feet, head look-around, jaw breath, tail S-wave.
2. Walk: duty factor 0.56, stance travel equal to 1.4 m/s, pelvis bob and sway, digitigrade foot roll, swing fold and toe curl, counter-rotated head, lagging tail.
3. Attack: anticipation with the jaw opening to 40°, lunge with neck extension, jaw closed at frame 7, recoil and settle by frame 24.
4. Run is not added: the prototype has one locomotion speed.

## Tests and scoped verification

The factory validator checks clip names, durations and loop closure; Blender renders of Walk and Attack frames; the prototype plays the clips. Follow the [validation policy](../../VALIDATION.md): minimal checks per front, the union at consolidation.

## Acceptance

Clip lengths 72/30/24 frames at 30 Hz, contact frame 7, zero foot slip at the reference speed.

## Evidence

Walk and Attack frame strips; Linux prototype video.
