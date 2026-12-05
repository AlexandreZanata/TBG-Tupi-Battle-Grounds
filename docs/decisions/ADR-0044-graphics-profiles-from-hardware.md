# ADR-0044: Graphics profiles chosen from the hardware

- Status: Implemented on Linux (Intel UHD and RTX 4060 Laptop measured).
  Windows, desktop web and a live run of the automatic step-down remain
  pending.
- Date: 2026-12-04

## Decision

Until the player picks a graphics profile, the client picks it from the
hardware. The selector cycles Automatic, Low, Medium, High and Ultra;
Automatic shows the profile in use.

- **At launch** the client reads the renderer (software, virtual,
  integrated or discrete), its texture limit and temporal support, the
  CPU thread count, system memory and the window size. Software, virtual
  and constrained machines (fewer than 6 threads, under 7 GiB, no
  temporal path) start Low. Integrated GPUs start Low unless their name
  is a known strong one (Iris Xe, Arc, Radeon 680M and newer), which
  starts Medium. Discrete GPUs start Ultra with 12+ threads, 15+ GiB and
  a window up to 1440p, High with 8+ threads, otherwise Medium.
- **In the world** an automatic profile steps down one level when its
  median frame time stays over budget for two 8-second windows after a
  20-second settle: 55 FPS for Low to High, and the display's refresh
  rate (capped at 120 Hz, with 10 % slack) for Ultra. It never steps up.
  The result is stored with the renderer's name, so the next launch on
  the same renderer starts there and another renderer chooses again.
- **Each profile carries a render budget** next to its existing world
  budget (draw range, cover, wind, clouds, wildlife, anisotropy):

  | | Low | Medium | High | Ultra |
  |---|---|---|---|---|
  | World resolution (interface stays native) | 60 % | 85 % | 100 % | 100 % |
  | Antialiasing | FXAA with depth prepass | TAA | TAA | TAA |
  | Contact shade (SSAO) | off | off | Medium | High |
  | Sun shadow map | 1024 | 2048 | 2048 | 4096 |
  | Point and spot light shadows | off | off | as authored | as authored |

High keeps every value the world camera used before; it is the reference
look. Settings files written by older clients keep any stored profile
other than High as the player's choice; a stored High, which was only the
default, becomes Automatic.

## Consequences

A machine without a dedicated GPU now starts on a profile it can run:
on the reference Intel UHD (Raptor Lake-P) at 1080p, Low went from 21–22
to 55–66 FPS. Weak hardware loses image detail (lower internal resolution,
no contact shade, no local light shadows), never world content or
authority: navigation, collision, combat and every server outcome are
identical on every profile. Strong machines get Ultra only while it
keeps the display's pace. The browser build keeps High as its starting
profile until the web phase reopens.

[Evidence](../perf/evidence/GRAPHICS-PROFILES-2026-12-04.md) ·
[Visual contract](../ui/DESKTOP-UI-CONTRACT.md#graphics-profiles-chosen-from-the-hardware-2026-12-04)
