//! Transport-independent Origins wire messages and bounded codecs.

#![forbid(unsafe_code)]

mod arena;
mod armory;
pub use arena::{
    ArenaAction, ArenaBoutRow, ArenaDuelistRow, ArenaFighterRow, ArenaInviteRow, ArenaRecord,
    ArenaResult, ArenaView, MAX_ARENA_BOUTS, MAX_ARENA_DUELISTS, MAX_ARENA_INVITES,
    MAX_ARENA_NAME_BYTES, MAX_ARENA_SIDE,
};
mod chronicles;
mod client;
mod climate;
mod customization;
pub use chronicles::{
    ChronicleAction, ChronicleActiveRow, ChronicleCampaign, ChronicleMarkerRow, ChronicleNotice,
    ChronicleOfferRow, ChroniclePeriods, ChronicleResult, ChronicleStatus, ChronicleTrustRow,
    ChronicleUiAction, ChroniclesView, MAX_CHRONICLE_ACTIVE, MAX_CHRONICLE_COUNTS,
    MAX_CHRONICLE_ID_BYTES, MAX_CHRONICLE_LIST, MAX_CHRONICLE_MARKERS, MAX_CHRONICLE_NOTICES,
    MAX_CHRONICLE_TITLES, MAX_CHRONICLE_TRUST,
};
mod discovery;
pub use discovery::{
    ChartOffer, ChartPayment, DiscoveryAction, DiscoveryResult, DiscoveryView, RegionDiscovery,
};
mod forage;
mod gear;
mod lawless;
pub use armory::{
    ArsenalView, MAX_ARMED_WEAPONS, MAX_MAKER_NAME, MAX_WEAPON_CARDS, ServiceQuote, UNARMED_SLOT,
    WEAPON_IN_BAG, WEAPON_IN_VAULT, WeaponCard, WeaponOffer, WeaponStats,
};
pub use gear::{
    GEAR_ARMOR_SHIFT, GEAR_IN_BAG, GEAR_IN_VAULT, GEAR_INSTALLED, GEAR_SADDLE_SHIFT, GearAction,
    GearCard, GearMods, GearResult, GearView, MAX_GEAR_CARDS, MAX_GEAR_SLOTS, MountLoadout,
    NaturalStats, PVP_FLAG_MASK,
};
pub use lawless::{
    ActiveContract, CLAN_ROLE_LEADER, CLAN_ROLE_MEMBER, CLAN_ROLE_OFFICER, CLAN_ROLE_RECRUIT,
    CaravanAction, CaravanResult, CaravanView, CargoStack, ChatAction, ChatChannel, ChatNotice,
    ChatStatus, ClanAction, ClanAllianceRow, ClanInfo, ClanInviteRow, ClanLogRow, ClanMemberRow,
    ClanResult, ClanView, LootBagAction, LootBagDetail, LootBagInstance, LootBagMarker,
    LootBagResult, LootBagsView, MAX_CARGO_STACKS, MAX_CHAT_BYTES, MAX_CLAN_ALLIANCES,
    MAX_CLAN_DESC, MAX_CLAN_INVITES, MAX_CLAN_LOG, MAX_CLAN_MEMBERS, MAX_CLAN_NAME, MAX_CLAN_TAG,
    MAX_CONTRACT_OFFERS, MAX_LOOT_BAG_GOODS, MAX_LOOT_BAG_INSTANCES, MAX_LOOT_BAGS,
    MAX_PARTY_INVITES, MAX_PARTY_MEMBERS, MAX_WORLD_EVENTS, PartyAction, PartyInviteRow,
    PartyMemberRow, PartyResult, PartyView, STANDING_CARGO_MASK, STANDING_CARGO_SHIFT,
    TransportOffer, WorldEventAction, WorldEventKind, WorldEventResult, WorldEventRow,
    WorldEventsView,
};
mod life;
pub use life::{
    DeathSummary, LifeAction, LifeResult, LifeView, LootGood, LootOffer, MAX_LOOT_GOODS,
    MAX_LOOT_OFFERS, MAX_WANTED_NAME, MAX_WANTED_ROWS, MountLife, NameplatePalette,
    REPUTATION_COUNT, Record, STANDING_BANDIT_BASE, STANDING_CITIZEN, STANDING_FUGITIVE,
    STANDING_INITIATOR, STANDING_MAX_STATUS, STANDING_OUTSIDER, STANDING_STATUS_MASK,
    STANDING_VIGILANTE, WantedRow, WantedView, decode_standing_status, encode_standing_status,
};
mod market;
mod outfit;
pub use forage::{ForageView, GroundDrop, InventoryStack, InventoryView, MAX_VISIBLE_DROPS};
pub use market::{
    BarterGood, MAX_BARTER_GOODS, MAX_BARTER_TIMES, MAX_MARKET_BARTERS, MAX_MARKET_HISTORY,
    MAX_MARKET_OFFERS, MAX_MARKET_ORDERS, MAX_ORDER_LOTS, MAX_ORDER_REWARDS, MAX_TRADE_QUANTITY,
    MarketAction, MarketBarter, MarketOffer, MarketOrder, MarketReceipt, MarketResult, MarketView,
};
pub use outfit::{
    AttireNotice, AttirePiece, MAX_DYE, MAX_WEAR_BAG, MAX_WEAR_CARDS, MAX_WEAR_SLOTS, OutfitAction,
    OutfitResult, OutfitView, WEAR_IN_BAG, WEAR_WORN, WearCard, WearMods,
};
mod codec;
mod delta;
mod ranch;
pub use ranch::{
    MAX_RANCH_BUNDLE, MAX_RANCH_FAMILIES, MAX_RANCH_OFFERS, RANCH_RARITIES, RanchAction,
    RanchBoard, RanchFamily, RanchOffer, RanchPayment, RanchReceipt, RanchResult, RanchView,
};
mod player_identity;
mod reward;
mod server;
mod stable;
mod stream;
mod vault;
mod workshop;
pub use workshop::{
    CRAFT_OPERATION, CraftAction, CraftGood, CraftReceipt, CraftRecipe, CraftResult, CraftView,
    GearOffer, GearRecipe, MAX_CRAFT_BATCH, MAX_GEAR_FITS, MAX_GEAR_OFFERS, MAX_WEAR_OFFERS,
    MAX_WORKSHOP_HISTORY, MAX_WORKSHOP_INPUTS, MAX_WORKSHOP_RECIPES, MAX_WORKSHOP_STOCK,
    REPAIR_OPERATION, UPGRADE_OPERATION, WearOffer,
};
mod view;
pub use vault::{MAX_BAG_SLOTS, MAX_VAULT_SLOTS, VaultAction, VaultResult, VaultSlot, VaultView};

