# TBG Origins — Backend Business Rules (`BE00–BE23`)

Canonical server-enforced rules for all backend domains. Clients may never
compute or override authoritative balances, drops, stats, cooldowns, craft
outcomes, quest progress, or ownership.

## 1. Accounts, Sessions & Roles (`BE002`, `C010`, `C023`)

- Passwords are stored strictly as Argon2id PHC hashes (never plaintext, never
  logged). Verification uses constant-time comparison and runs behind a bounded
  concurrency semaphore to protect CPU budget on a single VPS.
- Account roles: `Player`, `Moderator`, `Admin`. Elevated operations require
  explicit role checks and audit records.
- A suspended account cannot authenticate, renew sessions, enter the world, or
  execute economic commands.
- Multi-character ownership is bounded per account (`max_characters = 4` by
  default). Each character belongs to exactly one account.
- **Session replacement**: Logging in on a second client advances the account's
  monotonic `session_generation` and immediately invalidates all prior tokens
  and any stale queued commands from the replaced session.

## 2. Progression & Mounts (`BE003`, `BE014`, `C011`)

- Character XP, level, base stats, region position, respawn point, and mount
  roster persist across restarts.
- Level thresholds and stat curves come exclusively from
  `content/backend/progression/levels.json` (levels 1–20 in baseline bundle).
- Characters may own multiple mounts, set one active mount, and unlock
  Evolution stages strictly through server-validated XP/level thresholds.

## 3. Items, Inventory, Storage & Equipment (`BE004–BE006`)

- **Eight item categories**: `Resource`, `Consumable`, `Equipment`, `Weapon`,
  `MountGear`, `QuestItem`, `CurrencyItem`, `RareCollectible`.
- **Two physical representations**:
  - *Stackable* (`stackable = true`, `max_stack > 1`): stored as
    `(item_id, quantity)` in inventory/storage/pending slots.
  - *Unique instance* (`stackable = false`, `max_stack = 1`): stored as an
    `ItemInstance` with globally unique `ItemInstanceId`, durability, upgrade
    level, binding flag, and single-occupancy `ItemLocation` (`Inventory`,
    `Equipment`, `Storage`, `TradeEscrow`, `MarketEscrow`, `MailEscrow`,
    `PendingReward`, `Destroyed`). An instance may never appear in two
    locations simultaneously.
- **Inventory**: Configurable capacity (default `30` slots; expandable up to
  `60`). Operations: `add`, `remove`, `move`, `split`, `merge`, `consume`,
  `destroy`, `reserve`, `release`.
- **Personal storage**: Configurable bank capacity (default `60` slots).
  Inventory <-> storage transfers execute atomically.
- **Pending reward box**: Bounded per character (default `20` entries). Rewards
  that overflow a full inventory spill into pending rewards only after
  pre-reserving capacity; if the pending box is also full, the transaction
  fails cleanly with zero partial mutation.
- **Equipment**: Ten slots — `Weapon`, `Head`, `Chest`, `Legs`, `Hands`,
  `Feet`, `Accessory1`, `Accessory2`, `MountSaddle`, `MountArmor`. Equip checks
  character level, slot compatibility, and ownership; unequip/swap is atomic.
  Derived combat stats (`attack`, `defense`, `max_hp`, `move_speed_bonus_bps`)
  are computed strictly on the server from base level stats + equipped items
  (including upgrade bonus and non-zero durability). Broken equipment
  (`durability == 0`) grants zero equipment stats until repaired.

## 4. Wallet, Double-Entry Ledger & Escrow (`BE007–BE008`, `C016`)

- Primary currency: `reward_token` (signed `i64` with `CHECK (available >= 0)`
  and `CHECK (reserved >= 0)`).
- Every balance mutation creates a balanced `WalletTransaction` whose
  `WalletEntry` rows sum to **exactly 0** across character accounts and
  systemic accounts (`SystemMint`, `SystemBurn`, `SystemFeeSink`,
  `EscrowPool`).
- Reserved funds (`reserved`) cannot be spent, traded, listed, or mailed again.
- Every economic operation requires a caller-supplied `OperationId` and carries
  a SHA-256 request payload fingerprint:
  - Same `OperationId` + identical payload -> replays the original
    `OperationReceipt` with zero duplicate mutation.
  - Same `OperationId` + different payload -> rejected with
    `IdempotencyConflict`.

## 5. Loot & Combat Consumable Settlement (`BE009`, `C012`, `C013`)

- Loot modes: `WeightedSingle`, `WeightedMulti`, `Independent` + optional
  `guaranteed` drops, rolled with deterministic seeded PRNG (`SplitMix64`).
- Kill rewards settle idempotently under `(world_id, region_run_id,
  spawn_ordinal)` across XP, `reward_token`, and items.
- **Consumable settlement boundary**: Real-time combat may trigger an ability
  requiring a consumable only via an explicit two-phase server boundary:
  1. Reserve and atomically consume 1 stack unit (persisted receipt).
  2. Only after durable confirmation does the simulation apply the healing or
     buff effect and start the cooldown; failed consumption aborts activation.

## 6. NPC Shops, Direct Trade, Marketplace & Crafting (`BE010–BE013`)

- **NPC shops**: Require valid NPC in the character's current region within
  interaction radius, matching `price_revision`, sufficient currency/inventory
  space, and sufficient stock (for limited-stock items).
- **Direct player trade**: 9 states (`Requested`, `Active`, `LockedA`,
  `LockedB`, `BothLocked`, `Committing`, `Completed`, `Cancelled`, `Expired`).
  Self-trade is forbidden. Both participants must be in the same region and
  proximity radius. Coins and items offered are immediately escrowed. Any offer
  change increments `offer_revision` and resets both confirmations. Cancel vs.
  commit is serialized per session; disconnecting during `Committing` lets the
  atomic transaction either fully commit or cleanly release escrow.
- **Global marketplace**: Fixed-price listings. Listing moves items into
  `MarketEscrow` (unavailable in inventory/trade/equip). Purchase locks the
  listing exclusively, debits buyer, credits seller minus configured fee
  (default `5%`, rounded up with minimum `1` when price >= 20), credits fee to
  `SystemFeeSink`, and transfers the item. Searches enforce bounded pagination
  (`limit <= 50`).
- **Crafting**: Declarative recipes specify required level, optional station,
  inputs, `reward_token` fee, output item/quantity, and optional upgrade mode.
  Execution atomically consumes inputs + fee and creates output + receipt; any
  failure rolls back completely.

## 7. Quests, World Events, Social & Territories (`BE015–BE017`, `C019–C021`)

- **Quests**: Six objective kinds (`KillCreature`, `CollectItem`,
  `DeliverItem`, `VisitRegion`, `InteractWithNpc`, `CraftItem`), advanced only
  by server domain events. Rewards settle idempotently once per quest completion.
- **World events**: Scheduled occurrences identified by `(event_id,
  occurrence_id)`. Participation and reward claims persist across restarts;
  each character may claim an occurrence at most once.
- **Social**: Rate-limited local/global/whisper chat with mute enforcement and
  block filtering; friends and block lists; parties (bounded size `5`); guilds
  with `Leader`/`Officer`/`Member` roles, permissions, and leadership transfer;
  persistent mail with escrow-backed `reward_token` and item attachments
  (claimable once, refundable on expiry).
- **Territories (experimental)**: Disabled/opt-in PvP by default. Eligible
  guilds contest defined control points inside scheduled windows; ownership
  transitions record immutable history entries.
