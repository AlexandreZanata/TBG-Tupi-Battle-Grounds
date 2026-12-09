//! Encode and decode bounded server control messages and complete snapshots.

use serde::{Deserialize, Serialize};

use crate::{
    ClimateSync, MAX_CLIMATE_FRAME, MAX_CONTROL_FRAME, MAX_ENTITY_ROW, MAX_SNAPSHOT_FRAME,
    MAX_SNAPSHOT_ROWS, RewardNotice, WireError,
    codec::{Direction, Reader, Writer, envelope, require_bigint, require_nonzero},
};

pub(crate) const WELCOME: u8 = 0x81;
const REGION_BEGIN: u8 = 0x82;
pub(crate) const SNAPSHOT: u8 = 0x83;
const INTENT_RESULT: u8 = 0x84;
const PING: u8 = 0x85;
const PROTOCOL_ERROR: u8 = 0x86;
const TRANSFER_NOTICE: u8 = 0x87;
pub(crate) const FARM_NOTICE: u8 = 0x89;
pub(crate) const REWARD_NOTICE: u8 = 0x88;

// Each of a row's eleven fixed fields needs at least one encoded byte.
pub(crate) const FORAGE: u8 = 0x8a;
pub(crate) const VAULT: u8 = 0x8c;
/// ECO02 wire 1.15: the recipient's private merchant view.
pub(crate) const MARKET: u8 = 0x8d;
/// ECO03 wire 1.16: the recipient's private workshop view.
pub(crate) const WORKSHOP: u8 = 0x8e;
/// ECO04: the recipient's weapon belt with live durability.
pub(crate) const ARSENAL: u8 = 0x8f;
/// ECO05 wire 1.18: the recipient's mount gear at Casa da Montaria.
pub(crate) const GEAR: u8 = 0x90;
/// ECO06 wire 1.19: the recipient's life and record; a page of the wanted board.
pub(crate) const LIFE: u8 = 0x91;
pub(crate) const WANTED: u8 = 0x92;
/// ADR-0047 wire 1.20: one entity's appearance recipe at a revision.
pub(crate) const APPEARANCE: u8 = 0x93;
/// ADR-0052 wire 1.24: the public ranch stock board and the buyer's private result.
pub(crate) const RANCH_BOARD: u8 = 0x95;
pub(crate) const RANCH: u8 = 0x96;
/// Wire 1.25: public player names, sent only when the WebSocket explicitly opts in.
pub(crate) const PLAYER_IDENTITIES: u8 = 0x97;
/// ADR-0053 wire 1.26: the region's climate sample and public lunar calendar offset.
pub(crate) const CLIMATE_SYNC: u8 = 0x98;
/// ADR-0055 wire 1.27: private mount skin view and public AOI mount finish sync.
pub(crate) const MOUNT_CUSTOMIZATION: u8 = 0x99;
pub(crate) const MOUNT_STYLES: u8 = 0x9a;
/// ADR-0056 wire 1.28: the recipient's equipment; one entity's public attire.
pub(crate) const OUTFIT: u8 = 0x9b;
pub(crate) const ATTIRE: u8 = 0x9c;
/// ADR-0057 wire 1.29: Lawless Frontier world events, caravans, clans, chat, loot bags, parties.
pub(crate) const WORLD_EVENTS: u8 = 0x9d;
pub(crate) const CARAVAN: u8 = 0x9e;
pub(crate) const CLAN: u8 = 0x9f;
pub(crate) const CHAT: u8 = 0xa0;
pub(crate) const LOOT_BAGS: u8 = 0xa1;
pub(crate) const LOOT_BAG_DETAIL: u8 = 0xa2;
pub(crate) const PARTY: u8 = 0xa3;
/// ADR-0064 wire 1.32: recipient's per-region walked discovery grids and chart offers.
pub(crate) const DISCOVERY: u8 = 0xa4;
/// ADR-0067 wire 1.33: the recipient's Chronicles journal, NPC markers and notices.
pub(crate) const CHRONICLES: u8 = 0xa5;
/// ADR-0070 wire 1.34: the recipient's Ancestral Arena view.
pub(crate) const ARENA: u8 = 0xa6;
pub(crate) const STABLE: u8 = 0x8b;
const MIN_ROW_LEN: usize = 11;
const MAX_HP: u16 = 10_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ServerMsg {
    Welcome(Welcome),
    RegionBegin(RegionBegin),
    Snapshot(Snapshot),
    IntentResult(IntentResult),
    Ping {
        nonce: u64,
    },
    ProtocolError(ProtocolErrorCode),
    TransferNotice(TransferNotice),
    RewardNotice(RewardNotice),
    FarmNotice(FarmNotice),
    Forage(crate::ForageView),
    /// The recipient's own mounts and their experience (1.12, ADR-0031).
    Stable(crate::StableView),
    Vault(crate::VaultView),
    Market(crate::MarketView),
    Workshop(crate::CraftView),
    Arsenal(crate::ArsenalView),
    Gear(crate::GearView),
    Life(crate::LifeView),
    Wanted(crate::WantedView),
    /// A custom-look entity's recipe (1.20, ADR-0047); never part of a snapshot.
    Appearance(AppearanceNotice),
    /// The ranch's public stock (1.24, ADR-0052).
    RanchBoard(crate::RanchBoard),
    Ranch(crate::RanchView),
    /// Public names of the players in the recipient's area (1.25, opt-in).
    PlayerIdentities(crate::PlayerIdentities),
    /// Region-scoped climate sample (1.26, ADR-0053).
    ClimateSync(ClimateSync),
    /// Private mount customization state and skin options (1.27, ADR-0055).
    MountCustomization(crate::MountCustomizationView),
    /// Public AOI mount finishes for visible mounts in the region (1.27, ADR-0055).
    MountStyles(crate::MountStyles),
    /// The recipient's equipment screen (1.28, ADR-0056).
    Outfit(crate::OutfitView),
    /// What one explorer in view wears (1.28, ADR-0056); never part of a snapshot.
    Attire(crate::AttireNotice),
    /// Active disputable world events and local channel progress (1.29, ADR-0057).
    WorldEvents(crate::WorldEventsView),
    /// Mount cargo capacity, loaded stacks, and regional transport contracts (1.29, ADR-0057).
    Caravan(crate::CaravanView),
    /// Clan roster, invites, bilateral alliances, and activity log (1.29, ADR-0057).
    Clan(crate::ClanView),
    /// Local (AOI), Clan, Party, or System chat notice (1.29, ADR-0057).
    Chat(crate::ChatNotice),
    /// Active physical PvP death loot bags in the current region (1.29, ADR-0057).
    LootBags(crate::LootBagsView),
    /// Detailed contents and looting status of one physical PvP loot bag (1.29, ADR-0057).
    LootBagDetail(crate::LootBagDetail),
    /// Expedition party roster and pending invites (1.29, ADR-0057).
    Party(crate::PartyView),
    /// Per-region walked map discovery grids and purchasable regional survey charts (1.32, ADR-0064).
    Discovery(crate::DiscoveryView),
    /// The private Chronicles of the Frontier journal (1.33, ADR-0067).
    Chronicles(crate::ChroniclesView),
    /// The private Ancestral Arena view (1.34, ADR-0070).
    Arena(crate::ArenaView),
}

