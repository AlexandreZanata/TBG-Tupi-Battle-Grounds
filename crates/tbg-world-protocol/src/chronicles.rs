//! Wire 1.33 Chronicles of the Frontier (`ADR-0067`, `C007`): the quest journal one explorer
//! sees, the NPC markers and notices the server pushes, and the few intents a client may send.
//! The client never reports progress or rewards. It names a quest, an NPC or an interface
//! acknowledgement and the server decides; every id is a catalog id of at most 48 bytes.

use crate::{
    WireError,
    codec::{Reader, Writer},
};

/// Longest quest, NPC or title identifier on the wire.
pub const MAX_CHRONICLE_ID_BYTES: usize = 48;
/// Quests one explorer may hold open (`tbg_world_backend::quests::MAX_ACTIVE_QUESTS`).
pub const MAX_CHRONICLE_ACTIVE: usize = 24;
/// Objectives one quest may carry (six steps of six objectives).
pub const MAX_CHRONICLE_COUNTS: usize = 36;
/// Claimed quests, offers or closed ids one view may list.
pub const MAX_CHRONICLE_LIST: usize = 256;
pub const MAX_CHRONICLE_NOTICES: usize = 8;
pub const MAX_CHRONICLE_MARKERS: usize = 96;
pub const MAX_CHRONICLE_TRUST: usize = 64;
pub const MAX_CHRONICLE_TITLES: usize = 64;

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_CHRONICLE_ID_BYTES
        && id.as_bytes()[0].is_ascii_lowercase()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn check_id(id: &str) -> Result<(), WireError> {
    valid_id(id).then_some(()).ok_or(WireError::Malformed)
}

fn read_id(reader: &mut Reader<'_>) -> Result<String, WireError> {
    let id = reader.text(MAX_CHRONICLE_ID_BYTES)?;
    check_id(&id)?;
    Ok(id)
}

fn read_count(reader: &mut Reader<'_>, max: usize) -> Result<usize, WireError> {
    let count = usize::from(reader.take::<u16>()?);
    (count <= max)
        .then_some(count)
        .ok_or(WireError::InvalidCount)
}

fn write_ids(writer: &mut Writer, ids: &[String]) -> Result<(), WireError> {
    writer.append(&(ids.len() as u16))?;
    ids.iter().try_for_each(|id| writer.text(id))
}

fn read_ids(reader: &mut Reader<'_>, max: usize) -> Result<Vec<String>, WireError> {
    let count = read_count(reader, max)?;
    (0..count).map(|_| read_id(reader)).collect()
}

/// Interface acknowledgements the server cannot observe. They may only guard tiny rewards
/// (`ADR-0067` C-O04), so the client reporting them gains nothing worth forging.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChronicleUiAction {
    BagOpened = 1,
    JournalOpened = 2,
    MapOpened = 3,
    MountInspected = 4,
    ControlsRead = 5,
    CameraToggled = 6,
    TargetSelected = 7,
    WeaponReloaded = 8,
}

impl ChronicleUiAction {
    pub const ALL: [Self; 8] = [
        Self::BagOpened,
        Self::JournalOpened,
        Self::MapOpened,
        Self::MountInspected,
        Self::ControlsRead,
        Self::CameraToggled,
        Self::TargetSelected,
        Self::WeaponReloaded,
    ];

    pub fn from_wire(value: u8) -> Option<Self> {
        Self::ALL.get(usize::from(value).checked_sub(1)?).copied()
    }

