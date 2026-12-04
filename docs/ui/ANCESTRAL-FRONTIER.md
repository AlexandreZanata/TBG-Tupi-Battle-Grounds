# Ancestral Frontier UI

The owner-supplied *Configurações Gráficas na Fronteira Préhistórica.png*
establishes the desktop art direction. Its dark forest, aged bronze frames,
serif titles, equipped-weapon art and quiet secondary information inform
the native interface. The client composes those elements from Bevy nodes and
shipped game assets. The map reads the region catalog and world geometry.
Character portraits, health, experience, inventory, prices and weapon data
follow the existing game state.

## Visual system

The shared [Bevy tokens](../../crates/tbg-world-client/src/frontier_ui.rs)
are used in the native entry screens, settings and field UI. At the reference
scale, modal titles are 30 px, body text is 15 px, panel corners are 12 px,
and controls and cards use a 6 px radius. Use Liberation Serif Bold for major
headings and Liberation Sans for descriptions, commands and numeric values.
Both fonts ship with the same SIL Open Font License notice.

- Use `#0B120F` for recessed controls and `#141E19` for primary panels.
  Use `#1C2821` for cards, `#26332A` for raised controls, and `#39463A`
  for secondary lines.
- Use `#897044` for panel frames, `#D8AD62` for selected borders and
  `#F4CA7B` for primary actions and active labels.
- Use `#F1E8D6` for main text, `#B5BCAF` for supporting copy and
  `#9BA99D` for secondary metadata. Pair state colors with text, an icon,
  or a distinct border to convey selection, danger and availability.
- Keep health red for the explorer and neutral creatures, mounted health
  green, and experience amber. Captions show signed or current and maximum
  values as appropriate. Combat and recovery messages remain textual.
- Use an identifiable header, content inset and visible close action for
  player-controlled overlays. Tall interfaces use an internal scroll area.
  Real equipment assets, the shared atlas symbols and the live preview
  provide visual context at the point of use.
- Put actual merchandise on white tiles with an aged bronze border. Set
  compact rows apart from the larger preview of the selected item. Preserve
  the wide silhouette of weapon profiles, and keep names, prices and
  quantities on the surrounding dark surface. Use the same treatment for
  offers, barter inputs and results, recipe ingredients and bank transfers.

## Native scope

- **Settings** presents General, Audio, Graphics and Controls on a sidebar.
  Its Graphics cards expose the existing four presets alongside the
  passage-effects preference. Section changes stay in the menu
  session while preference changes use existing storage.
- **In-world panels** apply the field palette to city services, the satchel,
  quick slots and their equipment information, inventories and mount and
  explorer sheets. Transactions stay on the existing confirmation paths.
- **Field HUD** uses separate vitals cards, equipment art from the game and
  an atlas rendered from the same region as the navigation controls.
- **Native entry** applies the same palette and title font to the home,
  account and explorer setup screens. Existing authentication and
  first-entry sequences continue to use the same client and server paths.

The desktop milestone covers the native Bevy game. The visual correspondence
matrix records evidence for Linux and Windows and carries forward the
owner's browser-game deferral. [Desktop contract](DESKTOP-UI-CONTRACT.md)
