# Starter mount voices: Parasaurolophus and Triceratops

The creature bank now has two voice families with their own cavity models.
They add 56 cues: 28 for `parasaurolophus` and 28 for `triceratops`.
Each set covers `idle` (rest), `breath`, `call`, `alert`, `attack`, `windup`,
`hit`, `death`, `step`, `run_step`, `bodyfall` and `graze`. Everything is CPU
synthesis in `tools/audio/game_bank`. No recordings, generative models or
external APIs are used. Seeds are `sha256("origins-audio-v3:" + cue_id)`, and
mastering is the bank's own: each row has a loudness target (max momentary
LUFS) and the true peak is limited to −2 dBTP. Routing and levels copy the
existing rows: attack priority 75, death and windup 70, bodyfall 60, breath 25
at 12 m, idle 20 at 10 m, and footstep gains of 0.42 (walk) and 0.5 (run).

## Models

- **`crested_hadrosaur`** (`crest_voice.py`). A larynx with breathy onsets
  drives a crest tube that is closed at the larynx and open at the nostril.
  The tube is a feedback comb with a lossy loop (`crest_tube`). It resonates
  at odd multiples of `tube_hz` = 71 Hz and has antiresonances at the even
  multiples. Wall loss and nostril radiation shape the output. Each
  individual tunes its larynx to its own crest. Hoots glide into the lowest
  mode, hold it and fall away. Alerts use the third-harmonic mode. Attack
  grunts mostly bypass the crest through the mouth. Hits are strained honks,
  and death is a falling moan.
- **`ceratopsian`** (`horned_voice.py`). Snorts are noise bursts with
  nostril flutter at about 31 Hz. Rumbles have period doubling and an 11 Hz
  tremor. Bellows go through fixed nasal and beak resonances with a chest
  mode. The attack is a forceful nasal exhale followed by a hard grunt. Death
  is a collapsing groan with a rattling exhale.
- Footfalls and bodyfalls use the existing foley code with `contact: heavy`
  and weights of 0.95 (Parasaurolophus) and 1.30 (Triceratops).

## Comparison with the raptor set (installed Ogg files)

| Measure | raptor | parasaurolophus | triceratops |
| --- | --- | --- | --- |
| Vocal F0 range, YIN p5–p95 | not tracked (periodic in 1% of frames) | 52–205 Hz, median 70 | 41–93 Hz, median 61 |
| Periodic frames (YIN < 0.35) | 1% | 57% | 59% |
| Call resonance peaks (LTAS) | 234, 445, 984, 1506, 1945 Hz | 70, 211, 352, 486, 908 Hz (odd tube modes) | 82, 240, 393, 932, 1875 Hz |
| Call odd/even partials (H3+5+7 vs H2+4+6) | n/a | 7.7–8.5 | 0.7–1.5 |
| Spectral centroid: calls / vocal median | 2392–2557 / 2677 Hz | 461–466 / 736 Hz | 240–270 / 404 Hz |
| Spectral flatness, vocal median | 0.645 | 0.185 | 0.059 |
| Call duration (mean) | 0.75 s | 2.27 s | 1.55 s |
| Death duration (mean) | 1.18 s | 2.27 s | 2.23 s |
| Step / run / bodyfall centroid | 1707 / 2662 / 780 Hz | 374 / 787 / 427 Hz | 237 / 535 / 341 Hz |

These sets are not pitch-shifted raptor cues. A pitch shift would move the
resonances with F0 and keep the raptor's noisy spectrum (flatness 0.645). In
the two Parasaurolophus death moans, F0 falls by about 30% (from 70 to 49 Hz
and from 71 to 52 Hz). The spectral envelope peaks stay at the crest modes:
211, 357, 504, 639 and 779 Hz, close to 3, 5, 7, 9 and 11 × 71 Hz. In
Triceratops cues, the rumbles (F0 below 55 Hz) and the bellows (above 72 Hz)
share envelope peaks at 967 and 1922 Hz. These are the fixed beak
resonances. The bellows add the 369 Hz first formant.

## Commands

- `PYTHONPATH=tools/audio python -m unittest discover -s tools/audio/tests`:
  13 tests passed, including the three in `test_mount_voices.py`. They check
  that the tube resonates at odd multiples only, that hoots keep odd
  partials at least 3× stronger than even ones (6.6–12.6× over 12 seeds),
  and that every event is reproducible and depends on its seed.
- `python tools/audio/cli.py creature-bank build --out $OUT --jobs 4`:
  562 cues were rendered in 59 s. Before installation, this build left
  0 of the 506 existing creature files changed. A rerun after installation
  found all 562 cached. The 56 new cues reached their targets within
  0.05 LU. They use Vorbis quality 8, have a minimum codec SNR of 19.09 dB,
  peak at −2.26 dBTP at most and total 911,698 bytes.
- `creature-bank verify` and `creature-bank install` with the same `--out`
  each reported "562 procedural creature cues, 456 other cues verified
  unchanged". `python tools/audio/cli.py registry` reported 1018 cues and a
  consistent registry.

## Limitations

- No one has listened to these cues yet. All results come from
  measurements and spectrograms. They have not been played in the game on
  native Linux or Windows.
- The 506 existing provenance records now have new `source_hashes` and
  `recipe_sha256` values, because the fingerprinted bank code changed. Their
  audio bytes are unchanged.
- The `-adult` and `-alpha` keys need a client prefix fallback to reach
  these sets (`crates/tbg-world-client/src/game/audio/decode.rs`).
