//! Check the current wire envelope and encode canonical Postcard field groups.

use std::fmt;

use serde::{Serialize, de::DeserializeOwned};

pub const MAGIC: [u8; 4] = *b"TBGO";
pub const VERSION_MAJOR: u8 = 1;
/// 1.3 adds the Steer intention and the snapshot's experience (ADR-0024);
/// 1.4 adds each entity row's visible action (ADR-0025);
/// 1.5 adds mounting, dismounting and parked mounts (ADR-0027);
/// 1.6 adds ShootTarget and Shoot/Reload actions for Besta Tupi (ADR-0028);
/// 1.7 adds SelectWeapon, SelectMount, and per-row weapon_id & action_seq (ADR-0030).
/// 1.8 adds selected aim targets and timed, server-placed rider transitions.
/// 1.9 adds account-bound character appearance selection.
/// 1.10 adds farmer services and private item-barter receipts.
/// 1.11 adds nearby ground items and private inventory snapshots.
/// 1.12 adds the recipient's private stable ledger: each mount's own experience (ADR-0031).
/// 1.13 scopes carried weapons, the outpost vault, and unlocked mounts with zero experience.
/// 1.14 adds the public level of every row and the owner's dinosaur individuals (ADR-0035).
/// 1.15 adds merchant trades at city counters and the recipient's market view (ECO02).
/// 1.16 adds crafting at workshop counters and the recipient's workshop view (ECO03).
/// 1.17 adds individual weapons: cards, the live belt, arming by position, weapon crafts,
/// upgrades and repairs (ECO04).
/// 1.18 adds mount gear (ECO05); 1.19 the life view, wanted board and row standing (ECO06).
/// 1.20 adds the custom look ordinal and per-entity appearance notices (ADR-0047).
/// 1.21 adds snapshots written as a delta from the previous one on the stream (ADR-0048).
/// 1.22 adds the unarmed belt position (the dinosaur's claw) to arming and the belt view, and
/// the rows of the revision 18 starter lines (ADR-0049).
/// 1.23 adds production rates and supply orders to the market view (ECO07, ADR-0050); 1.24 the
/// ranch (individual selection, ranch intent, public board and buyer view, ADR-0052).
/// 1.25 adds the opt-in public player identities (`player_identity=1`, display name and ID).
/// 1.26 adds region-scoped climate synchronization with the public Lunar Frontier calendar
/// offset (ADR-0053, C029).
/// 1.27 adds per-individual cosmetic mount customization intents, private views and AOI style
/// broadcasts (ADR-0055).
/// 1.28 adds the explorer's equipment view and request and public attire notices, wear
/// recipes and services at the workshop, a 72-slot bag ceiling and 32 KiB server frames
/// (ADR-0056).
/// 1.29 adds Lawless Frontier world events, mount caravans and transport contracts,
/// clans and bilateral alliances, parties, AOI/clan/party chat, physical PvP loot bags,
/// and 2-bit visual cargo tier packed into `EntityRow.standing` bits 6..7 (ADR-0057).
/// 1.30 adds the Sprint intention and the snapshot's own stamina reading (ADR-0062).
/// 1.31 completes the five justice statuses in compact 5-bit `EntityRow.standing` codes,
/// adds server-defined `Welcome.nameplate_colors`, expands `Record.reputation` to 0..=4,
/// and lists Fugitives (`notoriety = 0`) on `WantedView` (ADR-0063).
/// 1.32 adds authoritative map discovery (`0x1d Discovery` intent, `0xa4 Discovery` view)
/// with per-region walked-cell bitsets and Explorer City regional survey charts (ADR-0064).
/// 1.33 adds the Chronicles of the Frontier quest journal (`0x1e Chronicles` intent,
/// `0xa5 Chronicles` view) with NPC markers, trust, titles and one-shot notices (ADR-0067).
/// 1.34 adds the Ancestral Arena (`0x1f Arena` intent, `0xa6 Arena` view): field entry,
/// challenges, bouts and records without crime, loss or wear (ADR-0070).
pub const VERSION_MINOR: u8 = 34;
pub const HEADER_LEN: usize = 8;
pub const MAX_CLIENT_FRAME: usize = 512;
pub const MAX_CONTROL_FRAME: usize = 1024;
/// 32 KiB from 1.21: the outfitter's 32 recipes with every wear offer still fit (ADR-0056).
pub const MAX_SERVER_FRAME: usize = 32 * 1024;
pub const MAX_SNAPSHOT_FRAME: usize = 9 * 1024;
pub const MAX_SNAPSHOT_ROWS: usize = 128;
pub const MAX_ENTITY_ROW: usize = 64;