/// The recipe behind an `APPEARANCE_CUSTOM` row, for the entity its snapshot rows name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppearanceNotice {
    pub entity_id: u64,
    pub entity_generation: u64,
    /// Starts at 1 and grows when the stored look changes.
    pub revision: u32,
    /// A schema 1 `CharacterAppearance`, checked structurally; the catalog limits are the
    /// receiver's to apply.
    pub recipe: [u8; tbg_world_core::APPEARANCE_BYTES],
}

/// Postcard serializes arrays of at most 32 elements; the recipe travels as two fixed groups.
const RECIPE_HEAD: usize = 32;

impl AppearanceNotice {
    fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(self.entity_id, self.entity_generation, self.revision))?;
        let mut head = [0; RECIPE_HEAD];
        let mut tail = [0; tbg_world_core::APPEARANCE_BYTES - RECIPE_HEAD];
        head.copy_from_slice(&self.recipe[..RECIPE_HEAD]);
        tail.copy_from_slice(&self.recipe[RECIPE_HEAD..]);
        writer.append(&head)?;
        writer.append(&tail)
    }

    fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (entity_id, entity_generation, revision): (u64, u64, u32) = reader.take()?;
        let head: [u8; RECIPE_HEAD] = reader.take()?;
        let tail: [u8; tbg_world_core::APPEARANCE_BYTES - RECIPE_HEAD] = reader.take()?;
        let mut recipe = [0; tbg_world_core::APPEARANCE_BYTES];
        recipe[..RECIPE_HEAD].copy_from_slice(&head);
        recipe[RECIPE_HEAD..].copy_from_slice(&tail);
        Ok(Self {
            entity_id,
            entity_generation,
            revision,
            recipe,
        })
    }

    fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.entity_id, self.entity_generation])?;
        if self.revision == 0 {
            return Err(WireError::InvalidAppearance);
        }
        tbg_world_core::CharacterAppearance::decode(&self.recipe)
            .map(|_| ())
            .map_err(|_| WireError::InvalidAppearance)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FarmNotice {
    pub farmer: u8,
    /// 0 quote, 1 exchange, 2 gathered, 3 revision changed, 4 insufficient stock, 5 gathering cooldown.
    pub result: u8,
    pub revision: u64,
    /// Plant fiber, wood and healing herbs in that order.
    pub bag: [u16; 3],
    pub stock: [u16; 3],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
    pub session_generation: u64,
    pub world_id: u64,
    pub character_id: u64,
    pub wallet_balance: u64,
    pub wallet_revision: u64,
    /// ADR-0063 (wire 1.31): server-defined sRGB nameplate colors indexed by
    /// Reputation wire code (0 Citizen, 1 Vigilante, 2 Outsider, 3 Fugitive, 4 Bandit).
    pub nameplate_colors: crate::NameplatePalette,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RegionBegin {
    pub region_epoch: u64,
    pub region_id: u64,
    pub self_entity_id: u64,
    pub self_entity_generation: u64,
    pub begin_tick: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Snapshot {
    pub region_epoch: u64,
    pub view_seq: u64,
    pub server_tick: u64,
    pub last_applied_move_seq: u64,
    pub last_resolved_client_seq: u64,
    pub self_attack_ready_tick: u64,
    /// The recipient's experience (ADR-0024).
    pub self_experience: u32,
    /// What is left of the stamina of the body that carries the recipient, with bit 15 set
    /// while it is winded (ADR-0062). Zero when the catalog has no running.
    pub self_stamina: u16,
    pub rows: Vec<EntityRow>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct EntityRow {
    pub entity_id: u64,
    pub entity_generation: u64,
    pub content_ref: u16,
    pub x_cm: i32,
    pub z_cm: i32,
    pub facing: u8,
    pub hp: u16,
    pub max_hp: u16,
    pub life: EntityLife,
    /// 0 none, 1 strike, 2 charge windup, 3 charge (ADR-0025),
    /// 4 mounting, 5 dismounting (ADR-0027), 6 shoot, 7 reload (ADR-0028).
    pub action: u8,
    /// Equipped ranged weapon slot in gameplay catalog order (ADR-0030).
    pub weapon_id: u8,
    /// Monotonic combat action counter incremented on each authoritative shot/strike (MOTION07).
    pub action_seq: u16,
    pub rider: Option<RiderPose>,
    /// Bits 0–1 PvP state; ECO05 bits 2–4 the ridden or parked dinosaur's saddle visual and
    /// bits 5–7 its body armor visual (0 none).
    pub pvp_flags: u8,
    /// 0..=2 a legacy baked human, 3 (`APPEARANCE_CUSTOM`, 1.20) a recipe from an appearance
    /// notice; bit 0x80 lets a development character use its saved local look.
    pub appearance: u8,
    /// A creature's or ridden dinosaur's level; zero when none is shown (ADR-0035).
    pub level: u16,
    /// ECO06: bits 0–1 reputation, 2–4 notoriety, 5 in combat as the initiator.
    pub standing: u8,
}

/// Recipient-local, one-based snapshot row references. Zero denotes absent.
/// Landing is a small displacement in centimeters from the mount's current position.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct RiderPose {
    pub aim_row: u8,
    pub parked_row: u8,
    pub ticks_left: u8,
    pub landing_delta_cm: Option<(i16, i16)>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
#[repr(u8)]
pub enum EntityLife {
    Live = 1,
    Returning = 2,
    Defeated = 3,
    /// A mount waiting for its rider (ADR-0027); never a target.
    Parked = 4,
}

impl From<EntityLife> for u8 {
    fn from(life: EntityLife) -> Self {
        life as u8
    }
}

impl TryFrom<u8> for EntityLife {
    type Error = WireError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Live),
            2 => Ok(Self::Returning),
            3 => Ok(Self::Defeated),
            4 => Ok(Self::Parked),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct IntentResult {
    pub client_seq: u64,
    pub result_code: ResultCode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TransferNotice {
    pub source_epoch: u64,
    pub destination_region_id: u64,
    pub phase: TransferPhase,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum TransferPhase {
    Pending = 1,
    Rejected = 2,
    Aborted = 3,
}

impl TryFrom<u8> for TransferPhase {
    type Error = WireError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Pending),
            2 => Ok(Self::Rejected),
            3 => Ok(Self::Aborted),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ResultCode {
    Accepted = 0,
    InvalidIntent = 1,
    StaleView = 2,
    UnknownTarget = 3,
    UnsupportedIntent = 4,
    Busy = 5,
    RuleRejected = 6,
}

impl TryFrom<u8> for ResultCode {
    type Error = WireError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::Accepted),
            1 => Ok(Self::InvalidIntent),
            2 => Ok(Self::StaleView),
            3 => Ok(Self::UnknownTarget),
            4 => Ok(Self::UnsupportedIntent),
            5 => Ok(Self::Busy),
            6 => Ok(Self::RuleRejected),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ProtocolErrorCode {
    Malformed = 1,
    UnsupportedVersion = 2,
    CatalogMismatch = 3,
    AdmissionDenied = 4,
    SequenceViolation = 5,
    RateLimited = 6,
    Unavailable = 7,
}

impl TryFrom<u8> for ProtocolErrorCode {
    type Error = WireError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Malformed),
            2 => Ok(Self::UnsupportedVersion),
            3 => Ok(Self::CatalogMismatch),
            4 => Ok(Self::AdmissionDenied),
            5 => Ok(Self::SequenceViolation),
            6 => Ok(Self::RateLimited),
            7 => Ok(Self::Unavailable),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Serialize, Deserialize)]
struct SnapshotHeader {
    region_epoch: u64,
    view_seq: u64,
    server_tick: u64,
    last_applied_move_seq: u64,
    last_resolved_client_seq: u64,
    self_attack_ready_tick: u64,
    self_experience: u32,
    self_stamina: u16,
    row_count: u16,
}

pub fn encode_server(message: &ServerMsg) -> Result<Vec<u8>, WireError> {
    message.validate()?;
    let (opcode, limit) = match message {
        ServerMsg::Welcome(_) => (WELCOME, MAX_CONTROL_FRAME),
        ServerMsg::RegionBegin(_) => (REGION_BEGIN, MAX_CONTROL_FRAME),
        ServerMsg::Snapshot(_) => (SNAPSHOT, MAX_SNAPSHOT_FRAME),
        ServerMsg::IntentResult(_) => (INTENT_RESULT, MAX_CONTROL_FRAME),
        ServerMsg::Ping { .. } => (PING, MAX_CONTROL_FRAME),
        ServerMsg::ProtocolError(_) => (PROTOCOL_ERROR, MAX_CONTROL_FRAME),
        ServerMsg::TransferNotice(_) => (TRANSFER_NOTICE, MAX_CONTROL_FRAME),
        ServerMsg::Vault(_) => (VAULT, crate::MAX_SERVER_FRAME),
        ServerMsg::Market(_) => (MARKET, crate::MAX_SERVER_FRAME),
        ServerMsg::Workshop(_) => (WORKSHOP, crate::MAX_SERVER_FRAME),
        ServerMsg::Arsenal(_) => (ARSENAL, crate::MAX_CONTROL_FRAME),
        ServerMsg::Gear(_) => (GEAR, crate::MAX_SERVER_FRAME),
        ServerMsg::Life(_) => (LIFE, crate::MAX_SERVER_FRAME),
        ServerMsg::Wanted(_) => (WANTED, crate::MAX_SERVER_FRAME),
        ServerMsg::PlayerIdentities(_) => (PLAYER_IDENTITIES, crate::MAX_SERVER_FRAME),
        ServerMsg::ClimateSync(_) => (CLIMATE_SYNC, MAX_CLIMATE_FRAME),
        ServerMsg::MountCustomization(_) => (MOUNT_CUSTOMIZATION, MAX_CONTROL_FRAME),
        ServerMsg::MountStyles(_) => (MOUNT_STYLES, MAX_CONTROL_FRAME),
        ServerMsg::Forage(_) => (FORAGE, MAX_SNAPSHOT_FRAME),
        ServerMsg::Stable(_) => (STABLE, MAX_CONTROL_FRAME),
        ServerMsg::FarmNotice(_) => (FARM_NOTICE, MAX_CONTROL_FRAME),
        ServerMsg::RewardNotice(_) => (REWARD_NOTICE, MAX_CONTROL_FRAME),
        ServerMsg::Appearance(_) => (APPEARANCE, MAX_CONTROL_FRAME),
        ServerMsg::RanchBoard(_) => (RANCH_BOARD, crate::MAX_SERVER_FRAME),
        ServerMsg::Ranch(_) => (RANCH, MAX_CONTROL_FRAME),
        ServerMsg::Outfit(_) => (OUTFIT, crate::MAX_SERVER_FRAME),
        ServerMsg::Attire(_) => (ATTIRE, MAX_CONTROL_FRAME),
        ServerMsg::WorldEvents(_) => (WORLD_EVENTS, crate::MAX_SERVER_FRAME),
        ServerMsg::Caravan(_) => (CARAVAN, crate::MAX_SERVER_FRAME),
        ServerMsg::Clan(_) => (CLAN, crate::MAX_SERVER_FRAME),
        ServerMsg::Chat(_) => (CHAT, crate::MAX_SERVER_FRAME),
        ServerMsg::LootBags(_) => (LOOT_BAGS, crate::MAX_SERVER_FRAME),
        ServerMsg::LootBagDetail(_) => (LOOT_BAG_DETAIL, crate::MAX_SERVER_FRAME),
        ServerMsg::Party(_) => (PARTY, crate::MAX_SERVER_FRAME),
        ServerMsg::Discovery(_) => (DISCOVERY, crate::MAX_SERVER_FRAME),
        ServerMsg::Chronicles(_) => (CHRONICLES, crate::MAX_SERVER_FRAME),
        ServerMsg::Arena(_) => (ARENA, crate::MAX_SERVER_FRAME),
    };
    let mut writer = Writer::new(opcode, limit);
    match message {
        ServerMsg::Welcome(welcome) => writer.append(welcome)?,
        ServerMsg::RegionBegin(begin) => writer.append(begin)?,
        ServerMsg::Snapshot(snapshot) => write_snapshot(&mut writer, snapshot)?,
        ServerMsg::IntentResult(result) => {
            writer.append(&(result.client_seq, result.result_code as u8))?;
        }
        ServerMsg::Ping { nonce } => writer.append(nonce)?,
        ServerMsg::ProtocolError(code) => writer.append(&(*code as u8))?,
        ServerMsg::TransferNotice(notice) => writer.append(&(
            notice.source_epoch,
            notice.destination_region_id,
            notice.phase as u8,
        ))?,
        ServerMsg::Vault(view) => view.encode(&mut writer)?,
        ServerMsg::Market(view) => view.encode(&mut writer)?,
        ServerMsg::Workshop(view) => view.encode(&mut writer)?,
        ServerMsg::Arsenal(view) => view.encode(&mut writer)?,
        ServerMsg::Gear(view) => view.encode(&mut writer)?,
        ServerMsg::Life(view) => view.encode(&mut writer)?,
        ServerMsg::Wanted(view) => view.encode(&mut writer)?,
        ServerMsg::PlayerIdentities(view) => view.encode(&mut writer)?,
        ServerMsg::ClimateSync(sample) => writer.append(sample)?,
        ServerMsg::MountCustomization(view) => view.encode(&mut writer)?,
        ServerMsg::MountStyles(styles) => styles.encode(&mut writer)?,
        ServerMsg::Forage(view) => view.encode(&mut writer)?,
        ServerMsg::Stable(view) => view.encode(&mut writer)?,
        ServerMsg::FarmNotice(notice) => writer.append(notice)?,
        ServerMsg::RewardNotice(notice) => notice.encode(&mut writer)?,
        ServerMsg::Appearance(notice) => notice.encode(&mut writer)?,
        ServerMsg::RanchBoard(board) => board.encode(&mut writer)?,
        ServerMsg::Ranch(view) => view.encode(&mut writer)?,
        ServerMsg::Outfit(view) => view.encode(&mut writer)?,
        ServerMsg::Attire(notice) => notice.encode(&mut writer)?,
        ServerMsg::WorldEvents(view) => view.encode(&mut writer)?,
        ServerMsg::Caravan(view) => view.encode(&mut writer)?,
        ServerMsg::Clan(view) => view.encode(&mut writer)?,
        ServerMsg::Chat(notice) => notice.encode(&mut writer)?,
        ServerMsg::LootBags(view) => view.encode(&mut writer)?,
        ServerMsg::LootBagDetail(detail) => detail.encode(&mut writer)?,
        ServerMsg::Party(view) => view.encode(&mut writer)?,
        ServerMsg::Discovery(view) => view.encode(&mut writer)?,
        ServerMsg::Chronicles(view) => view.encode(&mut writer)?,
        ServerMsg::Arena(view) => view.encode(&mut writer)?,
    }
    Ok(writer.finish())
}

/// A full snapshot frame, written from a borrowed view.
pub(crate) fn encode_snapshot(snapshot: &Snapshot) -> Result<Vec<u8>, WireError> {
    snapshot.validate()?;
    let mut writer = Writer::new(SNAPSHOT, MAX_SNAPSHOT_FRAME);
    write_snapshot(&mut writer, snapshot)?;
    Ok(writer.finish())
}

/// Decode one frame on its own. A delta snapshot needs the stream's baseline:
/// read a connection with [`crate::ServerDecoder`].
pub fn decode_server(bytes: &[u8]) -> Result<ServerMsg, WireError> {
    decode_frame(bytes, None)
}

pub(crate) fn decode_frame(
    bytes: &[u8],
    baseline: Option<&crate::delta::Baseline>,
) -> Result<ServerMsg, WireError> {
    let (opcode, mut reader) = envelope(bytes, Direction::Server)?;
    let message = match opcode {
        WELCOME => ServerMsg::Welcome(reader.take()?),
        REGION_BEGIN => ServerMsg::RegionBegin(reader.take()?),
        SNAPSHOT => ServerMsg::Snapshot(decode_snapshot(&mut reader)?),
        crate::delta::SNAPSHOT_DELTA => {
            let base = baseline.ok_or(WireError::UnexpectedMessage)?;
            ServerMsg::Snapshot(crate::delta::decode(base, &mut reader)?)
        }
        INTENT_RESULT => {
            let (client_seq, code): (u64, u8) = reader.take()?;
            ServerMsg::IntentResult(IntentResult {
                client_seq,
                result_code: code.try_into()?,
            })
        }
        PING => ServerMsg::Ping {
            nonce: reader.take()?,
        },
        PROTOCOL_ERROR => ServerMsg::ProtocolError(reader.take::<u8>()?.try_into()?),
        TRANSFER_NOTICE => {
            let (source_epoch, destination_region_id, phase): (u64, u64, u8) = reader.take()?;
            ServerMsg::TransferNotice(TransferNotice {
                source_epoch,
                destination_region_id,
                phase: phase.try_into()?,
            })
        }
        VAULT => ServerMsg::Vault(crate::VaultView::decode(&mut reader)?),
        MARKET => ServerMsg::Market(crate::MarketView::decode(&mut reader)?),
        WORKSHOP => ServerMsg::Workshop(crate::CraftView::decode(&mut reader)?),
        ARSENAL => ServerMsg::Arsenal(crate::ArsenalView::decode(&mut reader)?),
        GEAR => ServerMsg::Gear(crate::GearView::decode(&mut reader)?),
        LIFE => ServerMsg::Life(crate::LifeView::decode(&mut reader)?),
        WANTED => ServerMsg::Wanted(crate::WantedView::decode(&mut reader)?),
        PLAYER_IDENTITIES => {
            ServerMsg::PlayerIdentities(crate::PlayerIdentities::decode(&mut reader)?)
        }
        CLIMATE_SYNC => ServerMsg::ClimateSync(reader.take()?),
        MOUNT_CUSTOMIZATION => {
            ServerMsg::MountCustomization(crate::MountCustomizationView::decode(&mut reader)?)
        }
        MOUNT_STYLES => ServerMsg::MountStyles(crate::MountStyles::decode(&mut reader)?),
        FORAGE => ServerMsg::Forage(crate::ForageView::decode(&mut reader)?),
        STABLE => ServerMsg::Stable(crate::StableView::decode(&mut reader)?),
        FARM_NOTICE => ServerMsg::FarmNotice(reader.take()?),
        REWARD_NOTICE => ServerMsg::RewardNotice(RewardNotice::decode(&mut reader)?),
        APPEARANCE => ServerMsg::Appearance(AppearanceNotice::decode(&mut reader)?),
        RANCH_BOARD => ServerMsg::RanchBoard(crate::RanchBoard::decode(&mut reader)?),
        RANCH => ServerMsg::Ranch(crate::RanchView::decode(&mut reader)?),
        OUTFIT => ServerMsg::Outfit(crate::OutfitView::decode(&mut reader)?),
        ATTIRE => ServerMsg::Attire(crate::AttireNotice::decode(&mut reader)?),
        WORLD_EVENTS => ServerMsg::WorldEvents(crate::WorldEventsView::decode(&mut reader)?),
        CARAVAN => ServerMsg::Caravan(crate::CaravanView::decode(&mut reader)?),
        CLAN => ServerMsg::Clan(crate::ClanView::decode(&mut reader)?),
        CHAT => ServerMsg::Chat(crate::ChatNotice::decode(&mut reader)?),
        LOOT_BAGS => ServerMsg::LootBags(crate::LootBagsView::decode(&mut reader)?),
        LOOT_BAG_DETAIL => ServerMsg::LootBagDetail(crate::LootBagDetail::decode(&mut reader)?),
        PARTY => ServerMsg::Party(crate::PartyView::decode(&mut reader)?),
        DISCOVERY => ServerMsg::Discovery(crate::DiscoveryView::decode(&mut reader)?),
        CHRONICLES => ServerMsg::Chronicles(crate::ChroniclesView::decode(&mut reader)?),
        ARENA => ServerMsg::Arena(crate::ArenaView::decode(&mut reader)?),
        _ => return Err(WireError::UnknownOpcode),
    };
    reader.finish()?;
    message.validate()?;
    Ok(message)
}

impl ServerMsg {
    fn validate(&self) -> Result<(), WireError> {
        match self {
            Self::Welcome(welcome) => welcome.validate(),
            Self::RegionBegin(begin) => begin.validate(),
            Self::Snapshot(snapshot) => snapshot.validate(),
            Self::TransferNotice(notice) => {
                require_nonzero(&[notice.source_epoch, notice.destination_region_id])
            }
            Self::RewardNotice(notice) => notice.validate(),
            Self::Appearance(notice) => notice.validate(),
            Self::RanchBoard(board) => board.validate(),
            Self::Ranch(view) => view.validate(),
            Self::Outfit(view) => view.validate(),
            Self::Attire(notice) => notice.validate(),
            Self::WorldEvents(view) => view.validate(),
            Self::Caravan(view) => view.validate(),
            Self::Clan(view) => view.validate(),
            Self::Chat(notice) => notice.validate(),
            Self::LootBags(view) => view.validate(),
            Self::LootBagDetail(detail) => detail.validate(),
            Self::Party(view) => view.validate(),
            Self::Discovery(view) => view.validate(),
            Self::Chronicles(view) => view.validate(),
            Self::Arena(view) => view.validate(),
            Self::Forage(view) => view.validate(),
            Self::Vault(view) => view.validate(),
            Self::Market(view) => view.validate(),
            Self::Workshop(view) => view.validate(),
            Self::Arsenal(view) => view.validate(),
            Self::Gear(view) => view.validate(),
            Self::Life(view) => view.validate(),
            Self::Wanted(view) => view.validate(),
            Self::PlayerIdentities(view) => view.validate(),
            Self::ClimateSync(sample) => sample.validate(),
            Self::MountCustomization(view) => view.validate(),
            Self::MountStyles(styles) => styles.validate(),
            Self::Stable(view) => view.validate(),
            Self::FarmNotice(v) => ((1..=3).contains(&v.farmer)
                && v.result <= 5
                && v.revision <= i64::MAX as u64
                && v.bag.iter().chain(&v.stock).all(|&q| q <= 999))
            .then_some(())
            .ok_or(WireError::InvalidEconomy),
            Self::IntentResult(result) if result.client_seq == 0 => Err(WireError::Sequence),
            Self::IntentResult(_) | Self::Ping { .. } | Self::ProtocolError(_) => Ok(()),
        }
    }
}

impl Welcome {
    fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.session_generation, self.world_id, self.character_id])?;
        require_bigint(&[self.wallet_balance, self.wallet_revision])?;
        if self.wallet_revision == 0 {
            return Err(WireError::InvalidEconomy);
        }
        Ok(())
    }
}

