# Ancestral portal cues (ADR-0061)

ADR-0061 adds 11 new cues to the schema-2 manifest, which grows from 1046 to
1057 rows. All 11 are CPU synthesis in `tools/audio/game_bank`. No recordings,
generative models or external APIs are used. Seeds are
`sha256("origins-audio-v3:" + cue_id)`, as in the other procedural banks.

- `ancestral_portal.py` has four 8 s mono hums and seven mono transit
  one-shots, under `sfx/portal/`, generator mode
  `factory:procedural-v3/ancestral-portal@v1`.
- `loop_synth.py` has the circular primitives. Filters warm up on the loop's
  own tail, reverb is FFT circular convolution, events wrap across the end
  and tones are snapped to whole cycles. Each loop is then rotated to the
  steadiest seam (`seam_rotation_frames` in the receipt). The rotation keeps
  every sample.
- `portal_bank.py` stages, verifies and installs the family.

The cues were first built on the unmerged Living Civilization front together
with seven capital district beds. The beds, their generators and their
routing are not part of this change.

## Routing choices

- Portal rows follow the spot-ambience rows in `sfx/spots/` (work sites,
  ADR-0050). They use `category: sfx`, `class: creature`,
  `entity_key: ancestral-portal`, one `event` per role (`hum_city`,
  `hum_forest`, `hum_basin`, `hum_highlands`, `charge`, `dissolve`, `absorb`,
  `materialize`, `abort`), and `max_distance_m` and `priority` overrides.
  Each hum carries its biome's `region_key`.
- The schema has no loop field. Every looping cue has an id that ends in
  `_loop`. The client retriggers a hum every 7.72 s, before its 8 s clip
  ends (`game/audio/portal.rs`).
- A hum plays through the mixer's `CreatureVocal` role, which varies the
  playback rate of each play by up to 3% either way. The fastest play
  lasts 8 / 1.03 = 7.77 s, so the period is shorter than that. The front
  where the cues were first built used 7.85 s, which could leave a silent
  gap of up to 0.08 s when a play ran more than 1.9% fast. A client test
  ties the period to the role's pitch range.

## Levels

The hums are mastered to −31 LUFS max-momentary (the work-site level). The
one-shots are mastered to −27 to −24 LUFS. Every portal cue has a true-peak
ceiling of −2 dBTP.

## Measurements of the installed Ogg files

The measurements below were taken on the Living Civilization front. The 11
files installed here have the same SHA-256 as the files measured there, and
the byte counts were read again from the installed files.

- Integrated loudness (I) and true peak come from FFmpeg `ebur128`. Cues
  shorter than its 400 ms block report −70, so their I is not meaningful.
- M max is the factory's maximum momentary loudness.
- Bands are the percent of energy below 120 Hz / 120–500 Hz / 0.5–2 kHz /
  above 2 kHz.
- The seam column gives the level difference between the first and last
  20 ms, then the seam sample step, with the 99.9th-percentile step in
  parentheses.

| Cue | s | Type | Ch | I LUFS | TP dBTP | M max | Centroid Hz | Bands % | Seam | Bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| portal_hum_city_loop | 8.0 | loop | 1 | -31.7 | -19.3 | -30.9 | 227 | 50/40/9/0 | 0.04 dB / 0.0015 (0.0049) | 86144 |
| portal_hum_forest_loop | 8.0 | loop | 1 | -33.3 | -21.2 | -31.0 | 164 | 69/26/5/0 | 0.12 dB / 0.0003 (0.0035) | 68231 |
| portal_hum_basin_loop | 8.0 | loop | 1 | -33.6 | -19.7 | -31.0 | 176 | 59/35/6/0 | 0.19 dB / 0.0018 (0.0031) | 51304 |
| portal_hum_highlands_loop | 8.0 | loop | 1 | -31.9 | -20.5 | -31.0 | 262 | 22/74/2/2 | 0.12 dB / 0.0013 (0.0065) | 97377 |
| portal_charge_01 | 0.3 | one-shot | 1 | n/a | -11.7 | -27.1 | 2184 | 0/3/55/42 | - | 8375 |
| portal_dissolve_01 | 1.2 | one-shot | 1 | -26.4 | -14.4 | -24.3 | 4119 | 0/0/14/86 | - | 19708 |
| portal_dissolve_02 | 1.2 | one-shot | 1 | -26.5 | -14.8 | -24.3 | 4250 | 0/0/14/86 | - | 19792 |
| portal_absorb_01 | 0.35 | one-shot | 1 | n/a | -11.1 | -25.9 | 65 | 97/3/0/0 | - | 4843 |
| portal_materialize_01 | 1.3 | one-shot | 1 | -26.6 | -12.3 | -24.2 | 1665 | 0/3/69/27 | - | 21855 |
| portal_materialize_02 | 1.3 | one-shot | 1 | -26.7 | -13.1 | -24.2 | 1536 | 0/3/76/22 | - | 22460 |
| portal_abort_01 | 0.6 | one-shot | 1 | -27.0 | -16.2 | -26.3 | 3748 | 0/0/19/81 | - | 12332 |

The layers keep separate bands:

- The absorb cue has 97% of its energy below 120 Hz.
- The hums have 90–96% below 500 Hz, with centroids of 164–262 Hz.
- Dissolve and abort have 81–86% of their energy above 2 kHz.
- Materialize has its most energy in 0.5–2 kHz, where its 880 Hz or
  659 Hz chime lands. Its glitter fills the band above that.

## Commands (run in this change's worktree)

- `python3 tools/audio/cli.py doctor`: Python 3.12.2, NumPy 2.4.6, SciPy
  1.18.0, FFmpeg 6.1.1.
- `python3 tools/audio/cli.py portal-bank build --out $S --jobs 2`: 11
  staged in 8.1 s wall time. All 11 Ogg SHA-256 values equal those of the
  files built on the Living Civilization front.
- `portal-bank verify` reported "11 portal cues verified, 1046 other cues
  verified unchanged". `portal-bank install` reported 11 installed and 1046
  unchanged.
- `python3 tools/audio/cli.py registry` reported "1057 shipped cues, schema
  2 … Shipped registry is consistent". `git diff` shows only added lines in
  `manifest.json` and `registry.json`.
- `PYTHONPATH=tools/audio OPENBLAS_NUM_THREADS=1 python3 -m unittest discover -s tools/audio/tests`:
  20 tests passed, 7 of them new in `test_portal_bank.py`.

## Limitations

- No one has listened to these cues. All results come from measurements.
  They have not been played in the game on native Linux or Windows.
- One-shot Ogg files decode up to 1024 frames away from the master length.
  This is the factory's codec tolerance. `portal_abort_01` decodes as
  0.62 s. The loops decode with every frame.
- The dissolve cues pass the factory's 16 dB codec SNR floor with only
  0.8 dB to spare. The SNR is 16.8 dB at Vorbis quality 8, because the
  glitter is dense and high.
- Byte identity was shown on one Linux machine: Python 3.12.2, NumPy
  2.4.6, SciPy 1.18.0 and FFmpeg 6.1.1.
- A hum is a retriggered one-shot. Its level is set where the listener
  stands when it starts, so a listener who walks away hears the clip out.
- Successive hum clips overlap for 0.05 s to 0.53 s, and each can play up
  to 3% higher or lower than the one before it. The seam figures in the
  table describe the clip looped on itself, not this overlap. How the
  overlap and the pitch steps sound has not been checked.
- Distances, priorities and levels are proposed values. They have not been
  measured in play.