pub use client::{
    ClientMsg, Hello, Intent, IntentKind, MAX_WEAPON_ID, Resync, decode_client, decode_hello,
    encode_client,
};
pub use climate::{ClimateParameters, ClimateSync, MAX_CLIMATE_FRAME};
pub use codec::{
    HEADER_LEN, MAGIC, MAX_CLIENT_FRAME, MAX_CONTROL_FRAME, MAX_ENTITY_ROW, MAX_SERVER_FRAME,
    MAX_SNAPSHOT_FRAME, MAX_SNAPSHOT_ROWS, VERSION_MAJOR, VERSION_MINOR, WireError,
};
pub use customization::{
    MAX_MOUNT_SKINS, MAX_STYLE_ROWS, MountAction, MountCustomizationView, MountIntent, MountResult,
    MountSkinOption, MountStyle, MountStyleRow, MountStyles,
};
pub use player_identity::{
    MAX_PLAYER_IDENTITIES, PLAYER_IDENTITY_QUERY, PlayerIdentities, PlayerIdentityRow,
};
pub use reward::{RewardCommit, RewardNotice, RewardPhase};
pub use server::{
    ACTION_BITE, ACTION_STOMP, ACTION_TAIL_SWEEP, AppearanceNotice, EntityLife, EntityRow,
    FarmNotice, IntentResult, MAX_ACTION, ProtocolErrorCode, RegionBegin, ResultCode, RiderPose,
    ServerMsg, Snapshot, TransferNotice, TransferPhase, Welcome, decode_server, encode_server,
};
pub use stable::{
    INSTANCE_ACTIVE, INSTANCE_SADDLED, MAX_STABLE_ROWS, MountExperience, MountInstanceRow,
    StableView,
};
pub use stream::{ServerDecoder, SnapshotEncoder};
pub use view::{ClientSequence, ClientView};

/// Development characters can use their saved local appearance; lower bits always identify the actor to peers.
pub const LOCAL_APPEARANCE_PREFERENCE: u8 = 0x80;
/// ADR-0047 (1.20): the row's look is the recipe of its latest appearance notice. Ordinals
/// 0..=2 remain the legacy baked humans; `SelectAppearance` still names only those.
pub const APPEARANCE_CUSTOM: u8 = 3;
