# Intel integrated graphics: freeze, then crash, after 0.9.4.2 (2026-12-08)

Evidence for the investigation of a player report and for the client fix on branch
`fix/origins-intel-igpu-indirect-draws`, cut from `origin/main` `29c9ad9d` (the 0.9.4.2 release
commit). Contract: [C022](../contracts/C022-rendering-and-presentation.md), invariant `C022-I01`
(a platform adapter may translate graphics services while the visible result stays the same).

- **Report (owner, 2026-12-08):** a friend's Positivo laptop, Intel Core i5 12th generation, no
  dedicated GPU (Intel Iris Xe or UHD integrated graphics), 22 GB RAM. After updating to the latest
  release the game opened, froze and closed. The OS was not stated. Positivo ships Windows 11, so
  Windows is the assumed target; Linux was checked too.
- **Release:** `origins-v0.9.4.2` (Latest since 2026-12-08, commit `29c9ad9d`), after `0.9.4.1`
  (`52291138`) and `0.9.3.1.01` (`fd44ed03`). Windows zip 1.30 GB; `0.9.3` was 0.99 GB.
- **Rule for the numbers below:** a result is listed only if the command next to it produced it.

## 1. What did not reproduce (this host, 2026-12-08)

All runs used the installed Linux release `0.9.4.2` (`~/.local/share/tbg-origins/versions/29c9ad9`)
on this host's Intel iGPU (Raptor Lake-P, Mesa 26.1.6 ANV), selected with
`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/intel_icd.json`, on a private Xvfb display with
`MESA_VK_WSI_DEBUG=sw` (Xvfb has no DRI3, so ANV presents through the software path), a fresh
`XDG_CONFIG_HOME` and a local server: `scripts/origins-frontier-fixture.sh ... tunnel` with the
debug server built from `38e0ccab` (the same source as the release).

The 2026-12-09 report in section 8 comes from a different machine (Iris Xe, Tiger Lake), so these
negative results do not cover it.

| Case | Result |
| --- | --- |
| Launcher, 45 s | No panic, no render error. |
| Game, automatic profile (`suggests Low`), Explorer City, 150 s | Entered the world, HUD and mount drawn; no panic, no render error. |
| Game, Medium (TAA, 2048 shadow map, render scale 0.85), 120 s | Same. |
| Game, 1366×768 at scale 1.0 and 1.25, 75 s each | Same; the HUD overflows the right edge (layout, not a crash). |
| Memory at Low after 90 s | GPU 2.8 GB (`drm-total-system0` in `/proc/PID/fdinfo`), RSS 2.9 GB. |

Bevy logs `GPU preprocessing is fully supported on this device` on this iGPU, so mesh batches are
drawn with indirect calls here as well. The Linux driver handles them.

Source review (git against the tags, nothing built):

- Between `0.9.4.1` and `0.9.4.2` no shader, material, graphics setting, `third_party` patch,
  texture or model changed and `Cargo.lock` is identical. The only render-load change is the new
  orbit camera (default 27° at 10.5 m instead of about 36° at 13 m), which shows more of the city.
- The large growth is `0.9.3.1`: textures inside models went from 696 M to 895 M texels and loose
  PNGs from 345 M to 416 M; Explorer City grew from 88×146 m with 81 structures to 180×180 m with
  101 structures. KTX2 is off, so textures stay RGBA8 in shared memory.
- Graphics profile logic (`settings/hardware.rs`, `settings/quality.rs`) is unchanged in every
  candidate. On Windows an Iris Xe is named `Intel(R) Iris(R) Xe Graphics` and gets **Medium**;
  the same class of iGPU on this host is named `Intel(R) Graphics (RPL-P)` and gets Low, so Medium
  on Intel was never measured.
- Saved settings: `SettingsState::from_json_str` falls back to defaults on a parse error and the
  new camera fields are clamped; no panic path was found.
- The updater: from `0.9.3` and older, the in-game updater cannot parse a four-part version
  (`0.9.4.2`) and reports an error; it does not crash.

## 2. Why a freeze ends in a closed game

Bevy 0.20.1's default `RenderErrorHandler` quits the app on every render error, a lost device
included (`bevy_render-0.20.1/src/error_handler.rs`, the `Default` impl and the device-lost
callback). On Windows a GPU that stops answering for about 2 s is reset by the driver (TDR) and the
device is removed: the screen freezes, then the window closes. The Windows executable is a console
program, so that console, the only place the error was printed, closes with it. No file was kept.

