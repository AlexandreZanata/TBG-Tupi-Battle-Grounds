# ADR-0058: Local prediction on the authority's tick timeline

- **Status:** Proposed with the Ultra multiplayer fluidity work (owner brief of 2026-12-06,
  "Maximum Performance & Multiplayer Fluidity"). Nothing is deployed.
- **Date:** 2026-12-06
- **Extends:** C009 (client synchronization) invariants I04 and I05. Client only: no wire,
  server, catalog or rule change. C011-I02 is unchanged and is the rule this follows.
- **Evidence:** [Ultra multiplayer fluidity](../perf/evidence/ULTRA-MULTIPLAYER-FLUIDITY-2026-12-06.md).

## Context

The authority keeps the last accepted steering direction of a character and integrates it once
per 50 ms tick, however many intents arrive in that tick (C011-I02). The client predicted
something else: one step per intent it had sent, replayed over the intents a snapshot had not
yet covered. The two agree only while exactly one intent is applied on every tick.

Any jitter breaks that. When two intents land in one tick the authority walks one step and
acknowledges two, so the client loses a step; on the tick that then receives none the authority
still walks and the client gains it back. Each event is a pair of one-step corrections (11 to
15 cm, about 15 pixels in third person) that the old presentation absorbed inside one tick, a
visible lurch of the whole view because the third-person camera is rigid to the character.

Measured in Explorer City on a local server with the old client, two runs each (evidence,
finding 2). Speed variation is the frame-to-frame coefficient of variation of the drawn speed
while walking:

| Link | Corrections per second | Presented speed variation |
| --- | --- | --- |
| Loopback, alone | 0.00, 0.17 | 16.5 %, 15.6 % |
| 25 ms delay, 0 to 30 ms jitter | 0.67, 5.00 | 19.9 %, 40.5 % |
| Loopback, 25 players in view | 2.47, 2.43 | 31.2 %, 35.0 % |

Two further effects were independent of the network. The client gated samples by 50 ms
wall-clock buckets while the engine ran its fixed updates on accumulated frame time, so a
fixed update could fall in an already used bucket and lose its step: 0.77 per second at
46 FPS and 2.03 per second in one 25-player run. And the drawn position eased toward the
prediction over 50 ms of wall clock from the instant the fixed update happened to run, so every
step started late by a different part of a frame and the picture alternately held and hurried:
2 to 7 % of frames drew less than half the median speed even with no correction.

## Decision

1. **Predict the held direction per tick.** The client counts its fixed prediction steps and
   records the step of each steering sample. A sample taken at step `s` is expected to apply at
   server tick `s + offset`. Prediction runs the baseline forward one step per tick up to the
   tick the newest step reaches, changing direction where each unconfirmed sample is expected to
   apply. A sample the baseline does not cover applies no earlier than the next tick.
2. **Measure the offset from snapshots.** A snapshot that retires an applied sample gives
   `offset = server tick - step of that sample`. The estimate moves only when twelve consecutive
   measurements (1.2 s) lie on one side of it, and then by the least amount: a step that
   fires on a tick boundary measures both neighbours about equally, and four in a row moved
   the estimate, and the picture by one stride, every few seconds. The newest retired sample
   is the direction the authority holds at the baseline.
3. **One fixed update is one prediction step.** The step counter replaces the wall-clock
   bucket. A step that cannot send (budget, in-flight limit) still advances the prediction,
   because the authority keeps walking the held direction too.
4. **Present on the engine's frame clock.** The picture is the blend of the last two step
   predictions by the fixed step's elapsed fraction. Views are stamped, steps taken and frames
   presented at the one instant the engine assigned to the frame.
5. **A reconciliation never moves the picture at once.** The prediction takes the reconciled
   pose; the difference becomes an offset that fades out over 250 ms with an ease that starts
   and ends at rest. Beyond 300 cm it cuts, as before.
6. **Do not predict a body the authority keeps in place.** A climbing or defeated character is
   drawn at its baseline.

## Consequences

- Bunched or late intents no longer move the prediction while the direction is held. What is
  left is inherent to a one-tick uncertainty: a turn or a stop that applies one tick off its
  expected tick corrects by one step, once, and fades.
- The same three links after the change: 0.00 to 0.27 corrections per second and 3.0 to 4.4 %
  speed variation, with at most 0.04 % of frames below half the median speed.
- The input-to-picture delay is unchanged: one fixed step of blending, as before.
- The steering intent cadence, the wire and the authority are untouched. Idle clients still
  send one neutral sample per tick; removing those is possible under this model and is left
  for a measured follow-up.
- A long client stall shifts the offset by the ticks the engine dropped; the estimate follows
  after twelve views and the catch-up is a faded correction.

## Rejected

- **Raising the interpolation or smoothing windows.** It hides the lurch behind latency and
  the owner's brief forbids adding perceived delay.
- **Sending fewer steering intents.** It changes server ingress behavior and the load model
  for no gain in presented motion.
- **Server-side changes** (acknowledging per tick, reporting the held direction). Not needed:
  the snapshot already carries the server tick and the applied watermark.