    /// The objective target the quest catalog names for this acknowledgement.
    pub const fn target(self) -> &'static str {
        match self {
            Self::BagOpened => "bag_opened",
            Self::JournalOpened => "journal_opened",
            Self::MapOpened => "map_opened",
            Self::MountInspected => "mount_inspected",
            Self::ControlsRead => "controls_read",
            Self::CameraToggled => "camera_toggled",
            Self::TargetSelected => "target_selected",
            Self::WeaponReloaded => "weapon_reloaded",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChronicleAction {
    /// Request the whole journal.
    Inspect,
    /// Take an offered quest or contract.
    Accept {
        quest: String,
    },
    Abandon {
        quest: String,
    },
    /// Pin a quest to the HUD; `None` unpins.
    Track {
        quest: Option<String>,
    },
    /// Settle a ready quest. Quests with a turn-in NPC need the explorer beside it.
    Claim {
        quest: String,
    },
    /// Speak with a settlement NPC; counts for `interact_with_npc` objectives.
    Talk {
        npc: String,
    },
    /// Hand the items of open delivery objectives to an NPC.
    Deliver {
        npc: String,
    },
    Ui {
        action: ChronicleUiAction,
    },
    /// Drop the notices up to and including `seq` after showing them.
    Ack {
        seq: u32,
    },
}

impl ChronicleAction {
    pub(crate) fn validate(&self, revision: u64) -> Result<(), WireError> {
        if revision > i64::MAX as u64 {
            return Err(WireError::InvalidEconomy);
        }
        match self {
            Self::Inspect | Self::Ui { .. } | Self::Ack { .. } | Self::Track { quest: None } => {
                Ok(())
            }
            Self::Accept { quest: id }
            | Self::Abandon { quest: id }
            | Self::Claim { quest: id }
            | Self::Talk { npc: id }
            | Self::Deliver { npc: id }
            | Self::Track { quest: Some(id) } => check_id(id),
        }
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        match self {
            Self::Inspect => writer.append(&1u8),
            Self::Accept { quest } => {
                writer.append(&2u8)?;
                writer.text(quest)
            }
            Self::Abandon { quest } => {
                writer.append(&3u8)?;
                writer.text(quest)
            }
            Self::Track { quest } => {
                writer.append(&(4u8, quest.is_some()))?;
                quest.as_deref().map_or(Ok(()), |q| writer.text(q))
            }
            Self::Claim { quest } => {
                writer.append(&5u8)?;
                writer.text(quest)
            }
            Self::Talk { npc } => {
                writer.append(&6u8)?;
                writer.text(npc)
            }
            Self::Deliver { npc } => {
                writer.append(&7u8)?;
                writer.text(npc)
            }
            Self::Ui { action } => writer.append(&(8u8, *action as u8)),
            Self::Ack { seq } => writer.append(&(9u8, *seq)),
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        Ok(match reader.take::<u8>()? {
            1 => Self::Inspect,
            2 => Self::Accept {
                quest: read_id(reader)?,
            },
            3 => Self::Abandon {
                quest: read_id(reader)?,
            },
            4 => Self::Track {
                quest: if reader.take::<bool>()? {
                    Some(read_id(reader)?)
                } else {
                    None
                },
            },
            5 => Self::Claim {
                quest: read_id(reader)?,
            },
            6 => Self::Talk {
                npc: read_id(reader)?,
            },
            7 => Self::Deliver {
                npc: read_id(reader)?,
            },
            8 => Self::Ui {
                action: ChronicleUiAction::from_wire(reader.take()?)
                    .ok_or(WireError::InvalidOrdinal)?,
            },
            9 => Self::Ack {
                seq: reader.take()?,
            },
            _ => return Err(WireError::UnknownOpcode),
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChronicleResult {
    /// A view the server pushed on its own (login, progress, markers).
    Ready = 1,
    Applied = 2,
    Stale = 3,
    Conflict = 4,
    Locked = 5,
    NotOffered = 6,
    AlreadyActive = 7,
    AlreadyDone = 8,
    NotReady = 9,
    NotActive = 10,
    NotAbandonable = 11,
    TooFar = 12,
    MissingItems = 13,
    InventoryFull = 14,
    TooMany = 15,
    UnknownTarget = 16,
    Unavailable = 17,
}

impl ChronicleResult {
    const MAX: u8 = 17;

    pub fn from_wire(value: u8) -> Option<Self> {
        use ChronicleResult::*;
        const ALL: [ChronicleResult; 17] = [
            Ready,
            Applied,
            Stale,
            Conflict,
            Locked,
            NotOffered,
            AlreadyActive,
            AlreadyDone,
            NotReady,
            NotActive,
            NotAbandonable,
            TooFar,
            MissingItems,
            InventoryFull,
            TooMany,
            UnknownTarget,
            Unavailable,
        ];
        (1..=Self::MAX)
            .contains(&value)
            .then(|| ALL[usize::from(value) - 1])
    }
}

/// How the explorer entered the campaign (`ADR-0067` C-E01).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChronicleCampaign {
    /// An existing explorer: the campaign waits in the journal and at the NPCs.
    Optional = 0,
    /// A new explorer whose first quest was accepted on admission.
    Pending = 1,
    Started = 2,
}

impl ChronicleCampaign {
    pub fn from_wire(value: u8) -> Option<Self> {
        Some(match value {
            0 => Self::Optional,
            1 => Self::Pending,
            2 => Self::Started,
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChronicleStatus {
    Active = 1,
    /// Every objective met; the reward waits for the claim.
    Ready = 2,
}

/// One open quest occurrence. `counts` follows the objectives of the quest in catalog order
/// (steps first, then objectives within a step).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChronicleActiveRow {
    pub quest: String,
    /// `0` for a one-time quest; the server day or week for a contract.
    pub occurrence: u32,
    pub revision: u32,
    pub status: ChronicleStatus,
    pub counts: Vec<u16>,
}

/// A quest the explorer may accept now. `expires_unix` is the end of the contract period, or
/// `0` for a one-time quest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChronicleOfferRow {
    pub quest: String,
    pub expires_unix: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChronicleTrustRow {
    pub npc: String,
    pub percent: u8,
}

/// What floats over an NPC for this explorer. `0` clears the marker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChronicleMarkerRow {
    pub npc: String,
    /// `0` none, `1` grey `?` in progress, `2` blue `!` side, `3` red `!` perilous, `4` gold `!`
    /// campaign, `5` gold `?` ready, `6` green check done.
    pub marker: u8,
}

/// A one-shot message the client shows once. `kind`: `1` accepted, `2` progress, `3` step done,
/// `4` ready, `5` claimed (`data` coins), `6` abandoned, `7` expired, `8` trust (`data` percent).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChronicleNotice {
    pub seq: u32,
    pub kind: u8,
    pub quest: String,
    pub data: u32,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChroniclePeriods {
    /// The authority's clock (UNIX seconds) when the view was built. Countdowns to the period
    /// ends below advance from it, so a player's own clock never matters.
    pub now_unix: u32,
    pub day_end_unix: u32,
    pub week_end_unix: u32,
    /// Coins contracts already paid in the current periods.
    pub daily_paid: u32,
    pub weekly_paid: u32,
}

/// The private journal pushed on login, after every change a client could see, and on request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChroniclesView {
    /// Next revision required by a mutating intent.
    pub revision: u64,
    pub result: ChronicleResult,
    /// `true` replaces the whole journal; `false` patches it: `active` rows replace by quest id,
    /// `closed` ids leave the open list, `done` and `titles` only add, `trust` and `markers`
    /// replace by NPC, and `offers` is always the complete list.
    pub full: bool,
    pub campaign: ChronicleCampaign,
    /// The tracked quest in every view, full or patch: `None` means nothing is tracked.
    pub tracked: Option<String>,
    pub active: Vec<ChronicleActiveRow>,
    pub closed: Vec<String>,
    pub done: Vec<String>,
    pub offers: Vec<ChronicleOfferRow>,
    pub trust: Vec<ChronicleTrustRow>,
    pub titles: Vec<String>,
    pub markers: Vec<ChronicleMarkerRow>,
    pub notices: Vec<ChronicleNotice>,
    pub periods: ChroniclePeriods,
    /// The authoritative Tupi Coins balance after a claim paid coins; absent otherwise.
    pub wallet_balance: Option<u64>,
}

impl ChroniclesView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let ok_len = self.active.len() <= MAX_CHRONICLE_ACTIVE
            && self.closed.len() <= MAX_CHRONICLE_LIST
            && self.done.len() <= MAX_CHRONICLE_LIST
            && self.offers.len() <= MAX_CHRONICLE_LIST
            && self.trust.len() <= MAX_CHRONICLE_TRUST
            && self.titles.len() <= MAX_CHRONICLE_TITLES
            && self.markers.len() <= MAX_CHRONICLE_MARKERS
            && self.notices.len() <= MAX_CHRONICLE_NOTICES;
        if !ok_len || self.revision == 0 || self.revision > i64::MAX as u64 {
            return Err(WireError::InvalidCount);
        }
        let rows_ok = self.active.iter().all(|r| {
            valid_id(&r.quest) && r.revision > 0 && r.counts.len() <= MAX_CHRONICLE_COUNTS
        }) && self.offers.iter().all(|o| valid_id(&o.quest))
            && self
                .trust
                .iter()
                .all(|t| valid_id(&t.npc) && t.percent <= 100)
            && self
                .markers
                .iter()
                .all(|m| valid_id(&m.npc) && m.marker <= 6)
            && self
                .notices
                .iter()
                .all(|n| n.seq > 0 && (1..=8).contains(&n.kind) && valid_id(&n.quest));
        let ids_ok = self
            .closed
            .iter()
            .chain(&self.done)
            .chain(&self.titles)
            .chain(self.tracked.iter())
            .all(|id| valid_id(id));
        let order_ok = self.notices.windows(2).all(|w| w[0].seq < w[1].seq);
        (rows_ok && ids_ok && order_ok)
            .then_some(())
            .ok_or(WireError::Malformed)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.revision,
            self.result as u8,
            self.full,
            self.campaign as u8,
            self.periods.now_unix,
            self.periods.day_end_unix,
            self.periods.week_end_unix,
            self.periods.daily_paid,
            self.periods.weekly_paid,
            self.tracked.is_some(),
            self.wallet_balance,
        ))?;
        if let Some(tracked) = &self.tracked {
            w.text(tracked)?;
        }
        w.append(&(self.active.len() as u16))?;
        for row in &self.active {
            w.text(&row.quest)?;
            w.append(&(
                row.occurrence,
                row.revision,
                row.status as u8,
                row.counts.len() as u8,
            ))?;
            for count in &row.counts {
                w.append(count)?;
            }
        }
        write_ids(w, &self.closed)?;
        write_ids(w, &self.done)?;
        w.append(&(self.offers.len() as u16))?;
        for offer in &self.offers {
            w.text(&offer.quest)?;
            w.append(&offer.expires_unix)?;
        }
        w.append(&(self.trust.len() as u16))?;
        for row in &self.trust {
            w.text(&row.npc)?;
            w.append(&row.percent)?;
        }
        write_ids(w, &self.titles)?;
        w.append(&(self.markers.len() as u16))?;
        for row in &self.markers {
            w.text(&row.npc)?;
            w.append(&row.marker)?;
        }
        w.append(&(self.notices.len() as u16))?;
        for n in &self.notices {
            w.append(&(n.seq, n.kind))?;
            w.text(&n.quest)?;
            w.append(&n.data)?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (
            revision,
            result,
            full,
            campaign,
            now_unix,
            day_end_unix,
            week_end_unix,
            daily_paid,
            weekly_paid,
            has_tracked,
            wallet_balance,
        ): (
            u64,
            u8,
            bool,
            u8,
            u32,
            u32,
            u32,
            u32,
            u32,
            bool,
            Option<u64>,
        ) = r.take()?;
        let tracked = if has_tracked { Some(read_id(r)?) } else { None };
        let active_count = read_count(r, MAX_CHRONICLE_ACTIVE)?;
        let mut active = Vec::with_capacity(active_count);
        for _ in 0..active_count {
            let quest = read_id(r)?;
            let (occurrence, quest_revision, status, counts_len): (u32, u32, u8, u8) = r.take()?;
            if usize::from(counts_len) > MAX_CHRONICLE_COUNTS {
                return Err(WireError::InvalidCount);
            }
            let status = match status {
                1 => ChronicleStatus::Active,
                2 => ChronicleStatus::Ready,
                _ => return Err(WireError::InvalidOrdinal),
            };
            let counts = (0..counts_len)
                .map(|_| r.take::<u16>())
                .collect::<Result<_, _>>()?;
            active.push(ChronicleActiveRow {
                quest,
                occurrence,
                revision: quest_revision,
                status,
                counts,
            });
        }
        let closed = read_ids(r, MAX_CHRONICLE_LIST)?;
        let done = read_ids(r, MAX_CHRONICLE_LIST)?;
        let offer_count = read_count(r, MAX_CHRONICLE_LIST)?;
        let mut offers = Vec::with_capacity(offer_count);
        for _ in 0..offer_count {
            offers.push(ChronicleOfferRow {
                quest: read_id(r)?,
                expires_unix: r.take()?,
            });
        }
        let trust_count = read_count(r, MAX_CHRONICLE_TRUST)?;
        let mut trust = Vec::with_capacity(trust_count);
        for _ in 0..trust_count {
            trust.push(ChronicleTrustRow {
                npc: read_id(r)?,
                percent: r.take()?,
            });
        }
        let titles = read_ids(r, MAX_CHRONICLE_TITLES)?;
        let marker_count = read_count(r, MAX_CHRONICLE_MARKERS)?;
        let mut markers = Vec::with_capacity(marker_count);
        for _ in 0..marker_count {
            markers.push(ChronicleMarkerRow {
                npc: read_id(r)?,
                marker: r.take()?,
            });
        }
        let notice_count = read_count(r, MAX_CHRONICLE_NOTICES)?;
        let mut notices = Vec::with_capacity(notice_count);
        for _ in 0..notice_count {
            let (seq, kind): (u32, u8) = r.take()?;
            notices.push(ChronicleNotice {
                seq,
                kind,
                quest: read_id(r)?,
                data: r.take()?,
            });
        }
        let view = Self {
            revision,
            result: ChronicleResult::from_wire(result).ok_or(WireError::InvalidOrdinal)?,
            full,
            campaign: ChronicleCampaign::from_wire(campaign).ok_or(WireError::InvalidOrdinal)?,
            tracked,
            active,
            closed,
            done,
            offers,
            trust,
            titles,
            markers,
            notices,
            periods: ChroniclePeriods {
                now_unix,
                day_end_unix,
                week_end_unix,
                daily_paid,
                weekly_paid,
            },
            wallet_balance,
        };
        view.validate()?;
        Ok(view)
    }
}