// ClimateSync stays within its own frame limit. Other fixed groups are smaller.
const FIXED_GROUP_CAPACITY: usize = crate::MAX_CLIMATE_FRAME - HEADER_LEN;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireError {
    Oversized,
    Truncated,
    Magic,
    Version,
    Flags,
    UnknownOpcode,
    WrongDirection,
    Malformed,
    NonCanonical,
    TrailingBytes,
    InvalidIdentity,
    InvalidDirection,
    InvalidFacing,
    InvalidAction,
    InvalidHealth,
    InvalidEconomy,
    InvalidClimate,
    InvalidOrdinal,
    InvalidCount,
    UnorderedEntities,
    InvalidWatermark,
    CatalogMismatch,
    UnexpectedMessage,
    Sequence,
    UnestablishedEpoch,
    StaleView,
    MissingSelf,
    /// ADR-0047: an appearance notice's recipe is not a schema 1 recipe.
    InvalidAppearance,
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Oversized => f.write_str("wire envelope exceeds its size limit"),
            Self::Truncated => f.write_str("incomplete wire envelope"),
            Self::Magic => f.write_str("unrecognized wire magic"),
            Self::Version => f.write_str("unsupported wire version"),
            Self::Flags => f.write_str("reserved wire flags are set"),
            Self::UnknownOpcode => f.write_str("unrecognized wire opcode or discriminator"),
            Self::WrongDirection => f.write_str("wire opcode is invalid in this direction"),
            Self::Malformed => f.write_str("invalid Postcard body"),
            Self::NonCanonical => f.write_str("noncanonical Postcard body"),
            Self::TrailingBytes => f.write_str("unexpected bytes after the wire body"),
            Self::InvalidIdentity => f.write_str("required wire identity is zero"),
            Self::InvalidDirection => f.write_str("movement direction is outside its range"),
            Self::InvalidFacing => f.write_str("facing is outside its range"),
            Self::InvalidAction => f.write_str("entity action is outside its range"),
            Self::InvalidHealth => f.write_str("HP does not match entity health and life bounds"),
            Self::InvalidEconomy => f.write_str("wallet or receipt is outside its durable bounds"),
            Self::InvalidClimate => {
                f.write_str("climate parameters or timing are outside their bounds")
            }
            Self::InvalidOrdinal => f.write_str("invalid public content ordinal"),
            Self::InvalidCount => f.write_str("snapshot entity count is outside its range"),
            Self::UnorderedEntities => f.write_str("snapshot entity IDs are not strictly ordered"),
            Self::InvalidWatermark => f.write_str("invalid snapshot movement watermark"),
            Self::CatalogMismatch => f.write_str("gameplay catalog mismatch"),
            Self::UnexpectedMessage => f.write_str("message is invalid in the current wire state"),
            Self::Sequence => f.write_str("invalid or exhausted client sequence"),
            Self::UnestablishedEpoch => f.write_str("snapshot is for an unestablished epoch"),
            Self::StaleView => f.write_str("view is stale or regressed"),
            Self::MissingSelf => f.write_str("snapshot is missing the local entity"),
            Self::InvalidAppearance => f.write_str("appearance recipe is malformed"),
        }
    }
}

impl std::error::Error for WireError {}

#[derive(Clone, Copy)]
pub(crate) enum Direction {
    Client,
    Server,
}

pub(crate) fn envelope(bytes: &[u8], direction: Direction) -> Result<(u8, Reader<'_>), WireError> {
    let max = match direction {
        Direction::Client => MAX_CLIENT_FRAME,
        Direction::Server => MAX_SERVER_FRAME,
    };
    if bytes.len() > max {
        return Err(WireError::Oversized);
    }
    let Some(header) = bytes.get(..HEADER_LEN) else {
        return Err(WireError::Truncated);
    };
    if header[..4] != MAGIC {
        return Err(WireError::Magic);
    }
    if header[4] != VERSION_MAJOR || header[5] != VERSION_MINOR {
        return Err(WireError::Version);
    }
    if header[7] != 0 {
        return Err(WireError::Flags);
    }
    let opcode = header[6];
    validate_opcode(opcode, direction)?;
    if opcode == crate::server::CLIMATE_SYNC && bytes.len() > crate::MAX_CLIMATE_FRAME {
        return Err(WireError::Oversized);
    }
    if matches!(
        opcode,
        crate::server::SNAPSHOT | crate::server::FORAGE | crate::delta::SNAPSHOT_DELTA
    ) && bytes.len() > MAX_SNAPSHOT_FRAME
    {
        return Err(WireError::Oversized);
    }
    if matches!(direction, Direction::Server)
        && !matches!(
            opcode,
            crate::server::SNAPSHOT
                | crate::delta::SNAPSHOT_DELTA
                | crate::server::FORAGE
                | crate::server::VAULT
                | crate::server::MARKET
                | crate::server::WORKSHOP
                | crate::server::GEAR
                | crate::server::LIFE
                | crate::server::WANTED
                | crate::server::RANCH_BOARD
                | crate::server::PLAYER_IDENTITIES
                | crate::server::OUTFIT
                | crate::server::WORLD_EVENTS
                | crate::server::CARAVAN
                | crate::server::CLAN
                | crate::server::CHAT
                | crate::server::LOOT_BAGS
                | crate::server::LOOT_BAG_DETAIL
                | crate::server::PARTY
                | crate::server::DISCOVERY
                | crate::server::CHRONICLES
                | crate::server::ARENA
        )
        && bytes.len() > MAX_CONTROL_FRAME
    {
        return Err(WireError::Oversized);
    }
    Ok((
        opcode,
        Reader {
            remaining: &bytes[HEADER_LEN..],
        },
    ))
}

