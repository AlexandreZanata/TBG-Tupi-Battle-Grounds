# Public player identity

This branch combines the approved illustrated launcher and Ancestral
Frontier UI with the public identity changes. New native and portal
registrations ask for a display name and a player ID. The editable
suggestion follows the name until the player changes the ID. The native
launcher exposes the authenticated **Public profile** screen for existing
accounts and later edits. Multiplayer shows the public name in the existing
player nameplate and uses a localized default label for unidentified players.

The display name accepts 2–32 characters, preserves accented letters, and
strips excess whitespace. The canonical player ID uses 3–24 ASCII letters,
digits, underscores or hyphens and starts with a letter or digit. IDs compare
case-insensitively. The database arbitrates simultaneous claims in the same
namespace for both registration methods. Email registration reserves the ID
until the pending confirmation expires, and confirmation transfers the
reservation to the character in the same transaction. An authenticated
update targets only the character associated with its session. A revision
orders updates when a player changes their profile while connected.

The account API accepts the earlier registration payloads. Existing players
can create a public profile without replacing their account or session.
The new gameplay metadata is scoped to visible player lifetimes. Clients opt
in on the WebSocket connection, so existing binaries continue to receive
the existing gameplay frames. The player's own nameplate and the existing
nearby player nameplates use the public name. No email address, session
credential, or private account identifier is sent to other players.

Server migration 0012 adds the public identity registry (0011 is the ADR-0047
character appearance). Run the normal Origins database migration before rolling
out account changes. The branch contains no production deployment.

## Integration with Origins 0.9.1

This front was written against wire 1.19. On the consolidated 0.9.1 main it
ships as wire 1.25: the opt-in identity frame is server opcode 0x97 (0x93 is the
appearance notice, 0x94 the delta snapshot, 0x95/0x96 the ranch frames), and the
canonical frames are `tests/fixtures/v1_25.hex` with a new `player_identities`
section checked by `player_identity_wire_contract.rs`. The public name rides in
the session look book beside the ADR-0047 custom look (`Look::public`), and the
resident, admission and cutover image keep it as `public_identity`, apart from
the custom look's `identity`/`custom_look` fields.

## Linux validation

- The native Origins server and client binaries built separately using
  the offline cache under the shared validation lock.
- The launcher rendered at 1280 × 720 and 1920 × 1080. At Full HD, the
  sign-in and registration panels used the Frontier palette and heading
  font, and entering `joao da mata` in registration suggested `joao-da-mata`.
- The disposable PostgreSQL 19 fixture exercised email ID reservation,
  promotion on confirmation, expiration cleanup and reuse after an update.
  The running account API rejected a case-insensitive collision with HTTP
  409, accepted a different ID on retry, and let an older account add a
  profile. A session targeting a different character was denied.
- Two authenticated Vulkan clients completed onboarding and joined the
  same region. The native view showed `João da Mata` and `Iara do Vale`
  above the two mounted players. Updating Iara's name to `Iara da Serra`
  refreshed the plate on João's connected client without reconnecting.
- The focused Rust tests `public_name_and_id_are_separate_and_canonical`
  and `identities_round_trip_even_at_the_view_limit` passed.
- `rustfmt --check` on the changed Rust files, `node --check` on the portal
  script and `git diff --check` passed.

## Deferred validation

Native Windows visual correspondence remains pending. Browser gameplay
validation is deferred under the desktop milestone.
The dedicated `email_and_key_registration_share_one_public_id_namespace`
Cargo test was deferred because the shared validation lock was busy. The
isolated PostgreSQL and running HTTP checks above completed successfully.
