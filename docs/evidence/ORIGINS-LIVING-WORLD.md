# Living World in the Outpost

[Watch a standing rider and raptor before and after](media/living-world/stable-idle.mp4) · [How the layer and its profiles work](../motion/LIVING-WORLD.md)

A body left alone now keeps breathing, shifts its weight, looks around and sometimes does something small. On main the same bodies replay one authored idle loop. The change is presentation only: no position, combat or wire data is touched, and it costs no measurable frame time.

## What was observed in the game

Source `4fb660b1` is the base. Both builds ran a local authority with a disposable PostgreSQL, at 1920 × 1080 with Vulkan on an NVIDIA GeForce RTX 4060 Laptop GPU, on a private display.

| Body | Observed | Capture |
|---|---|---|
| Rider on foot | Chest and shoulders rise with each breath. The torso leans to one side and stays there until the next shift, and the head turns to look. Feet stay planted. | The linked video, 0 to 31 s, and a 40 s view from behind |
| Parked raptor | The head lowers to sniff from 12 to 15 s while the tail lifts. The head tilts at 22 s and looks aside at 24 s. The flank widens with breath. | The linked video |
| Interruption | A walk order at 31 s takes the rider out of the idle pose with no visible pop. | The linked video |
| Ridden raptor and its rider | The mount looks aside and lowers its head with the rider on its back. The rider leans, turns the head and keeps both feet in the stirrups and both hands on the crossbow. A walk order at 26 s moves them off cleanly. | Close profile, 36 s, temporary camera |
| Capybaras and farm workers | Moving regions over each capybara and worker in a 40 s motion map of the Hunting Farm. They were not inspected one by one. | Hunting Farm, 40 s |

The same raptor sniffed at the same second in two separate sessions, which is the seeded schedule at work.

The carnotaurus, ankylosaurus, irritator, toxodon, megatherium and terror bird have profiles built from the same gestures and pass the same tests, but they live in other regions and were not watched in the game.

## Cost

Three passes of each build were interleaved on the Mount Stable route without a recorder, on a host with about 3.5 of 16 cores busy.

| Build | Mean FPS | Frame p50 | Frame p95 | Main-world update p50 |
|---|---:|---:|---:|---:|
| Base | 148.50, 141.28, 133.73 | 6.23, 6.88, 7.42 ms | 9.40, 9.60, 10.03 ms | 3.19, 3.64, 4.02 ms |
| Living World | 150.37, 139.45, 142.38 | 6.03, 6.87, 6.63 ms | 9.55, 9.90, 9.95 ms | 2.99, 3.71, 3.44 ms |

The difference is inside the spread between passes. The route carries one rider, one mount and the creatures in view, so a crowd of living bodies is not measured here.

## Checks

`cargo test --release --locked -p tbg-world-client --lib -- game::living` runs 17 tests: breathing stays continuous and inside its range, effort deepens it and recovery is gradual, an action never repeats back to back and is interrupted within 0.2 s, a ridden mount only starts allowed actions, the same lifetime draws the same sequence, offsets do not accumulate over 100,000 frames, every gesture starts and ends at rest inside joint limits, and every rigged registry asset resolves to a profile.

## Limits

Nothing blinks and no eye moves, because no model has eyelids or eye bones. Hands do not scratch or adjust equipment. Sniffing lowers the head about half way to the ground. The only authored idle state wired in is the capybara and toxodon graze clip, which now plays as an occasional action where it used to start after every rest. No breathing or sniffing sounds exist, so the only sound link is the jaw opening with the existing wildlife call. No model was resculpted in this change. The close views used to check directions came from a temporary camera that is not part of the build. Windows and browser were not run.
