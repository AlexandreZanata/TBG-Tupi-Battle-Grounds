# Bone frames and parallel rider IK on the pose solver (2026-12-05)

This change cuts the client's CPU per character in a crowd, with no change to any
pose, pixel or rule. It ports the crowd-CPU bone frames onto the weapon contact
solver of this pose stack (ART-015 V2, rest carry, arm clearance). The rest of
that work (registry index, nameplates, effects and gear) is in the
`perf/origins-crowd-items` evidence, `CROWD-CPU-2026-12-05.md`.

## Why

Each remote player adds a rider and a mount skeleton to the client, and
every pose solver works on them each frame:
- rider IK with stance, weapon placement, rest carry, arm clearance and both
  hands;
- the living layer;
- upper-body aim;
- mount follow-through and foot planting.

All of them read world transforms with `compose_to_world`. It walked from the
bone to the scene root, about 25 levels for a rider's hand (hand, arm, spine,
seat, then the mount's skeleton), with two queries and an affine multiply per
level. The weapon contact solver of this stack calls that walk from about 50
places (`arm`, `weapon_pose`, `hand_ik`, `rest_carry`, `stance`,
`arm_clearance`), several of them inside its settle and arm-choice loops, and
its body volumes recomposed up to 16 proxy bones for every capsule placed.

With 25 players around the camera, this stack's rider IK took 29 % of the
frame's wall time (below). Before the stack it took about 5 % (6ac81a07,
same scene and crowd), so merging the pose stack without this change would
make crowds markedly heavier on the CPU.

## Change

- **Bone frames per solve** (`game/ik/bone_frames.rs`). A solve composes a
  bone's world transform once, from its parent's cached frame. Writing a
  bone's local transform through `BoneFrames` forgets that bone and every
  frame composed after it. A bone always comes after its ancestors in
  composition order, so this covers all its descendants.
  - Frames are multiplied root-down, like a full walk, so reuse changes no
    bits. The unit test asserts a difference of exactly 0.0 against a full
    walk, before and after writes, on a 30-level chain with side branches and
    non-uniform scale.
  - Versus the former walk up from the bone, the order of the products
    changed once: a one-time rounding shift of about 1e-7 m, far below a
    pixel.
- **Writes stay in the solve.** `BoneFrames` keeps the written local
  transforms and the system applies them after the solve. Every read in the
  solve goes through it, so the solve sees its own writes as before.
- **Riders in parallel.** `solve_rider_ik` runs one rider per task
  (`par_iter_mut`), each with its own `BoneFrames` and tallies.
  - Every write of the solver was audited:
    - the rider's own arm, clavicle, leg, spine, neck and head bones;
    - the rider's own weapon (`ik.weapon_entity`).
  - Reads outside the rider are its mount's saddle, horn and torso, which no
    rider IK writes. So every rider gets the pose the serial loop gave it.
- **Proxy bones** (`volumes::ProxyFrames`). The arm guard, the trunk and head
  volumes and the weapon clearance read the 16 proxy bones through a copyable
  lookup composed from the same frames, instead of recomposing them for
  every capsule.
- **Unchanged by design:**
  - `compose_to_world_ref` stays for the camera's single read of the head
    per frame.
  - The living layer, aim and follow-through stay serial (their order
    matters and their cost is small with frames).

## Results

Method: NVIDIA RTX 4060, High preset, Explorer City, 25 loadtest bots around
the camera, 50 s runs. The runs were interleaved ABBA, 4 per build, on a
shared host (load 7–14). Each run was also stack-sampled with `eu-stack` at
20 Hz for 30 s.
- *Wall share* is the share of samples in which any thread was inside the
  system: the time it holds the frame.
- *CPU share* is the share of thread-samples.
- Sampling pauses the process briefly, equally for every build.
- B3 is #154's head and B4 is this commit; both use #154's server, content
  and a loadtest built from it.

| Build | FPS | Frame p50 ms | Main-world update p50 ms | Update p95 ms | Rider IK wall share | Rider IK CPU share | Entities |
|---|---|---|---|---|---|---|---|
| B3 (#154) | 71.9 | 13.19 | 10.61 | 18.11 | 29.1 % | 29.1 % | 11,905 |
| B4 (this) | 72.5 | 13.15 | 8.46 | 15.71 | 7.4 % | 15.2 % | 11,905 |

Values are medians of 4 runs (the shares are means).
- **Main-world update:** B4 was faster in every adjacent pair. The B3 runs
  were 12.45, 10.75, 10.48 and 9.79 ms; the B4 runs 10.70, 8.53, 8.40 and
  7.84 ms.
- **Rider IK:** frames halve its CPU, and the parallel solve takes most of
  what remains off the frame's critical path. It goes from about 3.8 to
  about 1.0 ms per frame, about 115 µs less per remote rider.
- **FPS** barely moves, because this rig is bound by the GPU at High (25.6 %
  of the samples wait on the swapchain). The time saved is main-thread time,
  which a CPU-bound machine or a larger crowd turns into frames.
- **Living layer:** 3.1 → 2.7 % wall share.
- **Propagation:** 4.2 → 7.7 % wall share. It is unchanged code, which now
  runs while the riders' threads are idle and so shows up more in the
  samples.

The same change on the older solver (6ac81a07, measured in the crowd-CPU
evidence) took rider IK from 5.9 to 3.6 % wall share and the main-world
update p50 from 7.9 to 7.3 ms.

## Where the rider IK time goes now

Stack samples inside `solve_rider` on this commit (352 thread-samples, the
4 runs above), inclusive:

| Function | Share |
|---|---|
| `arm::reach_palm` | 68.5 % |
| `rest_carry::solve_plan` (the rest carry's arm solve) | 55.7 % |
| `arm::chain`, the grid of roll and elbow-swivel candidates | 30.7 % |
| `ArmGuard::contact`, the guard's capsule tests | 16.5 % |
| Wrist reads | 13.1 % |
| `BoneFrames::world` | 13.6 % |

The anatomical arm search is now the main cost, mostly in the rest carry
that every armed rider runs. It already prunes its grid, and the LOD
already sets its cadence: near riders solve every frame, mid riders every
second frame (cached deltas in between), far riders never.

The next cut would be a sparser cadence for remote near and mid riders, or
reusing their last arm choice between full searches. Either changes what
those riders show between solves, so it is a proposal for the owner, not
part of this change.

## Checks

- Focused release tests, on this commit, 60 passed and 0 failed:
  `cargo test --release -p tbg-world-client --lib -- ik:: bone_frames living:: locomotion:: riders::`.
  They include:
  - `bone_frames` (exact equality with a full walk);
  - the arm solver's reach, wrist, guard and grid-search tests;
  - the support-hand handover and rest-elbow tests;
  - rest carry;
  - the leg and stance tests;
  - `leaving_the_weapon_pose_discards_the_right_arm_cache_on_a_skipped_lod_frame`;
  - `every_right_handed_weapons_rest_carries_are_held_with_the_arm_out_of_the_trunk`.
- Crowd runs: no panic, same entity counts and riders solved.

## Not verified

- Windows and desktop web (web phase deferred): pending in the contract.
- Pose Lab stills: the lab runs on real time, so two runs of the same build
  differ by more than the 1e-7 m rounding shift. Identity rests on the unit
  test and the write audit above.
