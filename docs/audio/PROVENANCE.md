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

## ZONOS3-Mini NPC spoken dialogue

[ADR-0074](../decisions/ADR-0074-npc-spoken-dialogue.md) applies to NPC
speech. The local runtime snapshot is Zyphra ZONOS3-Mini commit `77a3baf`;
its repository `README.md` and `LICENSE` identify MIT runtime code. The
publisher identifies the GGUF weights as Apache 2.0. The local runtime had
the following file digests.

| GGUF | SHA-256 |
| --- | --- |
| `backbone-ptq.gguf` | `66fceb6d73a8c30bde80249e4112bb308380ab7f3384fa11c8e4048115e4ceec` |
| `zac-keep2.gguf` | `834e5b70b88294afc3c702a478487e0664dcc6b574c16fc6167d72444aabeafd` |
| `steer.gguf` | `6e8e3f86e89a09801ce083b9286f43263ec696acfaff72e25aca537aa9efa90c` |

The owner directed the project on 2026-12-10 to use Zyphra's official
open-license GitHub documentation as the redistribution evidence for the
supplied default presets. Zyphra tracks these preset embeddings and their
reference assets in the MIT-licensed runtime repository. The twelve
embeddings used here match the tracked GitHub checkout byte for byte.
The model repository separately identifies the GGUF weights as Apache 2.0.
The published material does not identify individual voice contributors.
This record is the owner's licensing basis for the supplied presets.
The review package carries generated dialogue and receipts; the game package
does not distribute model weights, embeddings or reference recordings.
[Source and embedding receipts](../evidence/media/origins-npc-dialogue/upstream-voice-licensing.json) ·
[Zyphra MIT license](https://github.com/Zyphra/ZONOS3-Mini/blob/77a3bafdeb2eb2b99d1c15d2bf3339b6062bfc74/LICENSE) ·
[Zyphra default voice catalogue](https://github.com/Zyphra/ZONOS3-Mini/blob/77a3bafdeb2eb2b99d1c15d2bf3339b6062bfc74/assets/default_voices/README.md) ·
[Model license and card](https://huggingface.co/Zyphra/ZONOS3-Mini)

Each review receipt includes the exact local model hashes, speaker or
embedding blend, runtime controls, generated seed, UTC timestamp, text and
audio hashes and automatic clip measurements. The owner must approve the
exact clip hash before packaging, separately from the rights decision.


On 2026-12-10 the owner approved all 1,760 in-game recordings in the
verified playlist for Origins 0.9.6.1. The distribution manifest records
880 clips per locale with their approved file hashes. The calibration
audio stays in the local review set.
[Distribution approval](../evidence/media/origins-npc-dialogue/owner-voice-approval-0.9.6.1.json)
