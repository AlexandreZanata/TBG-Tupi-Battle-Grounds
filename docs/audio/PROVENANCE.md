# Procedural audio provenance

Each candidate receipt records its source as `procedural_synthesis`, selected
profile and behavior, method, version, seed, 48 kHz rate, output channel
count, mastering parameters, dependency versions, code hashes, measurements
and SHA-256 for each file. External-sample and model lists must be empty.
Reviews are stored separately and tied to the candidate's artifact digests.
The project owner controls licensing and approval of the generated sounds.

Each receipt describes the environment of production. Matching inputs
within the measured Linux environment produced identical WAV and Ogg bytes.
Independent toolchain and floating-point versions can give different bytes
on other environments. A listening sample can be identified by the SHA-256
of its Ogg even when the original workspace is unavailable.

## Offline dependencies

- CPython runs the tooling, and NumPy and SciPy provide array processing,
  filters and numeric analysis. NumPy and SciPy use BSD terms. [NumPy license](https://numpy.org/doc/stable/license.html) · [SciPy license](https://github.com/scipy/scipy/blob/main/LICENSE.txt)
- FFmpeg and ffprobe run as separate local executables. FFmpeg's distribution
  license depends on how the executable was built. [FFmpeg license](https://ffmpeg.org/legal.html)
- Optional R Soundgen runs as a local subprocess under GPL version 2 or later.
  The bridge uses the installed package and records its version in each
  Soundgen receipt. Its measured environment lists signal under GPL-2, tuneR
  and MASS under GPL-2 or GPL-3, and phonTools under BSD two-clause terms
  with its license file. [Soundgen package and license](https://cran.r-project.org/package=soundgen)
- The existing Rust decoder plays Vorbis files. Python, R, FFmpeg and their
  production dependencies are outside the game's runtime package.

## Shipped audio

The schema-2 manifest and provenance registry retain the release attributions
for ambience, background fauna, equipment, voices and other audio outside
the gameplay creature bank. The 506 procedural cue records include the
original duration and level targets, seed, code hashes and codec measurements.
The synthesizer takes those metadata inputs and generates new audio without
reading the old samples. The Lab can still read shipped files for comparison.
[Creature rollout evidence](evidence/BIO07-CREATURE-ROLLOUT.md)

The ADR-0061 portal cues are new procedural cues with no earlier release
audio. Their receipts use the `ancestral-portal` generator and record the
seed, code hashes, loop flag, seam rotation, level target and codec
measurements.
[Portal cue evidence](evidence/PORTAL-CUES.md)
