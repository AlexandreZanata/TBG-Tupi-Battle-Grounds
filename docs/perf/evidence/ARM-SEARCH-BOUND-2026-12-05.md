# Bounded arm search: measured (2026-12-05)

The owner approved a cheaper arm search for remote riders on 2026-12-05, on the condition that
nothing visible changes ("sem perder qualidade no game ... mantermos tudo que temos
visualmente"). Instead of searching less often, which would change the pose between searches,
the search now finds the same answer with less work.

## Why

After bone frames and parallel rider IK (#155), the weapon contact solver's arm search was the
largest remaining part of rider IK: `reach_palm` held 68.5 % of rider IK time inclusive, most of
it in `choose`, which solves a two-bone chain for each of up to 49 grip roll and elbow swivel
candidates ([POSE-BONE-FRAMES](POSE-BONE-FRAMES-2026-12-05.md)).

## Change

- **Floors.** A candidate's full cost is its wrist discomfort, plus fixed costs for swivel, roll
  and distance from the last frame's choice, plus its overlap with the body. Discomfort and overlap
  are never negative, and the fixed costs are known before the chain is solved. That fixed part is
  the candidate's floor: computed with the same additions in the same order, it never exceeds the
  full cost in floating point either. Candidates are taken in order of their floor, and the search
  stops at the first floor that reaches the best full cost found. As before, a chain whose wrist
  cost alone reaches the best skips its overlap test, and the best one's grid neighbours are always
  measured for the soft minimum.
- **Rest frames once per solve.** Each arm bone's rest frame about its pole was rebuilt for every
  candidate; it is built once per solve. Same function, same input, same bits.
- **Ties.** Equal full costs go to the lower wrist cost, the order in which the exhaustive search
  met them.

## Same answer

`the_bounded_search_chooses_bit_for_bit_what_measuring_every_candidate_chooses`: on 4,000 random
arms (with and without poles, both sides), palms, grips, memories and guards, the bounded search's
roll and swivel equal the former exhaustive search's bit for bit. The exhaustive search is kept in
the test as the reference.

## Results

Crowd lab: NVIDIA RTX 4060, High, Explorer City, 25 load-test bots on their raptors, stack-sampled
(20 Hz, 30 s per run), four runs per build in ABBA order. D1 is main with delta snapshots
(ADR-0048); D2 is D1 plus this change. Both use the same 1.21 server and bots.

| Build | FPS | Main-world update p50 | p95 | Rider IK, wall | Rider IK, CPU | `reach_palm`, CPU |
|---|---|---|---|---|---|---|
| D1 | 75.8 | 8.57 ms | 15.96 ms | 8.0 % | 18.2 % | 12.3 % |
| D2 | 75.4 | 8.60 ms | 16.11 ms | 7.0 % | 13.6 % | 7.1 % |

Medians for FPS and update times, means for the shares. CPU share counts every thread's samples,
wall share the samples where any thread was in the work.

- **CPU:** the arm search's CPU fell by 42 %, and rider IK's by a quarter.
- **Frame time:** unchanged within noise at 25 riders. Rider IK runs on several threads (#155), so
  on this 16-thread CPU the freed time is on the worker threads, not on the frame's critical path.
  It reaches frame time once the workers are saturated: more riders in view, or fewer cores.
- **FPS:** the rig is GPU-bound at this load (about 75 FPS).

Random cases, the worst case (`search_cost`, ignored): 12.44 µs bounded against 12.26 µs
exhaustive per solve. Random palms are rarely comfortable, so the floors seldom reach the best
cost and almost every chain is solved; the ordering then costs about 1.5 %.

## Checks

- `cargo test --release -p tbg-world-client --lib -- ik::`: 33 passed (1 ignored, the timing
  test), including the bit-for-bit equality with the exhaustive search.
- Release client build of D2 (this change on the delta tree): no warnings beyond the vendored
  wgpu-core lint warning that was already there.

## Not verified

Windows and desktop web: pending in the contract; the web phase is deferred.
