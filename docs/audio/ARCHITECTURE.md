# Procedural Audio Factory 3.0

The owner authorized a staged replacement of recorded and neural audio
production. BIO00–BIO06 establish the pilot and the listening workflow.
[ADR-0043](../decisions/ADR-0043-procedural-audio-pilot.md)

## Production and gameplay boundary

The offline CLI resolves the selected species, behavior or effect, then
passes a declared seed and method to a NumPy/SciPy generator. Every raw
waveform is mastered at 48 kHz. Positional effects use mono. The rain and
wind fields use independent stereo detail. PCM24 WAV is the master format
and bit-exact Vorbis mode writes the audition candidate. The factory checks
both the master and the decoded result before it publishes their receipt.

Each render goes into a temporary directory in the output workspace.
After encoding and verification an atomic rename publishes the WAV, Ogg
and receipt together. The identity is derived from the selected inputs,
mastering chain, versions and code hashes. A changed profile produces a new
identity for its candidates. Reusing a complete record checks the files
against their hashes.

The current Rust mixer, lazy decode, cue synchronization, gain, priority,
variation, distance filtering and spatial pan stay on their existing path.
The pilot shares its Ogg format with the existing client decoder. Integration
of approved replacements requires the existing cue metadata and clip roles.
No signal is generated or transferred by the game server during play.
The synchronization and spatial rules remain in [ADR-0033](../decisions/ADR-0033-audio-factory-and-presentation-cues.md).

## Acoustic models

The [species profile](../../tools/audio/procedural/profiles/pilot_species.json)
separates respiratory pressure, roughness, breathiness, pitch contours,
coupled structures and time-varying vocal-tract formants. The behavior
changes pulse count, duration, pitch, and pressure. The native candidates
use source–filter synthesis, nonlinear modulation, a physically inspired
excitation, or a hybrid of these. The optional Soundgen bridge adds an
independent source–filter implementation for the vocal species.

- Austroraptor uses short, breath-led pulses and irregular closures.
- Carnotaurus and Aucasaurus share a heavy theropod family with different
  contour, phrase duration, formants, and body modes.
- Gasparinisaura uses lighter, higher and shorter social and alert calls.
- Confuciusornis uses a paired source inspired by a bird syrinx. Its calls
  leave room between glissandos and flock phrases.
- The frog uses pulsed cavity resonance. The dragonfly uses modulated
  wingbeat and airflow.

The extinct-animal parameters describe artistic hypotheses for a fictional
game. The profile distinguishes modern analogues, anatomical hypotheses and
art direction.

The [effect bank](../../tools/audio/procedural/effects.py) contrasts pad
pressure and grit on soil with heel and toe impacts on resonant wood.
The crossbow layers a damped string, the latch and a short bolt transient.
The interface confirmation combines a wooden strike with brass modes.
The [environment module](../../tools/audio/procedural/effect_environment.py)
uses circular particle tracks, periodic filtered noise and slowly varying
density and pressure for rain, gusting wind, campfire crackle and flowing
water. Loop measurements include the decoded Ogg seam.

## Review and rollback

The [Origins Audio Lab](../../tools/audio/README.md#run-the-pilot) binds
locally and reads the pilot workspace. It retains human review decisions
and notes, attaches them to verified artifact hashes, and exports only
approved receipts and their matching audio.

The migration baseline is GitHub `main` at
`0e9c667d924e6bcfb65e95bccded6e20f6707c8f`. That revision contains the previous
production tooling, recipes and shipped provenance for `origins-v0.8.3`.
The factory stages candidates outside the game. The creature bank promotion
keeps the existing cue IDs, paths and durations, and checks the remaining
assets before installing. The tagged bank can still be checked and auditioned
without accessing the old recording providers. A creature bank rollback
restores its assets, manifest and provenance together from the tagged revision.
[Creature rollout evidence](evidence/BIO07-CREATURE-ROLLOUT.md)

## NPC spoken dialogue

[ADR-0074](../decisions/ADR-0074-npc-spoken-dialogue.md) introduces a separate
local ZONOS ingestion path. It reads the text selected by Chronicles and the
profile of the speaking NPC. Review receipts live outside the asset tree.
The client mixes at most one positioned line on its native dialogue bus
and retains captions as the presentation fallback. Distribution validates
both the authorized hashes and the current text.
