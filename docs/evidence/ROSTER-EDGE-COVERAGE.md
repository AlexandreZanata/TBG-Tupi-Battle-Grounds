# Rider motion and aiming edge cases

## What was measured

The Linux rider replay saved one pose at each named checkpoint. Its 93 telemetry rows include server tick, root position and facing, aim lifetime, weapon, action, active IK chains and support-palm residual. The corrected 13-frame tail covers the final stop with the rider visible. The earlier creature and human motion reports summarize individual baked frames at 30 Hz. The multiplayer scenarios compare authoritative state at selected ticks. None of these streams contains continuous world-space feet and torso rotations during online play. [Linux pose audit and frames](ROSTER-MOTION-AUDIT.md), [replay driver](../../crates/tbg-world-client/src/game/tour/rider_audit.rs).

## A2. Locomotion

| Case | Evidence | Remaining visual check |
| --- | --- | --- |
| Stop mid-stride and restart | The plant tests settled a swing before idle, resumed at the same contact and passed the short-restart case. In the corrected mounted tail, the root moved from (1021, −952) cm at tick 490 to (1095, −1003) at 500, then stayed there through tick 510. The last image shows the seated rider and both stirrup contacts. | Record the mount's world-space foot through the braking interval to quantify slip and the first new step. |
| Abrupt reversal | The same tail contains the requested reversal and its following stop. The speed-independent plant test covered reversal. The saved root heading was 2.356 rad in all three checkpoints. | The intervening change of direction and final leg sweep need a continuous ground-level view. |
| Wall or another body | Sweep tests passed for closed scenery, a thin obstacle and held input at a wall. | The client has no measured foot trajectory against either the wall or another moving body in these runs. |
| Repeated WASD stop/start | The phase-settling unit test exercised short restarts. Six VPS clients also completed 36 alternating-direction windows in 15.27 s. | The windows record motion and visibility. Repeated key-release plant positions still require a live pose trace. |
| Stable mount swap | Outpost frames 03–06 show the stable UI, Carnotaurus, Ankylosaurus and the Raptor at the farm. Seated and on-foot checkpoints exercised all three families. | Check the last frame of the old mount and the first occupied saddle of the replacement in a moving sequence. |
| Mount or dismount while moving | All nine body/family pairs exercised Carabina swing-out, touchdown, stirrup and swing-over. In each case the first on-foot root matched the recorded touchdown within 0.001 cm. All 36 transition samples had one active hand chain and one leg chain. The matrix starts these poses stationary. A VPS observer captured a dismount at tick 510 and mount at 554. | A moving approach with held input, followed through the full transition on both screens. |
| Teleport or region passage | Four VPS hunters completed both portal directions, eight committed transfers. Frames 13–14 show both region maps and frames 15–19 show occupied forest locations. | The stride immediately before and after teleport, including a discontinuity inside one region. |
| Reconnect and interpolation under jitter | A VPS reader stopped consuming data for 550 ms and six observers agreed on tick 858. A combat session reconnected with its tag, weapon and HP. | Compare per-frame remote root, phase, ankle and torso before, during and after a varying delay. The held-read test records protocol state. |
| Hit while stopping | Both mesh LODs of all three published human bodies held the toes stationary throughout their authored Hit clips. VPS observers also saw HP changes on a moving target. | A mount's Hit interrupt while the locomotion phase is actually settling. |
| Death and respawn | Two opposite players died in the same lethal exchange and both returned protected in the base. Thirteen salvo observations ranged from ticks 1304–1752. The forest expedition also saw newly spawned lifetimes after ten hunts. | Follow the death pose and first respawn stride continuously across the lifetime change. |
| Evolution scale change during animation | The creature reports cover separately baked forms, including Terror Bird Alpha and ancestral toxodon. | No live Evolution scale change was recorded while a stride or seated IK was active. |
| DualAttack while stopping | Charge and dual attack were observed in both ancestral toxodon hunts while the target was moving. | Compare mount root speed, plant phase and rider recoil in the same stopping interval. |
| Local/Near/Mid/Far animation LOD | The tier test passed for the local override and the 18 m / 36 m remote boundaries. The CPU asset measurements below cover both exported mesh LODs. | Follow a moving remote mount across each animation tier while keeping its feet, weapon and saddle in view. |

The two plant tests were `stopped_swing_lands_before_idle_and_resumes_on_that_same_contact` and `reversal_and_short_restarts_finish_without_skipping_a_contact`. The consolidated Linux output is in `/tmp/tbg-abc-union.log`. [Foot-plant logic and tests](../../crates/tbg-world-client/src/game/locomotion/plant.rs), [animation LOD policy and tests](../../crates/tbg-world-client/src/game/secondary_motion.rs).

## A3. Aim, weapon contact and observers

