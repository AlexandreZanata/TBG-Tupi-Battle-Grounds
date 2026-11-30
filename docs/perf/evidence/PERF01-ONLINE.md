# PERF01 — online client profile

Branch `phase/origins-beta`, 2026-11-30. Release build of
`tbg-world-client` on the owner's laptop (real display, borderless
fullscreen 1920×1080, vsync off) connected to the protected preview at
`wss://api.tupibg.com/ws` with the six companion bots running. Raw
reports are in `.local/evidence/PERF/online/` (not committed).

## Method

The online client now uses the same profiler as the prototype
(`src/profile.rs`, method in [PERF00–PERF02](PERF00-PERF02.md)):

```sh
tbg-world-client --token-file FILE --connect wss://api.tupibg.com/ws \
  --fullscreen --profile 25 [--profile-walk] --profile-report FILE
```

Recording starts 5 s after the view is ready: the server session is
active, the local avatar is in the snapshot, and every visible model has
settled. `--profile-walk` replaces the movement keys with a closed
eight-heading loop (2 s per heading) sent through the normal
`PlayerIntention` path; the log prints the server-confirmed position at
each turn. The recorded walk covered an octagon of about 14 × 14 m around
(−5, −22) m in the Capital. Frames slower than 8.33 ms are logged with the
scene's entity count (first 64 per run).

## Results

| Run | Seconds | Entities | FPS | p50 | p95 | p99 | Max | 1% low | > 8.33 ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Standing | 25 | 476 | 440 | 2.01 | 3.73 | 4.71 | 10.1 | 188 | 2 / 10,991 |
| Walk, run 1 | 25 | 476 | 441 | 2.01 | 3.76 | 4.65 | 29.7 | 178 | 3 / 11,016 |
| Walk, run 2 | 25 | 476 | 440 | 2.00 | 3.78 | 4.49 | 9.6 | 198 | 1 / 11,013 |
| Walk | 60 | 440–476 | 431 | 2.01 | 3.91 | 4.79 | 16.2 | 169 | 27 / 25,849 |

Times are milliseconds. GPU work is 0.37–0.44 ms per frame (main opaque
pass 0.22–0.29 ms); the main-world update is 0.93 ms p50 and 1.8 ms p95.
The frame is CPU-bound at about 2 ms, below the offline forest (2.4 ms)
because the online regions still have flat ground and box obstacles.

The owner's goal holds online with a wide margin: every run has p95 under
4 ms (budget 8.33 ms) and 1% low of at least 169 FPS (goal 120).

## Slow frames

- Walk run 1 had one 29.7 ms frame whose main-world update took 26.6 ms.
  It did not repeat in 110 s of later runs; its cause is unknown.
- The 60 s walk had a burst of 8.7–11 ms frames about every 0.4 s
  between 3 s and 17 s, then only a few. The main-world update in those
  frames stayed at 0.8–3 ms, so the extra time was outside the game's
  systems (render submission or presentation). The machine was not idle
  (load average about 3 just after the runs).
- The HUD writes its text only when it changes (about 20 times per second
  with the server tick), so it is not a hot spot.

No optimization was made in this step: no measured cost threatens the
goal, and optimizations land only with before/after evidence.

## Not yet measured

Crowds (25 bots on a local server, the agreed 25 × 60 s limit), the
Ancestral Forest online, Windows and desktop web, and latency above the
preview's. No capacity claim is made from these runs.
