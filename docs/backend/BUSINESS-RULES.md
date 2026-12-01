# TBG Origins — Backend Business Rules (`BE00–BE23`)

Rules that `crates/tbg-world-backend` enforces on the server side. Clients
would never compute balances, drops, stats, cooldowns, craft outcomes, quest
progress or ownership. All state is in memory and no network path reaches it
yet ([STATUS](STATUS.md)); values come from the code or from
`content/backend/` and stay **Proposed** until measured in play.

## 1. Accounts, Sessions & Roles (`BE014`, `C010`, `C023`)

- Passwords are Argon2id PHC hashes (`m = 19456 KiB, t = 2, p = 1`), never
  stored or logged in plaintext. `AccountService` exposes a `prepare_*` /
  `commit_*` split executed off the engine lock by `auth_pool::Argon2Pool` on
  Tokio's blocking pool under a bounded semaphore (default 4 concurrent jobs;
  [SECURITY](SECURITY.md)).
- Roles: `Player`, `Moderator`, `Admin`. Admin HTTP operators are Moderators
  or Admins; currency grants and content changes are Admin-only.
- After the per-client rate limit, login verifies the password (against a
  dummy hash for unknown usernames), then the per-account failure lock, then
  suspension. A suspended account cannot
  log in or refresh; suspension revokes all sessions and advances the session
  generation. Economic engine methods take a `CharacterId` and do not check
  suspension themselves: a dispatcher must call `authorize_character_command`
  first.
- At most 4 characters per account (`AuthConfig::max_characters_per_account`);
  each character belongs to one account; display names are 3..=24 bytes.
- **Session replacement**: every login advances the account's
  `session_generation` and revokes all earlier sessions, so a command stamped
  with an older generation fails with `SessionSuperseded`.
- Limits: 10 login attempts per client key and 10 failed logins per account
  per 60 s; 5 registrations per client key per 60 s; 3 recoveries per account
  per 60 s; 5 session records per account; access tokens live 8 h, refresh
  chains 30 days, recovery tokens 15 min.

## 2. Progression & Mounts (`C011`)

- XP, level, region, position, respawn region, current HP and owned mounts
  are held in `CharacterProfile` in memory; nothing persists them yet.
- Levels and base stats come from `content/backend/progression/levels.json`
  (levels 1–20 in the current bundle); the level is the highest row whose
  `min_xp` the character has reached.
- A new character owns the first mount species in the bundle
  (`raptor_forest`). Other species unlock at their `unlock_level`; the active
  mount can be switched among owned mounts. XP granted while a mount is active
  also counts as mount XP, and its Evolution stage is the highest index of
  `evolution_xp_thresholds` it has reached.

## 3. Items, Inventory, Storage & Equipment (`BE001`–`BE004`)

- **Eight categories**: `Resource`, `Consumable`, `Equipment`, `Weapon`,
  `MountGear`, `QuestItem`, `CurrencyItem`, `RareCollectible`.
- **Two representations**:
  - *Stackable* (`stackable = true`, `max_stack >= 1`): `(item_id, quantity)`
    in inventory, storage or pending-box slots.
  - *Unique* (`stackable = false`, `max_stack = 1`): an `ItemInstance` with a
    random `ItemInstanceId`, durability, upgrade level, a `bound` flag driven
    by `ItemDef::bind_policy` (`None`, `BindOnPickup` at mint, `BindOnEquip`
    when equipped; bound items are refused in trade, market and mail) and one
    `ItemLocation` (`Inventory`, `Equipment`, `Storage`, `TradeEscrow`,
    `MarketEscrow`, `MailEscrow`, `PendingReward`, `Destroyed`). `Weapon`,
    `Equipment` and `MountGear` items must be unique with an `equip_slot` and
    durability.
- **Inventory**: `default_inventory_slots = 30`, expandable to
  `max_inventory_slots = 60`. Operations: add, remove, move, split, merge,
  destroy, reserve, release and consume a reserved stack.
- **Personal storage**: `default_storage_slots = 60`; stack and instance
  deposit and withdraw check room before moving anything. The engine has no
  storage method; callers use `PersonalStorage` directly.
- **Pending reward box**: `max_pending_rewards = 20` entries per character.
  Rewards that do not fit the inventory go there; if the box would overflow,
  the whole reward is refused and nothing changes.
- **Equipment**: ten slots — `Weapon`, `Head`, `Chest`, `Legs`, `Hands`,
  `Feet`, `Accessory1`, `Accessory2`, `MountSaddle`, `MountArmor`
  (accessories fit either accessory slot). Equip checks slot and level and
  swaps a displaced item back into the inventory; unequip needs a free slot.
- **Derived stats**: base stats of the character's level plus each equipped
  item with durability above 0. Each upgrade level adds 10% (rounded up) of a
  positive attack, defense or HP bonus; speed bonuses are not scaled. Broken
  items (`durability == 0`) add nothing until repaired.
- **Repair**: costs `ceil(missing_durability / 10)` tokens (at least 1 when
  damaged), burned; items in escrow cannot be repaired.

## 4. Wallet, Ledger & Escrow (`BE005`, `BE010`, `BE012`, `C016`)

- One currency, `reward_token`, in checked `i64`. Each character wallet has
  `available` and `reserved`; both stay `>= 0`.
- Every mint, burn, transfer, fee and mail escrow posts a balanced
  double-entry transaction ([ECONOMY-INVARIANTS](ECONOMY-INVARIANTS.md)).
- Only direct trades reserve tokens; reserved tokens cannot be spent, listed
  or mailed. Mail attachments move tokens to `EscrowPool`.