| Case | Evidence | Remaining visual check |
| --- | --- | --- |
| Target behind | The mounted rear-shot scenario received no rear damage. After turning, six observers agreed at tick 1004, with the target's HP falling from 66 to 48. A client test preserved the selected shoulder across the rear seam. | Track the pelvis, three spine joints, shoulders and neck while the target crosses the rear seam. Check stock and barrel clearance there. |
| Target beside the mount | The authoritative arc test accepted lateral and exact-boundary targets. The shoulder test returned to the flank. | Capture left and right at the arc boundary with a visible weapon and support hand. |
| Moving target | The VPS target moved 210 cm while fleeing. At tick 906, six observers recorded the hit. | A moving side target viewed simultaneously from the local and remote cameras. |
| Target changes | Five changes of aim lifetime appeared between the 93 checkpoints, across three distinct targets. Sample gaps at those changes ranged from 16 to 34 ticks. | Measure angular velocity and palm residual between target selections, including two targets on opposite sides. |
| Mount turns while aiming | The authorized shot after the rear turn advanced the attacker's action counter from 3 to 4. The matrix's final three motion checkpoints held a constant recorded heading. | A synchronized mount-heading and per-joint rotation trace during the turn. |
| On foot and mounted, all weapons | The 93-checkpoint matrix recorded 53 weapon changes between adjacent rows. It covered 27 seated and 27 on-foot fits for Besta Tupi, Bacamarte de Sílex and Carabina de Explorador. Median/max support-palm error was 0.203/17.687 mm seated and 0.001/0.162 mm on foot. Tour frames 10–12 show individual weapon discharges. | Sweep the arc for every weapon while tracking both hands and clearance. Matrix action counters stayed zero throughout the pose-fit run. |
| Reload while turning | A second native player saw the Carabina reload at VPS tick 616. The preceding pair captures show the same player's dismount and remount. | A full reload with changing mount heading and the gun transitioning through its reload pose. |
| Smoothed torso as seen remotely | The shooter, remote observer and six-client scenarios establish replicated action, weapon and lifetime. The client applies yaw to pelvis, spine, clavicles, neck and head. | Match both clients' joint angles over time and check that the neck does not carry the turn alone. |

Raw private multiplayer evidence is in `/tmp/tbg-rider-validation/b-vps/{pvp,load,hunt-corrected}/scenarios.json` and `/tmp/tbg-rider-validation/c-vps/pair-motion/pair.json`, with the three same-directory Linux PNGs. The corrected Linux motion checkpoints are in `/tmp/tbg-roster-qa/{final,tail}/rider-matrix.ndjson`. [Client aim weighting and rear-seam test](../../crates/tbg-world-client/src/game/riders/aim.rs), [authoritative arc test function](../../crates/tbg-world-core/src/rider_aim.rs).

## Authored foot contact

The archived `frontier-evidence-098c5961/creature-motion` run evaluated 30 clips across 14 model variants. The numbers are maximum horizontal displacement in millimetres from the first sample of a continuous toe-contact interval, using the larger foot or variant value in each cell. A printed zero is subject to the report's 0.1 mm rounding. [Blender sampler](../../tools/assets/previews/gait_check.py).

| Published creature | Walk | Run | Charge |
| --- | ---: | ---: | ---: |
| Raptor, two variants | 1.0 | 0.0 | — |
| Carnotaurus, three variants | 5.4 | 2.2 | — |
| Ankylosaurus, three variants | 6.7 | 2.9 | — |
| Terror bird and alpha | 0.0 | 0.0 | — |
| Capybara / elder | 7.3 / 2.3 | 6.7 / 13.6 | — |
| Toxodon / ancestral | 10.3 / 5.2 | 2.1 / 9.4 | 3.3 / 4.8 |

The archived `human-motion/foot-contact-final.json` covers the earlier Explorer body. A fresh CPU-only Blender 4.5.17 check evaluated Idle, Hit, Walk and Run in both published LODs for all three final character models, yielding 24 clip/mesh combinations. At 30 Hz and 1.4 m/s, Walk covered 28 frame intervals, with 17 left and 18 right toe-contact samples. At 3.6 m/s, Run covered 18 intervals, with eight left and seven right toe-contact samples. All six files had those counts, and the sampler reported 0.0 mm stance slip on both sides in all four clips. The running Soldier's lowest boot vertex reached 5.9 mm below the reference plane on LOD0 and 5.4 mm below on LOD1 at both clip endpoints. The tested boot vertices span −5.9 to +3.3 mm over all six files. These measurements use a flat floor and prescribed root speed.

Reproduce each final human sample using the repository root, a published character GLB and an output path. Six reports on the Linux reference machine match `/tmp/tbg-roster-qa/*-edge.json`.

```sh
blender --background --factory-startup --offline-mode -noaudio --threads 1 \
  --python tools/assets/previews/gait_check.py -- /tmp/soldier-lod0-gait.json \
  assets/characters/frontier_soldier/lod0.glb Idle:0,Hit:0,Walk:1400,Run:3600
```

An additional CPU comparison sampled every authored integer frame of all 16 clips in each character GLB. For each frame it compared LOD0 and LOD1 world-space transforms of the pelvis, three spine joints, both clavicles, neck, head, both hands, both feet and both toes. Each body contributed 585 clip frames and 8,190 joint-pose pairs, or 24,570 pairs total. Across all three bodies the maximum translation difference was 0.00129 mm and the maximum rotation difference was 0.00016°. Mesh decimation preserves the sampled rider skeleton closely, including Mount, Dismount, RideAim and RideReload. This comparison omits procedural IK, network interpolation and runtime animation-tier switches. The exact scratch sampler and results are `/tmp/tbg-roster-qa/check-edge-bones.py` and `/tmp/tbg-roster-qa/edge-bones.json`.

Windows and desktop WebGL motion, frame matching and temporal continuity remain pending. All framebuffer evidence here came from Linux.
