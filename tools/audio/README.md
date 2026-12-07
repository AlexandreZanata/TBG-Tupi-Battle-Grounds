# TBG Bioacoustic Engine and Procedural Audio Factory 3.0

The pilot synthesizes audition candidates on the CPU from versioned acoustic
profiles, mathematical oscillators, resonators and seeded noise. Candidate
generation does not require recorded audio, model weights, external APIs or
a GPU. The installed game sound bank is the read-only comparison baseline
during this pilot. [Architecture and migration](../../docs/audio/ARCHITECTURE.md)

## Run the pilot

Install Python 3.11+, NumPy, SciPy and a local FFmpeg build with `libvorbis`
and `ffprobe`. SoundFile is optional for the original recorded-session
analysis command. Install R and the CRAN Soundgen package only to compare
that offline backend.

```sh
python tools/audio/cli.py doctor
python tools/audio/cli.py audit
python tools/audio/cli.py build --changed --jobs 2
python tools/audio/cli.py validate
python tools/audio/cli.py preview
```

Open the printed loopback URL for the Origins Audio Lab. Filter by species,
category, behavior and method. Select a candidate, listen against its
shipped reference when one exists, or create a variation by adjusting the
seed and method. The Lab displays waveform, frequency spectrum and
spectrogram. Review naturalness, identity, impact, immersion, electronic
artifacts, behavior fit, technical quality, repetition and fit with Origins.
Reviews and favorites persist locally. A downloaded archive contains only
manually approved candidates and their provenance. The Lab does not install
sounds into the game.

Candidate files are stored in `$TBG_AUDIO_CACHE/procedural-v3`, with
`~/.cache/tbg-audio-factory/procedural-v3` as the default. Pass
`--work-dir PATH` to generation, validation, registry or preview to use
another workspace. Generated WAV masters and Ogg candidates live outside
shipped `assets`. Builds reuse verified results for matching inputs and
create a new identity when the relevant profile, algorithm, dependency
version or seed changes.

## Select and compare

```sh
python tools/audio/cli.py synthesize --species austroraptor --behavior threat --method hybrid
python tools/audio/cli.py synthesize --species all --primary-only --jobs 2
python tools/audio/cli.py synthesize --category weather --method physical
python tools/audio/cli.py synthesize --species carnotaurus --behavior call --method soundgen
python tools/audio/cli.py variants --species carnotaurus --behavior call --seed 481209 --count 3
python tools/audio/cli.py benchmark --category footsteps
python tools/audio/cli.py registry --pilot
```

`build` renders the primary behavior for each of the seven pilot species
with four native methods, and eight pilot effects with two methods. The
explicit Soundgen comparison is separate from the default CPU build.
A fresh workspace lets two renders be compared by SHA-256.

## Build the gameplay creature bank

The creature bank replaces the cues under `assets/audio/sfx/creatures/`,
including creature calls, movement, and combat feedback. It uses the game
manifest for cue IDs, routing and durations. The build stages the Ogg files
and provenance before verification. Installation updates only the creature
files and their entries in the manifest and provenance registry.

```sh
python tools/audio/cli.py creature-bank build --out /tmp/origins-creature-bank --jobs 4
python tools/audio/cli.py creature-bank verify --out /tmp/origins-creature-bank
python tools/audio/cli.py creature-bank install --out /tmp/origins-creature-bank
```

Verification checks the staged creature hashes and checks the existing audio
outside the creature bank against its manifest. The rollout evidence records
the independent comparison to the release tag.
[Creature rollout evidence](../../docs/audio/evidence/BIO07-CREATURE-ROLLOUT.md)

## Build the ancestral portal cues

ADR-0061 adds the gateway hums and transit layers under `sfx/portal/`. The
build stages the Ogg files, receipts and manifest rows under `--out/portal/`.
Verification decodes the staged files and checks every other shipped cue
against its manifest hash. Installation appends or replaces only the portal
rows, receipts and files.

```sh
python tools/audio/cli.py portal-bank build --out /tmp/origins-portal-bank --jobs 2
python tools/audio/cli.py portal-bank verify --out /tmp/origins-portal-bank
python tools/audio/cli.py portal-bank install --out /tmp/origins-portal-bank
```

[Portal cue evidence](../../docs/audio/evidence/PORTAL-CUES.md)

## Inspect shipped cues

Read-only tools for the current game bank remain available.

```sh
python tools/audio/cli.py registry
python tools/audio/cli.py preview --shipped creature/raptor --out /tmp/origins-baseline-audition
python tools/audio/cli.py session EVIDENCE_DIR
```

[Listening samples and test evidence](../../docs/audio/evidence/BIO00-BIO06.md) ·
[Roadmap](../../docs/audio/ROADMAP.md) ·
[Provenance and licenses](../../docs/audio/PROVENANCE.md)