impl RegionBegin {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[
            self.region_epoch,
            self.region_id,
            self.self_entity_id,
            self.self_entity_generation,
        ])
    }
}

impl Snapshot {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.region_epoch, self.view_seq])?;
        validate_row_count(self.rows.len())?;
        if self.last_applied_move_seq > self.last_resolved_client_seq {
            return Err(WireError::InvalidWatermark);
        }
        let mut previous_id = 0;
        for row in &self.rows {
            row.validate()?;
            if let Some(hint) = row.rider
                && (usize::from(hint.aim_row) > self.rows.len()
                    || usize::from(hint.parked_row) > self.rows.len()
                    || hint.ticks_left > 200
                    || (hint.landing_delta_cm.is_some() && row.action != 5))
            {
                return Err(WireError::InvalidAction);
            }
            if row.entity_id <= previous_id {
                return Err(WireError::UnorderedEntities);
            }
            previous_id = row.entity_id;
        }
        Ok(())
    }

    pub fn check_content_ordinals(&self, public_definition_count: u16) -> Result<(), WireError> {
        if self
            .rows
            .iter()
            .any(|row| row.content_ref == 0 || row.content_ref > public_definition_count)
        {
            return Err(WireError::InvalidOrdinal);
        }
        Ok(())
    }
}

