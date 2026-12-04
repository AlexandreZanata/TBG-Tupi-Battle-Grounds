# ADR-0033: Audio Factory and presentation-synchronized sound

- Status: Proposed. Listening sign-off, a Windows build and a browser run are pending.
- Date: 2026-12-02
- Owner request: replace prototype-grade sounds with natural, recognizable,
  precisely synchronized audio, and make their production reproducible.

The production tooling in decisions 5 and 6 is historical after the
[procedural pilot decision](ADR-0043-procedural-audio-pilot.md).

## Context

The audio engine of [ADR-0030](ADR-0030-mounted-physics-hud-arsenal.md)
works on Linux, Windows and desktop web. Its content did not: most effects
were slices of generated music or sine-and-noise envelopes, and two of the
three character voices were pitch-shifted copies of the first.

The triggers had three faults.

- A shot sounded on the replicated action edge. The muzzle flash and the
  projectile appear up to 0.48 s later, once the interpolated pose is ready.
- Hit points and life come from the newest snapshot, so a death could be
  heard before its projectile landed.
- The browser backend discarded the stereo position of every effect.

## Decision

1. **One presentation-cue queue.** Effects, locomotion and the avatar
   presenter push a cue on the frame a moment becomes visible: muzzle
   release, projectile contact, reload latch, strike pose, footfall, damage
   reaction, defeat and body fall. Audio drains the queue after `PostUpdate`.
   A cue older than 0.4 s is dropped unheard. No protocol field was added and
   the server is unchanged.
2. **Roles, not a single range.** Each manifest entry resolves to a role with
   its own reach, priority and variation. Shots and mini-boss calls carry to
   the 48 m interest radius; a human footstep carries 8 m. The same rule code
   computes gain, pan, pitch and a distance low-pass for the native mixer and
   for Web Audio (`StereoPannerNode`, `playbackRate`, `BiquadFilterNode`).
   When all 24 voices are busy the least important effect yields.
3. **The listener stands on the local actor and hears along the camera.**
   The old rule panned by character facing and mirrored the screen in third
   person.
4. **Manifest schema 2.** Entries sharing emitter, event and surface are
   variants; the client avoids immediate repeats. Optional fields `class`,
   `gain`, `max_distance_m`, `priority` and `surface` override role defaults.
   Schema 1 entries keep working.
5. **The [Audio Factory](../../tools/audio/README.md) produces the content.**
   Recipes layer pinned CC0 recordings with synthesis support, master each
   cue to a contextual loudness and record provenance per file.
6. **One anchored voice per character.** VoiceDesign renders a reference from
   a text description and the Base model speaks every line from it. Takes are
   kept when speech recognition hears the line and chosen by pitch distance
   to the reference. Describing the voice again for every line was rejected:
   the Portuguese explorer drifted between 109 and 279 Hz.
7. **Twelve voice groups.** Dismount, low health, a near mini-boss, loot, a
   new region and defeat join the six existing groups, each from a state the
   client already observes.
8. **Extinct animals are reconstructions.** Their voices are designed from
   living relatives and analogues and are labelled as fiction.

## Consequences

- A new compatible weapon or species needs a recipe and files. The engine
  resolves them by key, with family fallback.
- Passive animals lose attack cues they never perform.
- The twin pistol plays one report per barrel, 48 ms apart, matching its two
  muzzle flashes.
- Creature alert, aggro and flee states are not replicated. Cues for them may
  be authored but stay silent until an observable exists.
- Stone and wood footsteps wait for ground data the client does not have.
- Stable Audio 3 Small SFX is gated and was not used. A provider for it can
  join the factory once the owner accepts its terms.
- The clone pass takes no acting instruction. Delivery follows the reference
  style and the punctuation of each line.
- The audio package grows from 2.8 MB to 6.66 MB in 530 files. Proposed
  budget: 8 MB, replacing the 5.0 MB noted in ADR-0030.

## Reopen when

- The owner rejects the reference set after listening.
- Measured onset differs from the visible release by more than one frame.
- The audio package exceeds its size budget.
