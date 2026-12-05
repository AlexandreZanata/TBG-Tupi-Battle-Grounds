# Onboarding a new explorer

Implemented by [ADR-0035](../decisions/ADR-0035-genetic-core-and-mount-identity.md). A new account chooses its explorer once, before it can enter the world. Since [ADR-0047](../decisions/ADR-0047-living-identity.md) the explorer is made in the character creator instead of picked from three fixed humans.

## States

`required` → (the player creates a human, chooses a starter dinosaur and a starter weapon, then confirms) → `completed`.

- **Required.** The session is valid (`check_session` answers 204), but the world refuses the game socket.
- **Completed.** The account enters normally. The receipt can be read again at any time.
- **Pre-existing characters** count as `completed` (version 0) and keep what they had.

## Account API (`POST /account/api`)

| Action | Body | Answer |
| --- | --- | --- |
| `onboarding` | `session`, optional `character` | `{"state":"required"\|"completed","character":"…","receipt":…,"identity":…,"identity_setup":…}` |
| `onboard` | `session`, optional `character`, `appearance`, `mount`, `weapon`, optional `identity` | the same shape, always `completed` |
| `identity` | `session`, optional `character`, `identity` | the same shape, always `completed` (ADR-0047) |

`identity` is the ADR-0047 recipe: 48 bytes as 96 lowercase hex digits, validated against the appearance catalog (malformed → 400, refused by the catalog → 401). `appearance` still names a legacy roster human: the creator preset's `legacy_appearance`, or `human_base` for presets without one. The launcher builds both keys in one function (`launcher/onboarding/creator/request.rs`). Replies carry `identity` (`{"recipe":"<hex>","revision":n}` or null) and `identity_setup` (`required`, `available` or `done`).

The server resolves the character from the session. A given `character` must match it. This way a session saved by an older launcher can still complete onboarding without signing in again.

The receipt holds:

- `instance`, the registry number;
- `mount`, `weapon` and `appearance`;
- `genes` (vitality, strength, resistance, agility);
- `quality_bps`, `rarity` and `level`;
- `max_hp`, `damage`, `defense` and `step_cm`.

It never contains the seed.

`onboard` runs as one transaction: permanent human, starter dinosaur with server-drawn genes and its saddle, starter weapon as the only carried and entitled weapon, then the receipt. Repeating the request returns the stored receipt and ignores new choices, so a lost reply, a retry, a reconnect or a reopened screen can never reroll.

## Identity (ADR-0047)

`identity` is the explorer's permanent custom look: a 48-byte `CharacterAppearance` recipe sent as exactly 96 lowercase hex digits. A text of any other shape answers 400; a recipe the shipped appearance catalog (`content/appearance/catalog.json`) refuses answers 401, like an unknown starter.

Every onboarding-shaped answer adds:

- `identity`: `{"recipe":"<96 hex>","revision":1}` once a look is recorded, else `null`;
- `identity_setup`: `required` while onboarding is required (the look comes with `onboard`), `available` for an onboarded explorer without a look (one first customization), `done` once a look is recorded.

- **New explorer.** `onboard` with `identity` records the look in the onboarding transaction, `origin = onboarding`, revision 1. An older launcher may omit it; the explorer then keeps its legacy human and its setup reads `available`. A retry returns the stored look and ignores a new one.
- **Existing explorer.** `identity` records the look once, `origin = first_customization`, and writes nothing else: kit, genes, dinosaurs, inventory, experience, coins and the account stay as they are. It is refused (401) while onboarding is required. A retry, or a second request with another look, returns the stored look.
- **Afterwards.** The look is permanent. The legacy `appearance` action answers 401 and the in-game `SelectAppearance` answers `RuleRejected`. Sign-in answers (`login`, `key_login`) carry `custom_look: true`, and the account portal shows the custom look instead of the preset picker.
- **In the world.** A customized explorer's rows show appearance ordinal 3, and each client receives the recipe once per entity and revision in an appearance notice (wire 1.20, C006-I08). A look recorded while the explorer is online shows from its next admission.

## Choices

- **Human.** Made in the character creator from one of the catalog presets (`content/appearance/catalog.json`). The legacy humans `human_base`, `frontier_soldier` and `relic_scout` are presets too, and the look picked at sign-up selects the matching starting preset.
  - Body and face are permanent. The catalog's `permanence.groomable` features (hairstyle, hair color, beard, brows, face paint) may later change at a barber; nothing changes them yet. Future clothing, armor and cosmetics will layer on top.
  - Looks have no combat differences (C011-I07).
