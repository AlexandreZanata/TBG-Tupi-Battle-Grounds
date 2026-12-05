# Onboarding a new explorer

Implemented by [ADR-0035](../decisions/ADR-0035-genetic-core-and-mount-identity.md). A new account chooses its explorer once, before it can enter the world.

## States

`required` → (the player chooses a human, a starter dinosaur and a starter weapon, then confirms) → `completed`.

- **Required.** The session is valid (`check_session` answers 204), but the world refuses the game socket.
- **Completed.** The account enters normally. The receipt can be read again at any time.
- **Pre-existing characters** count as `completed` (version 0) and keep what they had.

## Account API (`POST /account/api`)

| Action | Body | Answer |
| --- | --- | --- |
| `onboarding` | `session`, optional `character` | `{"state":"required"\|"completed","character":"…","receipt":…,"identity":…,"identity_setup":…}` |
| `onboard` | `session`, optional `character`, `appearance`, `mount`, `weapon`, optional `identity` | the same shape, always `completed` |
| `identity` | `session`, optional `character`, `identity` | the same shape, always `completed` (ADR-0044) |

The server resolves the character from the session. A given `character` must match it. This way a session saved by an older launcher can still complete onboarding without signing in again.

The receipt holds:

- `instance`, the registry number;
- `mount`, `weapon` and `appearance`;
- `genes` (vitality, strength, resistance, agility);
- `quality_bps`, `rarity` and `level`;
- `max_hp`, `damage`, `defense` and `step_cm`.

It never contains the seed.

`onboard` runs as one transaction: permanent human, starter dinosaur with server-drawn genes and its saddle, starter weapon as the only carried and entitled weapon, then the receipt. Repeating the request returns the stored receipt and ignores new choices, so a lost reply, a retry, a reconnect or a reopened screen can never reroll.

## Identity (ADR-0044)

`identity` is the explorer's permanent custom look: a 48-byte `CharacterAppearance` recipe sent as exactly 96 lowercase hex digits. A text of any other shape answers 400; a recipe the shipped appearance catalog (`content/appearance/catalog.json`) refuses answers 401, like an unknown starter.

Every onboarding-shaped answer adds:

- `identity`: `{"recipe":"<96 hex>","revision":1}` once a look is recorded, else `null`;
- `identity_setup`: `required` while onboarding is required (the look comes with `onboard`), `available` for an onboarded explorer without a look (one first customization), `done` once a look is recorded.

- **New explorer.** `onboard` with `identity` records the look in the onboarding transaction, `origin = onboarding`, revision 1. An older launcher may omit it; the explorer then keeps its legacy human and its setup reads `available`. A retry returns the stored look and ignores a new one.
- **Existing explorer.** `identity` records the look once, `origin = first_customization`, and writes nothing else: kit, genes, dinosaurs, inventory, experience, coins and the account stay as they are. It is refused (401) while onboarding is required. A retry, or a second request with another look, returns the stored look.
- **Afterwards.** The look is permanent. The legacy `appearance` action answers 401 and the in-game `SelectAppearance` answers `RuleRejected`. Sign-in answers (`login`, `key_login`) carry `custom_look: true`, and the account portal shows the custom look instead of the preset picker.
- **In the world.** A customized explorer's rows show appearance ordinal 3, and each client receives the recipe once per entity and revision in an appearance notice (wire 1.20, C006-I08). A look recorded while the explorer is online shows from its next admission.

## Choices

- **Human.** `human_base` (Explorador), `frontier_soldier` (Soldado), `relic_scout` (Aventureira).
  - The choice is permanent: later appearance requests are refused. Future clothing, armor and cosmetics will layer on top of it.
  - The three humans have no combat differences.
- **Starter dinosaur.** Every enabled entry in `content/onboarding/onboarding.json`; today only `starter-mount` (the Raptor).
  - A new entry appears in the launcher automatically.
  - The genes are drawn only after confirmation, so there is nothing to browse and reroll.
- **Starter weapon.** Every enabled weapon in the same file; today the Arco de Explorador (`arco-explorador`, catalog ordinal 6, reusing the Ipê warbow model).
- **Kit.** The starter saddle (`raptor_saddle`, recorded on the dinosaur) and the default 30-slot bag. No money or resources are granted.

## Adding a starter

Add `{"mount":"<coat key>","enabled":true}` or `{"weapon":"<arsenal key>","enabled":true}` to `content/onboarding/onboarding.json`, then refresh the catalog. Validation requires the coat to be the starter line or a Casa da Montaria entry, and the weapon to be in the arsenal.

## One explorer per account

One character per account is unchanged (`preview_accounts.character_id`). There is no delete-and-recreate path, so a new starter kit cannot be farmed for rare genes.

## Launcher

The launcher asks `onboarding` after every sign-in and before entering with a saved session. `required` opens five pages:

1. Explorer, with the signup portraits and a note that the choice is permanent.
2. Starter dinosaur, built generically from the catalog.
3. Starter weapon.
4. Confirmation; the button is disabled while the request is in flight, and retrying is safe.
5. Receipt, showing the registry number, gene bars, quality, rarity colour, level and effective stats.

`completed` continues to Play.