/// The largest action code: 0 none, 1 strike, 2 windup, 3 charge.
/// 4 mounting and 5 dismounting were added in 1.5 (ADR-0027);
/// 6 shoot and 7 reload were added in 1.6 (ADR-0028);
/// 8 dual_attack was added for simultaneous mounted melee + ranged combat.
pub const MAX_ACTION: u8 = ACTION_TAIL_SWEEP;
pub const ACTION_STOMP: u8 = 10;
pub const ACTION_BITE: u8 = 11;
pub const ACTION_TAIL_SWEEP: u8 = 12;

impl EntityRow {
    fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.entity_id, self.entity_generation])?;
        if self.content_ref == 0 {
            return Err(WireError::InvalidOrdinal);
        }
        if self.facing > 7 {
            return Err(WireError::InvalidFacing);
        }
        if self.action > MAX_ACTION {
            return Err(WireError::InvalidAction);
        }
        if (self.appearance & !crate::LOCAL_APPEARANCE_PREFERENCE) > crate::APPEARANCE_CUSTOM
            || (self.weapon_id > crate::client::MAX_WEAPON_ID && self.weapon_id != u8::MAX)
        {
            return Err(WireError::InvalidOrdinal);
        }
        // ADR-0063 (wire 1.31): bits 0..=4 carry compact status 0..=7, bit 5 initiator,
        // bits 6..=7 mount cargo visual tier (ADR-0057).
        if crate::decode_standing_status(self.standing).is_none() {
            return Err(WireError::InvalidOrdinal);
        }
        if !(1..=MAX_HP).contains(&self.max_hp)
            || self.hp > self.max_hp
            || (self.hp == 0) != (self.life == EntityLife::Defeated)
        {
            return Err(WireError::InvalidHealth);
        }
        Ok(())
    }
}

