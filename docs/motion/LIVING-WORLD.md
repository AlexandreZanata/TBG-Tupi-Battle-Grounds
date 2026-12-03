# Living World animation

Bodies keep breathing, shift their posture and now and then do something small while nobody gives them an order. The layer is presentation only. It runs in the client after the animation graph and before aim and IK, never moves an entity, and sends nothing over the wire. The server does no pose work.

```text
Base locomotion            locomotion::drive (idle, walk, run, strikes, death)
Authored idle state        living schedule -> gait.rs, e.g. the capybara's graze clip
Breathing                  living::apply: chest, belly, spine lift, shoulders
Posture and attention      living::apply: lasting weight shift, slow drift of the head
Contextual idle action     living::apply: one procedural gesture at a time
Mount follow-through       locomotion::mount_follow_through
Secondary motion, aim, IK  unchanged, and always last
```

## Profiles

[`assets/presentation/living.json`](../../assets/presentation/living.json) is the whole configuration. `rigs` maps a registry rig to a profile, `assets` overrides it for one asset (the farm workers, the soldier and the scout), and `rider` names the profile a seated human uses.

```json
"raptor": {
  "breathing": { "cycle_seconds": [2.8, 4.2], "rest": 0.6, "walk": 0.75, "run": 1.1,
                 "combat": 1.0, "recovery_seconds": 7.0, "chest": 0.05, "lift": 0.016 },
  "idle": {
    "interval_seconds": [6.0, 16.0],
    "actions": [
      { "gesture": "sniff_ground", "weight": 22, "seconds": [3.6, 5.4], "mounted": true, "amount": 0.7 },
      { "gesture": "stretch", "weight": 4, "seconds": [3.0, 4.0] }
    ]
  }
}
```

- `cycle_seconds` is the range of resting breath lengths. Each body keeps one length and its own phase, so a herd never breathes in step. `rest`, `walk`, `run` and `combat` are depths. `chest` is the widening of the ribcage at depth 1 and `lift` the spine extension and shoulder rise in radians. Effort raises the rate and depth within about two seconds and `recovery_seconds` brings them back.
- An action starts only after a rest of `interval_seconds`, never twice in a row, and never while the body travels, acts, was just hit or is defeated. `weight` is its share of the draw, `seconds` its length, `amount` scales its reach.
- `mounted: true` lets a ridden mount, or a seated rider, start the action. Every rider action must set it.
- `clip` names a registry animation state. If the model has it, that clip plays over idle for the action's length and the procedural gesture stays out. If it does not, the gesture plays. A new authored clip therefore needs its state in the registry and one line here.

The loader rejects unknown gestures, profiles and out-of-range values at startup, and a test checks that every rigged creature and character in the registry resolves to a profile.

## Gestures

`look_left`, `look_right`, `look_around`, `head_tilt`, `alert`, `sniff_ground`, `graze`, `peck`, `head_shake`, `tail_adjust`, `jaw_flex`, `groom`, `stretch`, `snort`, `ear_flick`, `weight_shift`, `shoulder_adjust`, `deep_breath`, `settle`.

Each is a short eased curve on a few channels: chest, neck, head, tail, jaw, shoulders, ears and extra breath. Angles are given in the actor's own frame (turn, nod, roll), so one definition serves every rig family. A rig that lacks a bone simply skips that channel. Behaviours of extinct animals are plausible reconstructions for presentation.

## Rules the layer keeps

- **No accumulation.** Each bone remembers what the layer wrote. At the start of the pose chain the layer takes that back unless the clip has already replaced it, then applies the new offset. A test runs 100,000 frames on a bone the clip never writes.
- **Interruptible.** Travel, a strike, a shot, mounting, work or a hit fades the action out in 0.2 s. Breathing continues and deepens.
- **Same on every client.** The schedule is seeded from the authoritative entity lifetime and advanced by rest time. A snapshot or re-entering the area of interest does not restart it.
- **Budget.** The local body and bodies within 18 m get everything. From 18 to 36 m the jaw, ears and tail are dropped. Beyond 36 m the layer does nothing. The first-person body only breathes.
- **Sound.** When the existing wildlife call picks a resting creature, that creature opens its jaw for the call.

## Not built yet

Eyelids and eyes: no rig has eyelid bones or shape keys, so nothing blinks. Hands do not scratch, adjust a belt or check a weapon, because arm gestures need authored clips to avoid fighting aim and IK. Sniffing lowers the head but does not bend the legs to reach the ground. Drinking, lying down and rubbing on objects need authoritative navigation. No breathing or sniffing sound assets exist. No model was resculpted.
