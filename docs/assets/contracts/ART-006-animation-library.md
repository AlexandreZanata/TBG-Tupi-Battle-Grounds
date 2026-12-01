# ART-006 — Animation library

**ID** — `ART-006`

**Version** — 0.1.0

**Status** — Partially implemented. The forest pilot provides Idle, Walk and Attack for the offline prototype.

**Owner** — Origins asset pipeline maintainers.

**Consumers** — Template authors, the validator, the client animation binding and presentation.

## Objective and scope

Define the clips each family provides, how they are named, exported and
checked, and how the client selects them. Animation is presentation only.

## Inputs and outputs

Input is a Control Rig animated by Python. Output is baked clips on the
Game Rig inside each LOD file, plus the registry's `animations` and
`locomotion_mm_per_s` maps.

## Data format

A clip has a PascalCase name in the file. The registry maps a lowercase
snake-case state key to it. Clips are sampled at 30 frames per second with
`LINEAR` or `STEP` samplers and contain rotation channels, plus translation
channels where a joint needs them.

| State key | Clip | Loop | Family requirement | Proposed duration |
| --- | --- | --- | --- | --- |
| `idle` | `Idle` | Yes | Required | 2 to 4 s |
| `walk` | `Walk` | Yes | Required | 0.8 to 1.2 s per cycle |
| `run` | `Run` | Yes | Required | 0.5 to 0.7 s per cycle |
| `attack` | `Attack` | No | Required | Up to 0.8 s |
| `hit` | `Hit` | No | Required | Up to 0.5 s |
| `death` | `Death` | No, holds its last pose | Required | Up to 2 s |
| `roar`, `turn_left`, `turn_right`, `attack_special` | `Roar`, `TurnLeft`, `TurnRight`, `AttackSpecial` | Per clip | Complementary for `theropod_light_v1` | Open |
| `ride_idle`, `ride_run`, `mount`, `dismount` | `RideIdle`, `RideRun`, `Mount`, `Dismount` | Ride loops; Mount and Dismount one-shot | Required for `humanoid_v1` (AF06, ADR-0027) | RideIdle 2 s; RideRun the mount's Run cycle; Mount 1.4 s; Dismount 1.1 s |
| `aim`, `shoot`, `reload`, `ride_aim`, `ride_shoot`, `ride_reload` | `Aim`, `Shoot`, `Reload`, `RideAim`, `RideShoot`, `RideReload` | Aim/RideAim loops; Shoot/Reload one-shots | Required for `humanoid_v1` (ADR-0028) | Aim 1.6 s; RideAim 2.0 s; Shoot/RideShoot 0.6 s; Reload/RideReload 1.0 s |

`humanoid_v1` ships Idle, Walk, Run, Hit, Death, the four mounted clips
(ADR-0027), and the six ranged-weapon clips for the Besta Tupi (ADR-0028:
Aim, Shoot, Reload on foot; RideAim, RideShoot, RideReload mounted). On-foot
weapon clips layer over walk/run/idle by masking the biped leg bones; mounted
clips are authored in seat space (ART-007-I07): RideIdle, RideRun, RideAim,
RideShoot and RideReload keep the pelvis on the seat; Mount starts, and
Dismount ends, standing on the mount's ground to its left in the first Idle pose.

## Invariants

| Stable ID | Requirement |
| --- | --- |
| `ART-006-I01` | The server decides position, movement, damage, defeat and every combat result. A clip shows a state the client already holds and no keyframe triggers an authoritative effect (C022-I03, C012-I03). |
| `ART-006-I02` | Locomotion clips are in place. The entity's displacement comes only from synchronized state. |
| `ART-006-I03` | Clips animate deform joints below `root` with rotation and translation only. `root`, `rig`, `asset_root`, sockets and scale are never animated. |
| `ART-006-I04` | Clips are authored on the Control Rig and baked to the Game Rig before export. The exported file is then read back and must contain every clip with valid channels. |
| `ART-006-I05` | A looping clip returns to its first pose within tolerance. A one-shot clip does not need to. |
| `ART-006-I06` | An asset exports exactly its family's clip set, and every LOD of an asset exposes the same clip names. |
| `ART-006-I07` | A locomotion state records the ground speed its foot contacts imply. The client scales playback to the entity's actual speed to limit foot sliding. |
| `ART-006-I08` | The client requests states by registry key. An unknown key keeps the current clip. Animation state, pose and playback time are per entity, while clip data is shared. |

## Limits and open decisions

Proposed tolerances for loops are 0.5° of rotation and 1 mm of
translation. The clip length limit is 10 s.

- C012 applies a strike within its combat tick, so the attack clip is
  feedback after the fact. Its anticipation should stay short, proposed at
  0.15 s or less, and the clip should fit the 1 s default cooldown.
- C013 retires a defeated creature before the next projection, and C012
  leaves public combat feedback to a later wire decision. How the client
  learns of hits and deaths, and how long it keeps a presentation-only
  body for `Death`, belong to P10 and P11.
- Animation events, root motion, additive layers and blend trees are
  outside v1.
- Whether LOD files can share one copy of the clips is an AF08 decision.

## Compatibility

Clip names and state keys are stable for a family version. Adding a clip
is a minor family change. Removing or renaming one needs a new version.
The registry lists the states an asset actually has.

## Errors

`animations.clips`, `animations.channel`, `animations.interpolation`,
`animations.duration` and `animations.loop` reject the build. In the
client, a registry state whose clip is missing from the file is logged and
left out of the animation graph.

## Acceptance and required tests

Implemented: exact clip set, joint-only targets, sampler type, duration and
loop continuity on the rig probe, with a rejection test for a renamed clip
and for a clip that animates `root`. The Asset Lab reports the states it
bound and the one it is playing. Planned for AF05: foot contact, sliding,
tail follow-through and transition checks on the raptor.

## Implementation paths

[`validators/glb.py`](../../../tools/assets/validators/glb.py),
[`generators/probes.py`](../../../tools/assets/generators/probes.py) and the
client binding in
[`assets/instance.rs`](../../../crates/tbg-world-client/src/assets/instance.rs).
The pilot family clips live in
[`generators/theropod/animation.py`](../../../tools/assets/generators/theropod/animation.py).

## Evidence and limitations

[AF02](../evidence/AF02-FACTORY.md) and
[AF01 and AF09](../evidence/AF01-AF09-CLIENT.md) evidence. The forest
pilot adds a 2.4 s Idle, a 1.0 s in-place Walk with a 1.4 m/s authored
ground speed and a 0.8 s one-shot Attack. The library is checked for the
pilot rest pose. Run, Hit, Death and compatibility with the other presets
remain open.
[Prototype report](../../phases/RAPTOR-PROTOTYPE-01-REPORT.md)