- Idempotency: same `OperationId` and payload replays the stored response;
  same id and a different payload fails with `IdempotencyConflict`. Receipts
  are retained 24 h (`IDEMPOTENCY_RETENTION_MS`); compaction advances a
  per-actor watermark so an `OperationId` older than 24 h is refused with
  `Expired` rather than re-executed.

## 5. Loot, Kill Rewards & Abilities (`BE006`, `BE013`, `C012`, `C013`)

- Loot modes: `WeightedSingle` (one weighted pick), `WeightedMulti` (`rolls`
  weighted picks, at least 1), `Independent` (each entry drops when a roll of
  1..=100 is at most its `weight`), plus `guaranteed` entries; quantities are
  uniform in `min_qty..=max_qty`. Rolls use the caller's seeded `SplitMix64`.
- A kill reward settles at most once per
  `(world_id, region_run_id, spawn_ordinal)` across XP, tokens and items; the
  killer and defeated creature must be in the creature's native region and
  within `MAX_KILL_REWARD_DISTANCE_CM = 2_000` cm (20 m, **Proposed**); all
  drops are rehearsed before anything is granted.
- Abilities: cooldown per character and ability; a PvP target or a
  `requires_pvp_territory` ability needs PvP active in the attacker's region.
  An ability with a `consumable_item_id` first reserves and consumes one unit
  of that stack, then applies damage or healing and starts the cooldown; if
  the unit is missing, nothing happens. This is sequential in memory; no
  durable confirmation separates the two steps yet.

## 6. NPC Shops, Direct Trade, Marketplace & Crafting (`BE007`–`BE011`)

- **NPC buy**: the shop must be in the character's region, within
  `interaction_radius_cm` of `(x_cm, z_cm)`, with the client's
  `price_revision` equal to the active one, enough limited stock
  (`initial_stock`; `null` is unlimited), funds and inventory room. Price is
  `buy_price × qty`, burned. Republishing or rolling back content never
  refills limited stock.
- **NPC sell**: stackable, non-quest items only, to any shop whose access
  checks pass. Unit price `max(1, floor(base_value × sell_multiplier_bps / 10_000))`,
  minted.
- **Direct trade**: states `Requested`, `Active`, `LockedA`, `LockedB`,
  `BothLocked`, `Committing`, `Completed`, `Cancelled`, `Expired`. No
  self-trade; both characters in the same region within 800 cm; a trade
  lives 120 s; at most 3 open trades per character. Offered tokens are
  reserved, offered stacks reserved in their slots and offered unique items
  moved to `TradeEscrow`. Any offer change increments `offer_revision`,
  clears both confirmations and unlocks. Confirming needs `BothLocked` and the
  current revision; the second confirmation rehearses the whole settlement
  and then settles, or cancels the trade and returns the escrow if it cannot
  fit. Cancel is refused while `Committing` or `Completed`; expiry always
  returns the escrow, and an item whose slot was taken goes to the pending box.
- **Marketplace**: fixed price. A stack listing takes the quantity out of the
  inventory; an instance listing moves the item to `MarketEscrow`. Listings
  last at most 7 days, at most 50 open per seller. A purchase checks `Active`
  status, expiry, buyer ≠ seller, funds and room, then debits the buyer,
  credits the seller `price - fee` and the fee sink
  `ceil(price × market_fee_bps / 10_000)` (`500` bps today), and delivers the
  goods. The seller can cancel an active listing (`Cancelled`) or reclaim an
  expired one (`Reclaimed`), each once. Search returns active, unexpired
  listings, at most 50 per page.
- **Crafting**: a recipe has `required_level`, an optional `station_id`
  resolved on the server from content-defined `CraftingStationDef` entries in
  the character's authoritative region and within `interaction_radius_cm`
  (clients never assert a station id), stackable `inputs`, `cost_tokens`
  (burned) and an output. All inputs, funds and output room (or the upgrade
  target) are checked before anything changes. An upgrade recipe raises a
  held, non-escrowed target instance by one level, up to 15.

## 7. Quests, World Events, Social & Territories (`BE016`, `C019`–`C021`)

- **Quests**: six objective kinds (`KillCreature`, `CollectItem`,
  `DeliverItem`, `VisitRegion`, `InteractWithNpc`, `CraftItem`), advanced
  only by server `DomainEvent`s. The engine emits kill, item-collected, NPC
  buy and craft events; nothing emits `ItemDelivered` or `RegionVisited` yet,
  so `DeliverItem` and `VisitRegion` objectives cannot complete. A completed
  quest's reward is claimed once.
- **World events**: occurrences keyed by `(event_id, occurrence_id)`;
  scheduling a known occurrence again keeps its points and claims. A
  character with at least `min_participation_points` claims once per
  occurrence. All in memory.
- **Social**: local, global, whisper and guild chat (1..=280 bytes, 5
  messages per 10 s per account, mutes, whisper blocks, guild membership);
  friends and blocks; parties of at most 5; guilds with `Leader`, `Officer`,
  `Member` and leadership transfer; mail with an optional token and unique
  item attachment (subject ≤ 80 bytes, body ≤ 1,024 bytes, lifetime ≤ 30
  days, ≤ 100 unsettled per recipient), claimable once before expiry and
  refundable once after it through `refund_expired_mail` (no sweeper calls it).
- **Territories (experimental)**: PvP follows the content default
  (`pvp_enabled_by_default`, `false` in the bundle) or an open contest
  window's opt-in PvP. A guild with at least `min_guild_members` contributes
  capture points during an open window and takes ownership at
  `control_points_required`, recorded in the history; who computes the points
  is not implemented.