fn validate_row_count(count: usize) -> Result<(), WireError> {
    if (1..=MAX_SNAPSHOT_ROWS).contains(&count) {
        Ok(())
    } else {
        Err(WireError::InvalidCount)
    }
}

fn write_snapshot(writer: &mut Writer, snapshot: &Snapshot) -> Result<(), WireError> {
    let row_count = u16::try_from(snapshot.rows.len()).map_err(|_| WireError::InvalidCount)?;
    writer.append(&SnapshotHeader {
        region_epoch: snapshot.region_epoch,
        view_seq: snapshot.view_seq,
        server_tick: snapshot.server_tick,
        last_applied_move_seq: snapshot.last_applied_move_seq,
        last_resolved_client_seq: snapshot.last_resolved_client_seq,
        self_attack_ready_tick: snapshot.self_attack_ready_tick,
        self_experience: snapshot.self_experience,
        self_stamina: snapshot.self_stamina,
        row_count,
    })?;
    for row in &snapshot.rows {
        writer.append(row)?;
    }
    Ok(())
}

fn decode_snapshot(reader: &mut Reader<'_>) -> Result<Snapshot, WireError> {
    let header: SnapshotHeader = reader.take()?;
    require_nonzero(&[header.region_epoch, header.view_seq])?;
    let count = usize::from(header.row_count);
    validate_row_count(count)?;
    if reader.len() < count * MIN_ROW_LEN {
        return Err(WireError::Truncated);
    }
    if reader.len() > count * MAX_ENTITY_ROW {
        return Err(WireError::Oversized);
    }
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        let before = reader.len();
        let row = reader.take()?;
        if before - reader.len() > MAX_ENTITY_ROW {
            return Err(WireError::Oversized);
        }
        rows.push(row);
    }
    Ok(Snapshot {
        region_epoch: header.region_epoch,
        view_seq: header.view_seq,
        server_tick: header.server_tick,
        last_applied_move_seq: header.last_applied_move_seq,
        last_resolved_client_seq: header.last_resolved_client_seq,
        self_attack_ready_tick: header.self_attack_ready_tick,
        self_experience: header.self_experience,
        self_stamina: header.self_stamina,
        rows,
    })
}
