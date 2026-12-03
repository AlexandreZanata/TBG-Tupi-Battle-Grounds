# Author mount customization content

The preview uses the existing stable mount keys. Each character's stored skin,
saddle finish and equipment selections belong to a single mount key. The
collection of unlocked cosmetics belongs to the character. Mount experience,
ownership and the starter-on-login policy are independent of this state.

## Add a saddle

Add a unique non-stackable `MountGear` item to
[the backend item catalog](../../content/backend/items/items.json).
Its existing inventory instance retains ownership, durability and bind policy
when it moves between the bag and a mount. A swap uses the slot released by
the incoming item.

Add the logical saddle and its item key to the customization catalog in
[the starter-mount definition](../../content/mounts/starter-mount.json).
Assign a new ordinal, use the stem of a published `ui/field-kit` icon,
and add the localized name and optional Portuguese description. Declare
compatible species and rigs, and list the
supported forms and required sockets. Register each form's GLB through
[ART-007](../assets/contracts/ART-007-sockets-and-mounting.md) and
[ART-008](../assets/contracts/ART-008-modular-equipment.md).
Each exact form can point to its own fitted model, and each fit can set a
small seat adjustment in millimeters. The Asset Registry checks the model
against the target rig, the attachment socket and the declared saddle
sockets. Author one logical equipment definition across compatible forms.
The installed saddle stays with its mount when the client uses a form's
default saddle as a visual fallback.

The preview checks authored requirements against stored character level.
The demonstration definitions require level one. Equipment attributes in
the existing item data carry forward for future balanced gameplay rules.
The Preview applies the authored cosmetic presentation. It keeps character
level at one with the current progression rules. Requirements above one
need a separate progression rule before they become obtainable in play.
Use the existing item economy fields and recipe records for prices, binding,
durability and acquisition data.

## Add a skin or saddle finish

Declare a skin with a stable key, an unused ordinal, compatible species
and a cosmetic material profile. Give out its matching stackable
token item through an existing item source. The inventory consumes one
available token in the same transaction that records the permanent unlock.
Equipping an unlocked skin or saddle finish is free. An exact form can
reuse the albedo of a compatible registered rig through `material_sources`.
The client retains the source's baked mip chain and keeps normal, roughness
and metallic maps from the active model. Geometry variants and skinned
attachment meshes remain authoring metadata in this phase.

The demonstration uses Ember skin tokens from the Outpost capybara pen and
Toxodon, Moss tokens from other capybaras, and Sun saddle-finish tokens from
Toxodon. Raptor saddles drop from capybaras, reinforced and Carnotaurus saddles
from Ancestral Toxodon, and Ankylosaurus saddles from the Highland Alpha.
These are proposed loot placements. See
[loot tables](../../content/backend/loot_tables/loot_tables.json) for the
conditional odds. A table's optional `bonus` entries roll independently
after its existing rewards and still use the authored outer Ground Loot
gate and the normal atomic pickup.

Every new item and source must be registered in the backend content bundle.
Update byte lengths and digests in [the manifest](../../content/backend/manifest.json)
and refresh published item definitions with the normal migration command.
The existing catalog IDs also allow future shops, events and recipes to
grant these items through the same inventory once their corresponding
systems are connected to the preview.

## Storage update

Backend schema 1011 adds sparse mount customization, equipped-slot and
skin entitlement rows. Existing mounts begin with their normal appearance
at revision one. No experience or inventory backfill is required.
Before upgrading a Preview instance, back up PostgreSQL and exercise the
upgrade on a copy. Run the existing `tbg-world-server migrate` workflow
with the packaged revision 13 catalogs and migration 1011, then start the
matching 1.13 server and client. Confirm stable browse and one equipment
swap on the upgraded copy first. Stable customization can remain empty
for older characters until the first mutation.

The runtime shares the canonical inventory lock with Ground Loot and
farmer barter. Every durable mutation uses the existing operation receipt
window and the expected mount revision.
