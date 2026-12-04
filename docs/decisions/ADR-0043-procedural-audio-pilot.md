# ADR-0043: Procedural audio production pilot

- Status: Implemented at BIO00–BIO06 pilot scope. Owner listening review
  and runtime replacement remain pending.
- Date: 2026-12-04

## Decision

Use CPU-only mathematical synthesis for new audio candidates. Retire
external recording acquisition and neural audio generation from the active
factory. Use seed-addressed output with explicit provenance. Keep a
read-only copy of the current game's manifest and audio for A/B listening.

Adopt this decision for production tooling described in
[ADR-0033](ADR-0033-audio-factory-and-presentation-cues.md). Its cue queue,
role-based mixer, spatial listener and schema remain the runtime path.
The game continues to use its shipped baseline until approved replacement
assets are ready. Preserve existing dialogue delivery during the pilot.

## Consequences

The factory can audition equivalent sounds with different synthesis
mechanisms without introducing game runtime DSP or a new network message.
Each candidate gets technical measurements, then a human decides whether
its voice, material or behavior is appropriate. The pilot is the gate
for wholesale replacement of the catalogue.

[Architecture](../audio/ARCHITECTURE.md) ·
[Phase acceptance and rollback](../audio/ROADMAP.md) ·
[Evidence](../audio/evidence/BIO00-BIO06.md)