## 3. Causes, ranked

1. **Intel's Windows driver hangs on indirect draw calls.** Intel support article
   [000102979](https://www.intel.com/content/www/us/en/support/articles/000102979.html), "Simple
   WebGPU application Hangs with Indirect Draw Calls on UHD 700 and Iris Xe iGPUs" (Windows 11,
   last reviewed 2026-07-02): a hang that ends in `DXGI_ERROR_DEVICE_REMOVED`, no fixed driver and
   no workaround listed. Bevy draws every mesh batch indirectly when GPU culling is available, which
   is the case on these iGPUs. This matches "froze, then closed" exactly. It does not by itself
   explain why an older build worked: every candidate release uses the same Bevy 0.20.1 path. A
   driver update by Windows Update, or more indirect draws per frame (the larger city of `0.9.3.1`,
   the flatter camera of `0.9.4.2`, every defeat now returning to Explorer City) would; neither is
   confirmed.
2. **Medium on an Iris Xe.** The automatic profile gives an Iris Xe Medium (TAA with depth and
   motion prepasses), never measured on Intel. A heavier frame makes a driver reset more likely; on
   its own it should only cost frame rate.
3. **Something Windows-only outside rendering** (the updater handoff into `.origins-versions`,
   WinMM audio). No evidence; the updater fails with a caption, not a crash.

## 4. The fix

- `crates/tbg-world-client/src/gpu_quirks.rs`: once the renderer has picked its adapter, an Intel
  (`0x8086`) integrated GPU gets `NoIndirectDrawing` on every camera, from an observer
  and a `PreStartup` pass for cameras spawned earlier. Shadow views follow their camera
  (`third_party/bevy_pbr/src/render/light.rs`, `gpu_preprocessing_mode`). Mesh data is still built
  on the GPU; culling stays on the CPU; the picture does not change (`C022-I01`). The same choice
  sets `GlobalClusterSettings::gpu_clustering` to `None`, the documented switch for CPU light
  clustering. `TBG_ORIGINS_GPU_SAFE=on` forces the safe path anywhere (QA, support) and `off`
  forces the fast one. Installed in the launcher, the game, the offline practice and the Asset Lab.
- `crates/tbg-world-client/src/client_log/`: the launcher and the game write `launcher.log` and
  `game.log`, keeping the previous session as `*.previous.log`, in `%APPDATA%\tbg-origins\logs` on
  Windows (beside `settings.json`) and `$XDG_STATE_HOME/tbg-origins/logs` or
  `~/.local/state/tbg-origins/logs` on Linux; `TBG_ORIGINS_LOG_DIR` moves them. A panic hook writes
  the panic, its thread and a backtrace into the file. Files stop at 16 MiB. The file carries the
  console's lines; the client does not log credentials.

## 5. Validation

Host: this workstation, Linux, Intel Raptor Lake-P iGPU through Mesa ANV. Every Cargo run held
`/tmp/tbg-validation-$(id -u).lock` with two jobs, target `/data/tbg-origins-intel-igpu-target`.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Clean. |
| `python3 scripts/check-frame-rules.py` | Exit 0. |
| `cargo test --release -j 2 --locked -p tbg-world-client --lib -- gpu_quirks` | 6 passed, 0 failed (438 filtered out). The only warnings are the existing `game/catalog.rs` `line_forms` dead code and the vendored `wgpu-core` lint. |
| `cargo build --release -j 2 --locked -p tbg-world-client` | Built. |

Real client from the earlier branch against the local server (same rig as section 1, Low profile,
`TBG_ORIGINS_LOG_DIR` pointing at a scratch folder; recorded 2026-12-08 with the then-current
names):

| Run | Result |
| --- | --- |
| Default, 90 s | No `gpu_quirks` line (Linux kept indirect draws at the time). `game.log` holds the same 12 lines as the console. |
| `TBG_ORIGINS_INDIRECT_DRAWS=off` (now `TBG_ORIGINS_GPU_SAFE=on`), 90 s | `Indirect draws off (Requested): each camera draws its mesh batches directly`. World, HUD, rider, mount and sun shadow drawn as in the default run; the remaining pixel difference follows the in-game clock (15:55 against 16:19) and animation. No warning or error. |
| Xvfb without `MESA_VK_WSI_DEBUG=sw` (a real panic: no present mode) | `game.log` ends with `PANIC in thread 'Render thread': panicked at .../bevy_render-0.20.1/src/view/window/mod.rs:503:13` and the message, then a symbolized backtrace. The process still exited with status 0. |
| Launcher twice, 15 s each | `launcher.log` and `launcher.previous.log`, one per run. |