- **Starter dinosaur.** Every enabled entry in `content/onboarding/onboarding.json` (version 2, ADR-0049): `starter-mount` (Raptor), `parasaurolophus` and `triceratops`, each with its own Young / Adult / Alpha forms.
  - A new entry appears in the launcher automatically; the stage shows the explorer riding it.
  - The genes are drawn only after confirmation, so there is nothing to browse and reroll.
- **Starter weapon.** Every enabled weapon in the same file: Arco de Explorador (`arco-explorador`, ordinal 6), Besta de Aprendiz (`besta-aprendiz`, 7) and Bacamarte de Aprendiz (`bacamarte-aprendiz`, 8). Any dinosaur goes with any weapon.
- **Kit.** The saddle the chosen species names (`raptor_saddle`, `parasaurolophus_saddle`, `triceratops_saddle`, recorded on the dinosaur) and the default 30-slot bag. No money or resources are granted.

## Adding a starter

Add `{"mount":"<coat key>","saddle":"<item>","enabled":true}` or `{"weapon":"<arsenal key>","enabled":true}` to `content/onboarding/onboarding.json`, then refresh the catalog. Validation requires the coat to be the starter line or a Casa da Montaria entry, the saddle to be a valid item and the weapon to be in the arsenal. The launcher also needs the species' model in `game::starter_steed` and card text in `launcher/onboarding/text.rs`.

## One explorer per account

One character per account is unchanged (`preview_accounts.character_id`). There is no delete-and-recreate path, so a new starter kit cannot be farmed for rare genes.

## Launcher

The launcher asks `onboarding` after every sign-in and before entering with a saved session. `required` opens five pages:

1. Character creator. Its tabs are Corpo/Body, Rosto/Face, Cabelo/Hair, Pele/Skin, Identidade/Identity and Confirmação/Confirm; the primary button walks them in order and Back steps back one tab, leaving for the main menu from the first.
   - **Body:** body frame chips and the 13 body sliders. Height reads in metres (1.50 m + 5 mm per step).
   - **Face:** 12 face shapes, eye color swatches and the 18 face sliders. The face sliders are offsets from the shape and read as signed numbers around 0.
   - **Hair:** 24 hairstyles, 12 hair color swatches, 12 beards (the first is none) and 8 brows. No style depends on the frame.
   - **Skin:** 16 skin tone swatches, freckles and wrinkles sliders, and 13 scars (the first is none).
   - **Identity:** the 6 presets, 17 face paints and 13 tattoos (the first of each is none), Aleatório/Randomize and Restaurar/Restore (back to the current preset).
   - **Confirm:** a summary and the permanence notice built from the catalog lists.
   - Sliders take a click or drag on the track, − and + buttons, and Left/Right (Shift for steps of 10) once the track has focus.
   - The portrait wears the draft. Dragging on its side of the window turns it and the wheel zooms. Buttons above the footer show the front, side or back, frame the face or the full body, and Comparar/Compare swaps the portrait between the draft and a snapshot taken at the first press.
   - Every edit is checked against the catalog limits, so the draft is always a valid recipe.
2. Starter dinosaur, built generically from the catalog.
3. Starter weapon.
4. Confirmation; the button is disabled while the request is in flight, and retrying is safe.
5. Receipt, showing the registry number, gene bars, quality, rarity colour, level and effective stats.

`completed` continues to Play.

The launcher keeps the `identity` and `identity_setup` of the latest `onboarding`, `onboard` or `identity` reply:

- **One-time customization.** While `identity_setup` is `available`, the account page shows a "Personalizar explorador / Customize explorer" card. It opens the same creator, titled "Personalize seu explorador", starting from the preset of the explorer's current legacy look. Back from its first tab returns to the account page. Its last tab sends `{"action":"identity","session":…,"character"?:…,"identity":"<96 hex>"}`. Success returns to the account page with the saved notice, and the card disappears (`done`). A 401 shows the refused notice.
- **Recorded look.** With a stored recipe, the main menu, settings and account pages show it on the portrait instead of the roster human, and the receipt page shows the stored look. The launcher keeps a copy beside the session token (`credential.identity`: revision and hex), so a saved session shows it at startup. Each reply rewrites or removes the copy, and signing out, an expired session, a new sign-in or an imported token forgets it.

