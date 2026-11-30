# AF07 — Sockets, mounts and equipment

## Dependencies

AF05, AF06 and AF01.

## Objective

Put a rider on the raptor with a saddle and a weapon, through modular equipment and standard sockets.

## Contracts

ART-007 and ART-008.

## Affected files

`tools/assets/generators/equipment/`, `asset_source/equipment/`, `assets/equipment/`, the family templates and `crates/tbg-world-client/src/assets/`.

## Work order

1. Add the family sockets to both templates from anatomy landmarks.
2. Build one saddle, one weapon, one head accessory and one simple armor.
3. Call the compatibility check when attaching, and add detach and replace.
4. Prove how a skinned item binds to the wearer's joints on the pinned engine before accepting that mode.
5. Compose rider and mount through `socket_seat` and `socket_rider` and play mounted clips.
6. Exercise a LOD change with attachments in place.

## Tests and scoped verification

Run `python3 tools/assets/cli.py build <id>`, `validate <id>` and `preview <id>` for each affected asset, then the factory unit tests. Inspect the real renders. Capture the asset in the Asset Lab with `--capture` and `--report`. Run the client contract tests under the Cargo lock. Capture the mounted rider in the Asset Lab.

## Acceptance

A human rides the raptor with saddle and weapon through movement and attack clips with no misplacement or severe deformation.

## Evidence

`docs/assets/evidence/AF07-EQUIPMENT.md`.

## Limitations

C011 keeps the preview character always mounted. Mount and dismount stay presentation-only.

## Next phase

AF08.
