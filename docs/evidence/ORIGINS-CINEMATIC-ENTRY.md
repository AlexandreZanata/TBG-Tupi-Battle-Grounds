# TBG Origins cinematic entry

The entry scene uses one registered roster model, the same idle clip as the world, a dedicated perspective camera and a transparent image sized to the explorer's part of the window. The launcher composites it over the frontier landscape. The native client starts gameplay in its own process. The browser releases the portrait frame before starting the game canvas.

The navigation keeps the game's native account and updater flows. The browser retains the account portal, session file and offline practice. Technical connection details live in settings. The portrait uses the selected registration preview or the last confirmed explorer. The interface reads the package release version and displays an unverified server state until a connection is known.

## Artwork

- [Editable identity and raster exports](../../asset_source/branding/README.md)
- [Original landscape, native master size and smaller export](../../asset_source/ui/main_menu/README.md)
- [Anatomy, morphs, production files and matched studio angles](CINEMATIC-HUMAN-FACES.md)
- [Original skin detail source](../../asset_source/characters/skin_detail.md)
- [Human anatomy source attribution](../../THIRD_PARTY_NOTICES.md)

## Capture conditions

The previous launcher came from the installed 0.7.0 package at `1f9c38d`. The new launcher was developed on `f6ec0215`. The supplied attachment described the composition in writing. It contained no reference image.

## Scoped checks

- `cargo fmt -p tbg-world-client -- --check` and `git diff --check` passed.
- `cargo test --locked --offline --release -p tbg-world-client --lib launcher::` passed all six launcher tests. The tests covered native account routing, signup, bounded Unicode editing and preservation of an existing session on invalid import.
- A Chromium run exercised English and Brazilian Portuguese, settings and session-file navigation. The shell fit 1280 × 720, 1920 × 1080, 2560 × 1440, 3840 × 2160 and 2560 × 1080. A compiled Trunk build rendered the explorer on WebGL2, switched into offline raptor practice and removed the menu iframe. The browser retained one compiled module and allocated the parent WASM instance on entering gameplay.
- On Linux, the Windows smoke matcher recognized five menu/account/update captions at 1280 × 720 and 1024 × 576. The Windows icon resource compiled with seven resolutions. Native Windows rendering, the Windows executable icon and launcher-to-game handoff still need a Windows host.

## Linux and browser captures

[Previous Linux menu](media/origins-cinematic-menu/menu-before.jpg) · [New Linux menu](media/origins-cinematic-menu/menu-linux.jpg) · [Ten-second Linux video](media/origins-cinematic-menu/menu-demo.mp4) · [Chromium WebGL2 menu](media/origins-cinematic-menu/browser-menu.jpg) · [Online gameplay with the Adventurer](media/origins-cinematic-menu/gameplay.jpg)

The Linux video shows the 1280 × 720 release executable using the Explorer, navigating to settings with the keyboard, returning home and switching languages with the mouse. The Linux window was also resized to 1920 × 1080, 2560 × 1440, 2560 × 1080 and 3840 × 2160 on an isolated X11 display. The renderer selected the NVIDIA GeForce RTX 4060 Laptop GPU and Vulkan.

A five-second menu sample at 1280 × 720 used the Mesa Vulkan overlay on the isolated X11 display, with video recording stopped. The 215 presented-frame intervals totaled 5.064 s, giving **42.45 FPS on average and 29.86 ms p95**.

A disposable account on a loopback server signed in with its account key, retained the Adventurer appearance and entered the authoritative world. The launcher process exited with code 0. A separate five-second gameplay sample at 1280 × 720 with VSync off recorded 190 frames in 5.04 s, 37.73 FPS on average and p95 frame time of 32.32 ms. This final capture uses the corrected mounted clips (Adventurer GLB SHA-256 prefix 9840a660).

The browser screenshot used Chromium, WebGL2 and SwiftShader in the debug Trunk build. It loaded the Explorer GLB and matching mip chain. Two rendered frames showed the moving character. During 35 animation-frame callback intervals on this software renderer, the browser averaged 3.9 Hz with a p95 interval of 283.4 ms. Hardware browser performance and Windows visual comparison remain open.
