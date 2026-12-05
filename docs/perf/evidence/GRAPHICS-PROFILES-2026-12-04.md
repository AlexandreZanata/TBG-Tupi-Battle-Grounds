# Graphics profiles chosen from the hardware (2026-12-04)

Decision: [ADR-0044](../../decisions/ADR-0044-graphics-profiles-from-hardware.md).
Visual contract: [Graphics profiles chosen from the hardware](../../ui/DESKTOP-UI-CONTRACT.md#graphics-profiles-chosen-from-the-hardware-2026-12-04).

## Setup

- **Machine.** Laptop with an i7-13620H (6 performance cores with two
  threads each, 4 efficiency cores; 16 threads), 31 GiB, an Intel UHD
  (Raptor Lake-P, Mesa ANV, reported as "Intel(R) Graphics (RPL-P)") and
  an RTX 4060 Laptop GPU (NVIDIA 595.104.02).
- **Captures.** The native performance lab (disposable PostgreSQL, dev
  server, private Sway display at 1920 × 1080), capacity mode (VSync off),
  a 5 s warm-up and 30 s of frames per run, one run per row.
  - `--adapter Intel` selects the iGPU through `WGPU_ADAPTER_NAME`.
  - Without it, wgpu picks the RTX 4060.
  - The Sway compositor also renders on the iGPU, as it would on a
    machine without a dedicated GPU.
- **Builds.** `main` is 8831d903 (PR #153's tip). `tiers` is this branch.
  Both use the same server, assets and content from 8831d903.
- **Noise.** The same Low build measured 59.0 and 54.6 FPS in two runs on
  the iGPU, so single-run differences under about 8 % are not findings.
- **NVIDIA throttling.** Since about 16:46 the RTX 4060 has reported the
  SW power cap and SW thermal slowdown even at idle. NVIDIA frame rates in
  this document are therefore a lower bound and only compare runs taken
  minutes apart.
- **Binaries.** `main` client sha256 7e670790…, `tiers` client
  cea0465b…, server built from 8831d903.

## Automatic choice

`tiers Auto` stores no profile, as on a first launch.

| Renderer | Machine | Profile chosen (profile report) |
|---|---|---|
| Intel UHD (iGPU) | Integrated, 16 threads, 31 GiB, unknown marketing name | Low |
| RTX 4060 Laptop | Discrete, 16 threads, 31 GiB, 1920 × 1080 window | Ultra |

The frame-rate step-down does not run during profile captures, so it has
no live measurement here. Its budget and median window are covered by unit
tests. At 144 Hz, Ultra must keep a median of 9.2 ms; this laptop's Ultra
runs at 12.4–16.0 ms, so it would step down to High once in the world. On a
60 Hz display (budget 18.3 ms) it would keep Ultra.

## Frame rate per profile

Columns:

- **GPU ms** is the sum of the top-level render passes.
- **Opaque**, **SSAO** and **Shadows** are the main opaque pass, contact
  shade and the per-view shadow pass.

### Intel UHD, all 16 threads

| Scene | Build and profile | FPS | p50 ms | p95 ms | GPU ms | Opaque ms | SSAO ms | Shadows ms |
|---|---|---|---|---|---|---|---|---|
| explorer-city | main Low | 22.1 | 44.77 | 50.95 | 40.90 | 28.77 | 4.13 | 2.14 |
| explorer-city | main High | 20.7 | 48.12 | 58.07 | 43.68 | 31.56 | 4.12 | 2.27 |
| explorer-city | tiers Low | 54.6 | 18.27 | 22.90 | 14.62 | 10.08 | — | 1.04 |
| explorer-city | tiers Medium | 31.4 | 31.56 | 36.53 | 26.58 | 19.46 | — | 2.14 |
| explorer-city | tiers High | 20.7 | 48.17 | 54.80 | 44.04 | 30.90 | 4.48 | 2.35 |
| explorer-city | tiers Auto (Low) | 58.9 | 16.93 | 20.83 | 14.48 | 10.24 | — | 1.03 |
| outer-forest | main Low | 21.1 | 47.01 | 54.72 | 40.72 | 26.63 | 3.72 | 4.42 |
| outer-forest | main High | 19.7 | 50.49 | 58.27 | 44.35 | 29.40 | 3.93 | 4.32 |
| outer-forest | tiers Low | 63.1 | 15.76 | 19.56 | 13.53 | 9.37 | — | 0.84 |
| outer-forest | tiers Medium | 33.2 | 29.92 | 35.10 | 25.31 | 17.92 | — | 2.49 |
| outer-forest | tiers High | 20.1 | 49.30 | 56.29 | 43.42 | 29.68 | 3.61 | 4.34 |
| outer-forest | tiers Auto (Low) | 65.9 | 14.94 | 18.92 | 12.83 | 9.18 | — | 0.82 |

The iGPU is limited by pixels: the main opaque pass is 70 % of GPU time
on High. Two results follow:

- **Low runs 2.6–3.1 times faster** than main's Low.
- **Medium (31–33 FPS) is below its 55 FPS floor on this iGPU.** An
  automatic Medium would therefore step down to Low here. Medium is meant
  for integrated GPUs about twice this one's size and for older discrete
  GPUs.

### Intel UHD on four efficiency cores (`taskset -c 12-15`)

A cheap machine: four 3.6 GHz cores without SMT, with the same iGPU.

| Scene | Build and profile | FPS | p50 ms | p95 ms | GPU ms | Main-world update p50 ms |
|---|---|---|---|---|---|---|
| explorer-city | main High | 22.1 | 45.01 | 52.27 | 41.64 | 6.11 |
| explorer-city | tiers Low | 61.2 | 16.00 | 20.44 | 13.78 | 5.07 |
| outer-forest | main High | 20.8 | 47.74 | 53.04 | 42.28 | 5.32 |
| outer-forest | tiers Low | 66.8 | 14.77 | 16.89 | 12.92 | 4.90 |

The CPU is not the limit at 60 FPS on four cores: the main-world update
stays near 5 ms.

### RTX 4060 Laptop (throttled; lower bound)

| Scene | Build and profile | FPS | p50 ms | p95 ms | GPU ms | Opaque ms | SSAO ms | Shadows ms |
|---|---|---|---|---|---|---|---|---|
| explorer-city | main High | 101.8 | 9.46 | 13.29 | 8.42 | 4.58 | 1.32 | 0.49 |
| explorer-city | main Ultra | 99.0 | 9.52 | 14.93 | 8.46 | 4.61 | 1.32 | 0.53 |
| explorer-city | tiers High | 101.7 | 9.47 | 13.78 | 8.26 | 4.47 | 1.30 | 0.49 |
| explorer-city | tiers Ultra | 77.9 | 12.41 | 17.19 | 10.41 | 4.60 | 2.31 | 1.42 |
| explorer-city | tiers Auto (Ultra) | 76.5 | 12.59 | 17.66 | 11.46 | 5.27 | 2.68 | 1.45 |
| outer-forest | main High | 96.0 | 10.08 | 13.30 | 8.58 | 4.33 | 1.30 | 0.94 |
| outer-forest | main Ultra | 95.1 | 10.21 | 13.75 | 8.73 | 4.45 | 1.32 | 0.96 |
| outer-forest | tiers High | 94.4 | 10.25 | 14.00 | 8.93 | 4.46 | 1.51 | 0.95 |
| outer-forest | tiers Ultra | 61.6 | 16.01 | 19.97 | 12.12 | 4.43 | 2.37 | 3.34 |
| outer-forest | tiers Auto (Ultra) | 62.9 | 15.86 | 19.06 | 11.69 | 4.12 | 2.18 | 3.40 |

**High is unchanged.** Same passes, the same per-pass cost within the
noise, and the same frame rate on both GPUs (Intel 20.7 vs 20.7 and
20.1 vs 19.7; NVIDIA 101.7 vs 101.8 and 94.4 vs 96.0).

**Ultra's cost is real.** Its 4096 sun map (3.3 ms in the forest) and
SSAO High (2.4 ms) cost 23–35 % of the frame rate. The step-down keeps
it only where the display's pace survives.

## Low variants tried on the Intel UHD (explorer-city)

| Variant | FPS | Opaque ms | Kept |
|---|---|---|---|
| 70 % scale, FXAA, no prepass | 46.1 | 16.20 | — |
| + depth prepass | 48.9 | 13.11 | yes |
| + hardware 2×2 shadow filter instead of Gaussian | 49.8 | 12.72 | no: inside the noise, harder shadow edges |
| 60 % scale with depth prepass and Gaussian | 59.0 | 10.05 | yes |

Without a prepass, the main pass shaded 2.6 fragments per pixel; the
depth-only prepass removes most of that overdraw for 0.5 ms.

One Intel run (the first hardware-2×2 run) ended in an i915
"context reset due to GPU hang". The identical binary then ran cleanly,
and no later run on the iGPU hung. This is recorded, not explained.

## Stills

Deterministic stills (`--profile-still`) on the RTX 4060 at 1920 × 1080:

- Explorer City: [all four profiles](media/graphics-profiles/explorer-city-profiles.jpg),
  [1:1 crop](media/graphics-profiles/explorer-city-profiles-crop.jpg).
- Outer Forest: [all four profiles](media/graphics-profiles/outer-forest-profiles.jpg),
  [1:1 crop](media/graphics-profiles/outer-forest-profiles-crop.jpg).

What they show:

- **Low** is visibly softer, from 60 % resolution and FXAA, and has softer
  sun shadows. It keeps the ENV16 Low world budget: shorter draw range and
  half the walk-through cover.
- **Medium** is slightly soft.
- **High** is the reference.
- **Ultra** has crisper sun-shadow edges.
- **The interface** is drawn at full resolution and is identical in every
  profile, as are the marker ring and the HUD positions.

## Not verified

- **Windows.** Not built or run, including the memory probe
  (`GlobalMemoryStatusEx`).
- **Desktop web.** Web phase deferred. The browser keeps High as its
  automatic profile.
- **Live step-down.** Unit tests only; profile captures do not run it.
- **Selector caption with "Auto".** Unit tests only; no panel capture.
- **Photo mode, cursor picking and nameplates below native resolution.**
  These rely on the offscreen image keeping the window's logical size.
  The marker ring and nameplates line up in the stills, but no
  interactive check was made.
- **Hardware not on hand.** Machines with fewer than six threads, under
  7 GiB of memory, or a mid-range integrated GPU (Iris Xe, Radeon 780M)
  were not available.
