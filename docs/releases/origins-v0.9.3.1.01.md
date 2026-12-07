# TBG Origins 0.9.3.1.01 — Unified Adaptive HUD & Performance Hotfix

Hotfix focused on the permanent HUD redesign across **3rd-Person (`TP-1 · Brasão Imperial`)** and **1st-Person (`FP-3 · Cabine do Cavaleiro — Centro Livre`)**, integrating every action bar button cleanly with zero `BoxShadow` overhead and adding 5-part hotfix version parsing across updater and release tooling.

## Highlights

- **Unified TP-1 & FP-3 Perspective-Adaptive HUD:**
  - **3rd-Person (`TP-1 · Brasão Imperial`):** Clean top-left utility strip (`[J]` Roster · `[H]` Help · `[O]` Settings · `TC` purse · online count), stacked Mount + Explorer identity cards (server-colored justice badge, dynamic stamina bar, live XP), centered Target Plate with emblem + live distance (`m`) + Elite crown, circular shader minimap radar (`shaders/radar_circle.wesl`), bottom-left compact `AUTO FARM` switch pod, bottom-right Scoped Chat (`Local | Clã | Grupo`), and bottom-center Imperial Medallion Hotbar.
  - **1st-Person (`FP-3 · Cabine do Cavaleiro`):** Switches automatically via `[V]` / Settings — compacts the top-left into a sleek corner unit card, splits bottom slots cleanly to bottom-left (`[Q]` Claw, `[1]`/`[2]` Weapons, `[E]` Mount Strike + Auto-Farm) and bottom-right (`[5]`/`[6]`/`[7]` Healing Remedies, `[B]` Satchel + Chat), keeping lower center 100% clear for the crossbow and mount head, with a 3-point hunter reticle.
- **Full Functional Wiring (`100%` Real State):**
  - `[Q]`, `[1]`, `[2]`: Arm dinosaur claw or belt weapons with live durability bars and reload status.
  - `[E]`: Interactive Mount Melee Strike hotkey/button wired directly to combat dispatch.
  - `[F]` Mount Crest Medallion: Clickable or hotkey mount/dismount toggle.
  - `[5]`, `[6]`, `[7]` Remedy Slots: Bound dynamically to server inventory healing consumables (`healing_herb`, `healing_salve`, `mount_healing_balm`, `mount_restorative_tonic`) with real stack counts, in-place cooldown timers, and click or digit key activation.
  - `[B]` Satchel & `[F6]` Auto-Farm: Open/close the 5-column Satchel drawer centered above the bar; expand nearby target species cards upward on click or `[F6]` while staying compact at rest.
- **UI Frame-Time Optimization:**
  - Removed all `BoxShadow` blur passes from gameplay HUD cards, flattened action bar containers, and eliminated always-visible weapon detail cards (cutting UI fragment overdraw and layout updates for higher minimum FPS across integrated and discrete GPUs).
- **Hotfix Release Tooling (`0.9.3.1.01`):**
  - Added 3-to-5 segment version support (`0.9.3.1.01`) across `tbg-origins-updater`, GitHub Release/Smoke/Promote workflows, Linux packaging, landing manifest/version scripts, and VPS `release-pull`. *(Note: clients upgrading from `0.9.3.1` should install `0.9.3.1.01` from [tupibg.com](https://tupibg.com/) once so future `.01` hotfixes auto-update directly.)*

World protocol remains on **1.32**, catalog revision **29**, and database migrations **1020** (full drop-in compatibility with existing `0.9.3.1` servers).
