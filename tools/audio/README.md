# TBG Audio Factory

Reproducible production of the game's sound effects and character voices.
Declarative recipes turn licensed recordings, synthesis layers and local
voice models into the Ogg Vorbis files and the manifest the client loads.

```text
tools/audio/
├── cli.py            command line
├── factory/          build, manifest and provenance, audition page, spectrograms
├── providers/        Freesound fetcher, pinned library, synthesis layers, model report
├── processing/       DSP (trim, EQ, pitch, compression, limiting, loudness) and encoding
├── sound_design/     recipe renderer (takes, layers, chain, mastering)
├── voice_design/     voice profiles, lines, take generation and scoring
├── recipes/          one JSON recipe per weapon, creature family, foley set and UI set
└── provenance/       sources.json (pinned inputs) and registry.json (per-cue origin)
```

The legacy `render_*.py` scripts and `origins_audio_spec.json` describe cues
that the factory has not replaced yet.

## Setup

Python 3.12 with `numpy`, `scipy`, `soundfile` and `pillow`, plus `ffmpeg`
with `libvorbis` and the `rubberband` filter. Downloads, WAV masters and
model weights live in `TBG_AUDIO_CACHE` (default `~/.cache/tbg-audio-factory`)
and never enter Git.

```bash
python tools/audio/cli.py doctor
```

Voices need a second environment with `qwen-tts` and `faster-whisper`; point
`TBG_TTS_PYTHON` at its interpreter. Both Qwen3-TTS models are Apache-2.0.
Stable Audio 3 Small SFX is gated on Hugging Face: its terms must be accepted
by the account owner before a provider for it can be used here.

## Commands

```bash
python tools/audio/cli.py survey "musket shot"          # search CC0 recordings
python tools/audio/cli.py pin 675617 "flintlock fire"    # pin one with author, licence and hash
python tools/audio/cli.py generate weapon/mosquete-cacador-alfa
python tools/audio/cli.py generate creature/raptor
python tools/audio/cli.py generate voice/explorer_default
python tools/audio/cli.py build --changed                # every recipe whose inputs changed
python tools/audio/cli.py preview creature/raptor        # self-contained audition.html
python tools/audio/cli.py registry                       # consistency and licence summary
```

`generate` and `build` rewrite `assets/audio/manifest.json` and
`provenance/registry.json` and remove the legacy cues a recipe supersedes.

## Recipes

A recipe names an emitter (`entity_key`), a `class` and a list of cues. Each
cue has an `event`, a number of `variants`, layers and a mastering chain.

- A layer reads a pinned recording (`src` with `takes` or `at`, in seconds) or
  a synthesis layer (`synth`). Variant *n* uses take *n*, so variation comes
  from different real performances before any pitch change.
- `speed_st` is tape-speed pitch, the creature-design tool. `vary_st`,
  `vary_db` and `vary_ms` add small seeded differences per variant.
- `target.lufs` is a contextual momentary loudness: a footstep, a call and a
  musket are mastered to different levels on purpose. `gain`,
  `max_distance_m` and `priority` are optional manifest overrides of the
  engine's role defaults.
- `profiles` render the same recipe for a relative of the species with a size
  shift, such as a juvenile. `retire` drops legacy cues that have no
  replacement, such as an attack for a passive animal.

Every seed derives from the recipe id, event and variant. The same recipe,
sources and pipeline version produce the same audio.

## Sources and licences

Only CC0 and CC BY recordings may be pinned, and `pin` refuses anything else.
`sources.json` keeps the page, author, licence and SHA-256 of each input.
Freesound serves a lossy preview of each sound under the sound's own licence;
the factory uses those previews. A CC BY source also needs a line in
`THIRD_PARTY_NOTICES.md`. Do not pin Sonniss or other libraries that forbid
redistribution, and do not use material extracted from commercial games.

Extinct animals are sound design from living relatives and analogues. The
`direction` field of each recipe states that; nothing here is a documented
vocalization of an extinct species.

## Voices

`voice_design/voices.json` holds each character's voice description, the
bilingual lines and one acting direction per event group.

```bash
$TBG_TTS_PYTHON tools/audio/voice_design/render_takes.py   # three seeded takes per line
$TBG_TTS_PYTHON tools/audio/voice_design/score_takes.py    # speech recognition and speaker match
python tools/audio/cli.py generate voice/explorer_default  # choose, master, install
```

A take is kept when the recognizer hears its line; among those the closest to
the profile's reference voice wins. The registry records the prompt, seed and
both scores. The voices are original synthetic designs. Never clone a real
person without written permission.

## Review

Automatic checks cover level, duration, clipping, hashes and licences. They do
not judge how a cue sounds. Open the audition page, listen, and change the
recipe.