fn validate_opcode(opcode: u8, direction: Direction) -> Result<(), WireError> {
    match (direction, opcode) {
        (Direction::Client, crate::client::HELLO..=crate::client::PONG)
        | (Direction::Server, crate::server::WELCOME..=crate::server::ARENA) => Ok(()),
        (_, crate::client::HELLO..=crate::client::PONG)
        | (_, crate::server::WELCOME..=crate::server::ARENA) => Err(WireError::WrongDirection),
        _ => Err(WireError::UnknownOpcode),
    }
}

pub(crate) fn require_nonzero(values: &[u64]) -> Result<(), WireError> {
    if values.contains(&0) {
        return Err(WireError::InvalidIdentity);
    }
    Ok(())
}

pub(crate) fn require_bigint(values: &[u64]) -> Result<(), WireError> {
    if values.iter().any(|&value| value > i64::MAX as u64) {
        return Err(WireError::InvalidEconomy);
    }
    Ok(())
}

pub(crate) struct Reader<'a> {
    remaining: &'a [u8],
}

impl<'a> Reader<'a> {
    #[cfg(test)]
    pub(crate) fn over(remaining: &'a [u8]) -> Self {
        Self { remaining }
    }

    pub(crate) fn len(&self) -> usize {
        self.remaining.len()
    }

    pub(crate) fn take<T: DeserializeOwned + Serialize>(&mut self) -> Result<T, WireError> {
        let (value, remaining) =
            postcard::take_from_bytes::<T>(self.remaining).map_err(|error| match error {
                postcard::Error::DeserializeUnexpectedEnd => WireError::Truncated,
                _ => WireError::Malformed,
            })?;
        let used = self.remaining.len() - remaining.len();
        // Postcard may accept equivalent overlong varints. Keep the wire form
        // canonical by matching the exact bytes consumed for the fixed group.
        let mut scratch = [0; FIXED_GROUP_CAPACITY];
        let canonical =
            postcard::to_slice(&value, &mut scratch).map_err(|_| WireError::Malformed)?;
        if &*canonical != &self.remaining[..used] {
            return Err(WireError::NonCanonical);
        }
        self.remaining = remaining;
        Ok(value)
    }

    /// Raw bytes whose layout the caller checks, such as a row bitmap.
    pub(crate) fn take_bytes(&mut self, len: usize) -> Result<&[u8], WireError> {
        if len > self.remaining.len() {
            return Err(WireError::Truncated);
        }
        let (bytes, remaining) = self.remaining.split_at(len);
        self.remaining = remaining;
        Ok(bytes)
    }

    pub(crate) fn finish(self) -> Result<(), WireError> {
        if self.remaining.is_empty() {
            Ok(())
        } else {
            Err(WireError::TrailingBytes)
        }
    }

    pub(crate) fn text(&mut self, limit: usize) -> Result<String, WireError> {
        let size = usize::from(self.take::<u8>()?);
        if size > limit {
            return Err(WireError::Oversized);
        }
        let (text, remaining) = self
            .remaining
            .split_at_checked(size)
            .ok_or(WireError::Truncated)?;
        self.remaining = remaining;
        std::str::from_utf8(text)
            .map(str::to_owned)
            .map_err(|_| WireError::Malformed)
    }
}

pub(crate) struct Writer {
    bytes: Vec<u8>,
    limit: usize,
}

impl Writer {
    pub(crate) fn new(opcode: u8, limit: usize) -> Self {
        let bytes = vec![
            MAGIC[0],
            MAGIC[1],
            MAGIC[2],
            MAGIC[3],
            VERSION_MAJOR,
            VERSION_MINOR,
            opcode,
            0,
        ];
        Self { bytes, limit }
    }

    /// A part of a body written apart, before the values that precede it are known.
    pub(crate) fn detached(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
        }
    }

    pub(crate) fn append<T: Serialize>(&mut self, value: &T) -> Result<(), WireError> {
        let mut scratch = [0; FIXED_GROUP_CAPACITY];
        let body = postcard::to_slice(value, &mut scratch).map_err(|_| WireError::Malformed)?;
        if body.len() > self.limit - self.bytes.len() {
            return Err(WireError::Oversized);
        }
        self.bytes.extend_from_slice(body);
        Ok(())
    }

    pub(crate) fn append_bytes(&mut self, bytes: &[u8]) -> Result<(), WireError> {
        if bytes.len() > self.limit - self.bytes.len() {
            return Err(WireError::Oversized);
        }
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }

    pub(crate) fn finish(self) -> Vec<u8> {
        self.bytes
    }

    pub(crate) fn text(&mut self, text: &str) -> Result<(), WireError> {
        self.append(&u8::try_from(text.len()).map_err(|_| WireError::Oversized)?)?;
        if text.len() > self.limit - self.bytes.len() {
            return Err(WireError::Oversized);
        }
        self.bytes.extend_from_slice(text.as_bytes());
        Ok(())
    }
}
