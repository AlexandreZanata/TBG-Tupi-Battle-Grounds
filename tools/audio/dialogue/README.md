# Record NPC dialogue

The local ZONOS client uses the shipped speaker IDs announced by the server
at `127.0.0.1:1919`. Linux generation also requires Python 3.11+ and FFmpeg
with the Vorbis encoder. Measurement of voice-profile separation uses NumPy.
No model, embedding, external URLs or unapproved media is required by the
game binaries.

From the repository root, check resident identities, translated dialogue,
quest givers, turn-ins and Talk targets.

```sh
python3 tools/audio/dialogue/generate.py check
```

Audition one quest in the capital. Specify the checked GGUF inputs used by the
existing local service. Observe its health before rendering. Only one batch
owns the ZONOS lock, and the shared service remains running.

```sh
python3 tools/audio/dialogue/generate.py generate \
  --out /path/outside/game-assets/npc-review \
  --gguf /path/to/gguf/backbone-ptq.gguf \
  --gguf /path/to/gguf/zac-keep2.gguf \
  --gguf /path/to/gguf/steer.gguf \
  --npc resident-resource-market --npc resident-frontier-forge \
  --npc resident-explorer-lodge --quest ch04_q01_raw_materials
```

Use the same command without the NPC and quest selectors for the full catalog.
Keep the output path to resume a batch. The FFmpeg pass trims only the outer
silence, targets −16 LUFS, and encodes mono Vorbis. Retakes use a deterministic
derived seed. The playlist shows the authored line and exact audio SHA-256.
The pronunciation substitutions apply to the synthesis request only.

```sh
python3 tools/audio/dialogue/generate.py measure --out /path/to/npc-review
python3 tools/audio/dialogue/generate.py playlist --out /path/to/npc-review
```

Metrics compare the same calibration text within each region and locale. The
proposed threshold is one normalized unit across log f0, spectral centroid
and spoken byte rate with scales 0.06, 0.10 and 0.08. The measurement exits
nonzero for an overlap below that threshold. Use the measurements to guide
auditions. They cannot establish voice identity or pronounce names on their
own. `retakes.json` records clips to regenerate or inspect.

For an installed native **debug** candidate, set
`TBG_ORIGINS_DIALOGUE_REVIEW_ROOT` to the directory with `review-index.json`.
The game then resolves exact hash-checked review clips without staging them
inside a package.

## Approved distribution

An explicit owner record supplies `version: 1`, `redistribution_cleared: true`,
the `rights_evidence` reference and an `approved` object mapping relative Ogg
paths such as `pt_br/resident-aruan/bark-1.ogg` to the exact SHA-256 named in
the playlist. The release index retains the generation receipt. Retain the
decision independently of the candidate output.

```sh
python3 tools/audio/dialogue/publish.py publish \
  --review /path/to/npc-review --approval /path/to/owner-decision.json
python3 tools/audio/dialogue/publish.py check-release
```

Both native package scripts run the release check. The shipped subtitle
catalog remains available when a recording is missing.
