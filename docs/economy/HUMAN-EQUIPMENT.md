# Human Equipment (ADR-0056)

The explorer wears individual pieces in fourteen slots. Each piece is one `item_instances` row with
its own owner, single location, durability, upgrade level, maker and dye. Pieces are crafted,
upgraded and repaired at two capital counters, worn from the Equipment screen, seen by every
player in view, and never destroyed by wear.

Each section is marked **implemented** (the code exists), **integrated** (the live game uses it) or
**planned**. Nothing here is deployed.

Related documents:

- Decision: [ADR-0056](../decisions/ADR-0056-human-equipment.md). Values:
  [GAME-DESIGN](../GAME-DESIGN.md#proposed--explorer-equipment-adr-0056) (all **Proposed**).
- Models: [ART-017](../assets/contracts/ART-017-human-wear.md) on the
  [ART-016](../assets/contracts/ART-016-parametric-human.md) body.
- The engineering it reuses: [Individual Equipment](EQUIPMENT.md) (ECO04),
  [Universal Crafting Core](CRAFTING.md) (ECO03), [Tupi Coins](TUPI-COINS.md).

## Slots and sets (implemented)

| Slot (ordinal) | Kinds that fit |
|---|---|
| Head 0, Chest 1, Shoulders 2, Arms 3, Hands 4, Legs 5, Feet 6 | Clothing and armour |
| Waist 7, Back 8, Backpack 9 | Belts, mantles, quivers, packs and bedrolls |
| Amulet 10, Left ring 11, Right ring 12, Utility 13 | Accessories; a `ring` fits either ring slot |

A piece may also cover more slots: the herbalist coat and the guardian vestment take the chest and
the legs. Wearing a piece returns every piece whose slots overlap to the bag.

| Set | Class | Counter | Pieces | Availability |
|---|---|---|---|---|
| Explorer | light | Ateliê do Explorador | tunic, trousers, boots, gloves, belt, backpack | available |
| Hunter | light and medium | Ateliê do Explorador | jerkin, hood, trousers, gloves, boots, pouch | available |
| Herbalist Garb | light | Ateliê do Explorador | coat, medicinal pouches, flask belt, herb backpack, charms | available |
| Ancestral Guardian Garb | light | Armaria Ancestral | vestment, mantle, headdress, bone collar, armbands, sash | headdress and armbands await metal |
| Ancestral Bone Armor | medium | Armaria Ancestral | helmet, cuirass, pauldrons, bracers, legguards, boots | available |
| Colossus Armor | heavy | Armaria Ancestral | helm, osteoderm cuirass, pauldrons, bracers, greaves, boots | available |
| War Armor | heavy | Armaria Ancestral | iron helmet, cuirass, pauldrons, gauntlets, greaves, boots | awaiting a mining source |

Accessories outside the sets: the frontier chestguard (a field find), the hunter's cloak, the bone
amulet, two rings, a leather quiver, a trail lantern, a wooden canteen, forager tools, a bone
spyglass and a camp bedroll. Items tied to systems that do not exist yet (light, water, gathering,
spotting) carry no attribute, and the interface shows none.

## Attributes (implemented)

A piece adds human **defense**, **maximum life**, **mobility** (basis points on the walking step)
and **bag slots**. Totals are clamped (defense 0–60, life +0–60, mobility −1 500…+500 bps). The
core's `outfit_totals` and `walking_step` compute them for the simulation, the client's prediction
and the Equipment screen alike, so the screen never shows a number the world does not apply.

- **On foot only.** Mounted, every blow lands on the dinosaur and only its genes and mount gear
  count.
- **Life.** Wearing or removing a life piece changes the maximum, never the current life.
- **Broken pieces** stay worn and visible and give nothing.
- **Mobility** moves in whole centimetres per tick: a light or medium outfit keeps the 11 cm step,
  a full heavy set walks at 10.

## Durability, repairs and upgrades (implemented)

- Every hit that costs the explorer life on foot wears each worn piece by one point; a defeat costs
  5 % (wild) or 10 % (another explorer) of full durability.
- Removing and wearing a piece again never restores durability. Nothing is destroyed automatically.
- Repairs and upgrades (up to +3) run at the counter that services the piece's family through the
  ECO03 transaction, charging materials and Tupi Coins. The repair generation guards live wear
  writes, as for weapons and mount gear.

| Family | Counter | Upgrade per level | Repair |
|---|---|---|---|
| cloth, leather, pack, trinket | Ateliê do Explorador | 2–3 TC and cloth, leather, rope or bone plate | 1 TC per 10 missing points and one rope or leather; trinkets free |
| ceremonial, bone, osteoderm | Armaria Ancestral | 4–8 TC and feathers, bone plate or osteoderm | 1 TC per 10 missing points and one cloth, bone plate or reinforced leather |
| metal | Armaria Ancestral | awaiting a mining source | awaiting a mining source |

## Crafting (implemented)

Wear recipes are category 7 at the two counters' **Fabricar** tab. Each makes one individual piece,
signed by its maker, into the bag. Recipes whose inputs have no source yet are listed as awaiting
one and cannot be confirmed. The outfitter's **Aprimorar** and **Reparar** tabs list the owner's
worn and bagged wearables (worn first, at most 20) with their quotes; **Equipamentos** lists them
read-only.

## Equipment screen (implemented)

Key **I** opens the screen anywhere in the world (not over a counter, the map or the creator).

- The fourteen slots in two columns around a whole-body figure of the explorer, rendered once per
  change into an image (it sleeps when drawn).
- A slot shows its piece's icon, name, rarity colour and durability, "Vazio", or the piece that
  covers it.
- The totals card shows maximum life, defense, extra bag slots and walking speed now and with the
  change under consideration (rises green, falls red), plus the unequipped base.
- Choosing a bag piece previews it on the figure, lists what would return to the bag, and offers
  **Vestir** in the slot it would take. Choosing a worn piece offers **Tirar** and, for a dyeable
  piece, the 16-colour palette.
- A set piece shows how many of its set are worn and a **Prévia do conjunto** that dresses the
  figure in the whole set (a look only; nothing is worn).
- Every action names the outfit revision; the result line reads the authority's answer.

At the outfitters, **Prévia no seu corpo** shows a recipe's product on the explorer's own body
before it is made.

## Dyes (implemented)

Sixteen shared colours (natural first) in `content/appearance/catalog.json`. A dye recolours the
texels its module masks (ART-017: the `metallicRoughness` R channel) and keeps the painted detail
elsewhere. Dyes are free, cosmetic only and stored per worn piece; a pattern byte is reserved.

## What other players see (implemented)

A public attire notice (wire 1.21) carries the entity, its attire revision and up to 14
`(slot, visual, dye, pattern)` entries, once per view entry and revision, at most eight per tick,
outside movement snapshots. Inventory, receipts, durability and values stay private. An explorer who
wears anything visible renders on the parametric body: their recipe, or their legacy look's preset.

## Rendering cost (implemented)

- One shared module mesh per piece and LOD, cached per look; one dyed material per (dye, base
  material).
- Covered body triangles are dropped once per look and coverage, not drawn under the cloth.
- Pieces switch to LOD 1 with the body; amulets and utility pieces are not drawn on a far body.
- Rings have no mesh. No mesh, texture or model ever crosses the WebSocket, and the server does no
  visual work.

## Limitations

- War Armor, the guardian headdress and armbands, and metal repairs wait for mining.
- Wearing and removing happen anywhere on foot; there is no wardrobe in the bank yet (planned).
- Patterns, symbols and leather variants beyond dyes are reserved on the wire, not built.
- The player market does not list wearables yet (planned with ECO04's market).