Launcher under Xvfb on this Intel iGPU (Mesa ANV, `MESA_VK_WSI_DEBUG=sw`, 25 s, 2026-12-09):

| Run | Result |
| --- | --- |
| Default | `GPU safe mode (IntelIntegrated): direct mesh draws and CPU light clustering`, after bevy_pbr's capability line `GPU clustering is supported on this device`. Window created, asset registry loaded (revision 883, 244 assets), no warning or error. |
| `TBG_ORIGINS_GPU_SAFE=off` | No `gpu_quirks` line; the capability line and the rest of the run are unchanged, so the override keeps the fast path. |

## 6. Follow-ups for the owner

- Ship this client-only change in a release (no server or wire change) and ask the player to run it
  and send the log directory (`%APPDATA%\tbg-origins\logs` or
  `~/.local/state/tbg-origins/logs`).
- Compare `TBG_ORIGINS_GPU_SAFE=on` against `off` on the affected machine to learn which path
  hangs (section 8); the profile does not change the result (Low crashed too).
- A render-thread panic exits with status 0 (section 5), so anything that checks the exit status
  reads it as a clean exit. Not changed here.

## 7. Not verified

- Windows. No Windows machine, VM rig or Windows Intel driver was available on this host
  (`/data/tbg-windows-vm` is gone), so neither the crash nor the fix was observed on Windows. The
  Windows build was not compiled here. The change adds no `#[cfg(windows)]` item (only `cfg!`
  checks), so the Windows package build compiles the same code as Linux.
- That indirect draws are the friend's cause. The session log added here is how to confirm it:
  `Caught DeviceLost error` or `Quitting the application due to ... RenderError` in `game.log`.
- Frame rate with direct draws on an Intel iGPU under Windows. On Linux the direct path was only
  checked for correctness under Xvfb, where timings are not valid.

## 8. Addendum, 2026-12-09: a Linux report, GPU clustering also disabled

- **New report (owner, 2026-12-09):** an Ubuntu 26.04.1 machine, Intel Core i5-1135G7 with an
  Intel Iris Xe (Tiger Lake GT2), 32 GiB, GNOME 50, Wayland. The 0.9.4.2 client **crashed 6 of 6
  times**, about nine seconds after entering the world, with i915 `ecode 12:1:85dffdfb`. The Low
  profile was used in the last runs (the logs show FXAA instead of TAA, render scale 0.6 instead
  of 0.85, shadow map 1024 instead of 2048) and it crashed the same way. The owner's conclusion:
  not a graphics configuration problem.
- **Corroborating local evidence:** `journalctl` on this workstation (Raptor Lake-P iGPU, Linux)
  records 12 `context reset due to GPU hang` lines for `tbg-world-client` on 2026-12-04/05. The
  full i915 hang line with an ecode was not kept by this kernel log.
- **What the ecode is:** `ecode` is the i915 engine error code from a real GPU hang, not a
  wgpu validation error. The GPU stopped making progress, the kernel reset it, and the client
  then got a lost device (which Bevy's default `RenderErrorHandler` turns into an app exit).
- **Suspects, unchanged in confidence:** GPU light clustering (it uses GPU-generated indirect
  draws and grows its cluster lists with the larger city) and the shaders of the new 0.9.4
  assets. A scan of all 559 shipped GLBs found no non-finite or absurd POSITION bounds, no index
  beyond its vertex count and no joint beyond its skin (loose script, not committed), so the
  asset data itself showed nothing.
- **The change:** `gpu_quirks` now applies to Intel integrated GPUs on every OS, not only Windows,
  and it also sets `GlobalClusterSettings::gpu_clustering` to `None` (the documented way to
  disable GPU light clustering) so the CPU clusters the lights. `TBG_ORIGINS_GPU_SAFE=on|off`
  overrides the choice.
- **Still not verified:** which of the two paths hangs, and the frame cost of the safe path.
  `TBG_ORIGINS_GPU_SAFE=on` against `off` on the affected machine, with `game.log`, is the
  experiment that answers both.
