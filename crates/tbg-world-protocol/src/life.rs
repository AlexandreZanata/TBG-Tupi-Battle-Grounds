//! ECO06 wire 1.19: the recipient's own life and record. The life view carries the explorer's
//! and every owned dinosaur's health, the healing cooldowns, the criminal record, the loot of
//! defeats the recipient won and the summary of its last death; the wanted board pages the
//! bandits without any position. Requests recover a fallen dinosaur at the stable, use a
//! consumable, claim loot or read a page of the board. Other players only see the standing
//! bits of a row.
use serde::{Deserialize, Serialize};

use crate::{
    WireError,
    codec::{Reader, Writer},
    stable::MAX_STABLE_ROWS,
    workshop::key,
};

pub const MAX_LOOT_OFFERS: usize = 4;
pub const MAX_LOOT_GOODS: usize = 10;
pub const MAX_WANTED_ROWS: usize = 10;
pub const MAX_WANTED_NAME: usize = 32;
/// Number of public justice statuses (0 Citizen, 1 Vigilante, 2 Outsider, 3 Fugitive, 4 Bandit).
pub const REPUTATION_COUNT: usize = 5;
/// Server-defined sRGB nameplate colors indexed by `Reputation` wire code (`0..=4`, ADR-0063).
pub type NameplatePalette = [[u8; 3]; REPUTATION_COUNT];

/// Row `standing` (wire 1.31, ADR-0063):
/// - bits 0..=4 (`STANDING_STATUS_MASK`): compact status code `0..=7`:
///   `0` Citizen, `1` Vigilante, `2` Outsider, `3` Fugitive, `4..=7` Bandit notoriety `1..=4`.
/// - bit 5 (`STANDING_INITIATOR`): in combat as the initiator.
/// - bits 6..=7 (`STANDING_CARGO_SHIFT`): 2-bit mount cargo visual tier (`0..=3`, ADR-0057).
pub const STANDING_STATUS_MASK: u8 = 0x1f;
pub const STANDING_MAX_STATUS: u8 = 7;
pub const STANDING_CITIZEN: u8 = 0;
pub const STANDING_VIGILANTE: u8 = 1;
pub const STANDING_OUTSIDER: u8 = 2;
pub const STANDING_FUGITIVE: u8 = 3;
pub const STANDING_BANDIT_BASE: u8 = 3;
pub const STANDING_INITIATOR: u8 = 1 << 5;

/// Pack `(reputation_code 0..=4, notoriety 0..=4)` into the 5-bit `EntityRow.standing` status code.
pub const fn encode_standing_status(reputation: u8, notoriety: u8) -> Option<u8> {
    match (reputation, notoriety) {
        (0, 0) => Some(STANDING_CITIZEN),
        (1, 0) => Some(STANDING_VIGILANTE),
        (2, 0) => Some(STANDING_OUTSIDER),
        (3, 0) => Some(STANDING_FUGITIVE),
        (4, 1..=4) => Some(STANDING_BANDIT_BASE + notoriety),
        _ => None,
    }
}

/// Unpack `EntityRow.standing` bits 0..=4 into `(reputation_code 0..=4, notoriety 0..=4)`.
/// Rejects reserved status codes `8..=31`.
pub const fn decode_standing_status(standing: u8) -> Option<(u8, u8)> {
    match standing & STANDING_STATUS_MASK {
        0 => Some((0, 0)),
        1 => Some((1, 0)),
        2 => Some((2, 0)),
        3 => Some((3, 0)),
        code @ 4..=7 => Some((4, code - STANDING_BANDIT_BASE)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LifeAction {
    Inspect,
    /// Stand a fallen dinosaur up at Casa da Montaria (the free basic recovery).
    RecoverMount {
        mount: u64,
    },
    /// Use the consumable at position `slot` of the field inventory's stacks (slot order) on
    /// the explorer (`mount` 0) or a standing dinosaur.
    Consume {
        slot: u8,
        mount: u64,
    },
    /// Take the goods of a defeat the recipient won.
    ClaimLoot {
        loot: u64,
    },
    /// One page of the wanted board.
    Wanted {
        page: u8,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum LifeResult {
    Ready,
    Applied,
    /// The revision is not the next one: refresh first.
    Stale,
    /// The revision was used by a different request.
    Conflict,
    /// Not the recipient's dinosaur, item or loot.
    NotOwned,
    /// Already whole, or not fallen.
    NotNeeded,
    /// That kind of healing is cooling down.
    Cooldown,
    /// Healing waits until the explorer is out of combat.
    InCombat,
    /// The fallen dinosaur still needs time before the stable can recover it.
    Recovering,
    /// The item does not heal this kind of body (or is no consumable).
    WrongTarget,
    /// Away from the service, defeated, mid-transfer or busy.
    Unavailable,
    /// The explorer's reputation bars this service.
    Restricted,
    /// The loot went back to its owner.
    Expired,
    InventoryFull,
}

/// One owned dinosaur's health.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MountLife {
    pub instance: u64,
    pub mount_ref: u16,
    pub hp: u16,
    pub max_hp: u16,
    pub incapacitated: bool,
    /// Seconds before the stable can recover it; 0 when it can (or it stands).
    pub recover_in_s: u16,
}

/// The recipient's criminal record.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Record {
    /// 0 Citizen, 1 Vigilante, 2 Outsider, 3 Fugitive, 4 Bandit (ADR-0063).
    pub reputation: u8,
    /// 0 none, 1 Procurado, 2 Perigoso, 3 Criminoso habitual, 4 Fora da lei (Bandit only).
    pub notoriety: u8,
    pub remaining_s: u32,
    /// Seconds left in combat (no clean logout, no safe haven).
    pub combat_s: u8,
    pub illegal_kills: u32,
    pub justice_kills: u32,
    pub pvp_deaths: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootGood {
    pub item_id: String,
    pub qty: u16,
}

/// Goods held in escrow for the recipient, who won the fight, until `expires_in_s`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LootOffer {
    pub loot: u64,
    pub expires_in_s: u8,
    pub goods: Vec<LootGood>,
}

/// What the recipient's last death cost.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeathSummary {
    pub life: u32,
    /// The other explorer's name; empty for the wild.
    pub by: String,
    pub lost: Vec<LootGood>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LifeView {
    pub epoch: u64,
    /// The revision the next recovery, consumption or claim must name.
    pub revision: u64,
    pub result: LifeResult,
    pub human_hp: u16,
    pub human_max: u16,
    pub life: u32,
    /// The ridden or selected dinosaur, else 0.
    pub active_mount: u64,
    pub mounts: Vec<MountLife>,
    pub human_ready_s: u16,
    pub mount_ready_s: u16,
    /// Seconds left of the protection a recent PvP death gives the recipient's goods.
    pub protected_s: u16,
    pub record: Record,
    pub loot: Vec<LootOffer>,
    pub death: Option<DeathSummary>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WantedRow {
    pub name: String,
    pub notoriety: u8,
    pub remaining_s: u32,
    /// The region the bandit was last seen in, by public region id; never a position.
    pub last_region: u16,
    pub illegal_kills: u32,
    pub online: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WantedView {
    pub epoch: u64,
    pub page: u8,
    pub pages: u8,
    pub rows: Vec<WantedRow>,
}

impl LifeAction {
    pub(crate) fn validate(self, revision: u64) -> Result<(), WireError> {
        let valid = match self {
            Self::Inspect | Self::Wanted { .. } => true,
            Self::RecoverMount { mount } => mount > 0 && revision > 0,
            Self::Consume { .. } => revision > 0,
            Self::ClaimLoot { loot } => loot > 0 && revision > 0,
        };
        (valid && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

fn goods_ok(goods: &[LootGood]) -> bool {
    goods.len() <= MAX_LOOT_GOODS && goods.iter().all(|g| key(&g.item_id) && g.qty > 0)
}

fn record_ok(r: &Record) -> bool {
    r.reputation <= 4 && r.notoriety <= 4 && (r.reputation == 4 || r.notoriety == 0)
}

impl LifeView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let mounts = self.mounts.len() <= MAX_STABLE_ROWS
            && self
                .mounts
                .iter()
                .all(|m| m.instance > 0 && m.mount_ref > 0 && m.max_hp > 0 && m.hp <= m.max_hp)
            && self.mounts.iter().all(|m| !m.incapacitated || m.hp == 0);
        let loot = self.loot.len() <= MAX_LOOT_OFFERS
            && self.loot.iter().all(|o| o.loot > 0 && goods_ok(&o.goods));
        let death = self
            .death
            .as_ref()
            .is_none_or(|d| d.by.len() <= MAX_WANTED_NAME && goods_ok(&d.lost));
        let valid = self.epoch > 0
            && self.revision > 0
            && self.revision <= i64::MAX as u64
            && self.human_max > 0
            && self.human_hp <= self.human_max
            && mounts
            && loot
            && death
            && record_ok(&self.record);
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(self.epoch, self.revision, self.result))?;
        w.append(&(self.human_hp, self.human_max, self.life, self.active_mount))?;
        w.append(&(self.human_ready_s, self.mount_ready_s, self.protected_s))?;
        let r = self.record;
        w.append(&(r.reputation, r.notoriety, r.remaining_s, r.combat_s))?;
        w.append(&(r.illegal_kills, r.justice_kills, r.pvp_deaths))?;
        w.append(&(self.mounts.len() as u8))?;
        for m in &self.mounts {
            w.append(&(
                m.instance,
                m.mount_ref,
                m.hp,
                m.max_hp,
                m.incapacitated,
                m.recover_in_s,
            ))?;
        }
        w.append(&(self.loot.len() as u8))?;
        for o in &self.loot {
            w.append(&(o.loot, o.expires_in_s))?;
            goods(w, &o.goods)?;
        }
        match &self.death {
            None => w.append(&false),
            Some(d) => {
                w.append(&(true, d.life))?;
                w.append(&d.by)?;
                goods(w, &d.lost)
            }
        }
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, revision, result) = r.take()?;
        let (human_hp, human_max, life, active_mount) = r.take()?;
        let (human_ready_s, mount_ready_s, protected_s) = r.take()?;
        let (reputation, notoriety, remaining_s, combat_s) = r.take()?;
        let (illegal_kills, justice_kills, pvp_deaths) = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut mounts = Vec::with_capacity(count);
        for _ in 0..count {
            let (instance, mount_ref, hp, max_hp, incapacitated, recover_in_s) = r.take()?;
            mounts.push(MountLife {
                instance,
                mount_ref,
                hp,
                max_hp,
                incapacitated,
                recover_in_s,
            });
        }
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_LOOT_OFFERS {
            return Err(WireError::InvalidCount);
        }
        let mut loot = Vec::with_capacity(count);
        for _ in 0..count {
            let (id, expires_in_s) = r.take()?;
            loot.push(LootOffer {
                loot: id,
                expires_in_s,
                goods: read_goods(r)?,
            });
        }
        let death = if r.take::<bool>()? {
            let life = r.take()?;
            let by = r.take()?;
            Some(DeathSummary {
                life,
                by,
                lost: read_goods(r)?,
            })
        } else {
            None
        };
        Ok(Self {
            epoch,
            revision,
            result,
            human_hp,
            human_max,
            life,
            active_mount,
            mounts,
            human_ready_s,
            mount_ready_s,
            protected_s,
            record: Record {
                reputation,
                notoriety,
                remaining_s,
                combat_s,
                illegal_kills,
                justice_kills,
                pvp_deaths,
            },
            loot,
            death,
        })
    }
}

fn goods(w: &mut Writer, list: &[LootGood]) -> Result<(), WireError> {
    w.append(&(list.len() as u8))?;
    list.iter().try_for_each(|g| {
        w.append(&g.qty)?;
        w.append(&g.item_id)
    })
}

fn read_goods(r: &mut Reader<'_>) -> Result<Vec<LootGood>, WireError> {
    let count = usize::from(r.take::<u8>()?);
    if count > MAX_LOOT_GOODS {
        return Err(WireError::InvalidCount);
    }
    (0..count)
        .map(|_| {
            let qty = r.take()?;
            Ok(LootGood {
                qty,
                item_id: r.take()?,
            })
        })
        .collect()
}

impl WantedView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let valid = self.epoch > 0
            && self.rows.len() <= MAX_WANTED_ROWS
            && (self.pages == 0 || self.page < self.pages)
            && self.rows.iter().all(|row| {
                !row.name.is_empty() && row.name.len() <= MAX_WANTED_NAME && row.notoriety <= 4
            });
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(self.epoch, self.page, self.pages))?;
        w.append(&(self.rows.len() as u8))?;
        for row in &self.rows {
            w.append(&(
                row.notoriety,
                row.remaining_s,
                row.last_region,
                row.illegal_kills,
                row.online,
            ))?;
            w.append(&row.name)?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, page, pages) = r.take()?;
        let count = usize::from(r.take::<u8>()?);
        if count > MAX_WANTED_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            let (notoriety, remaining_s, last_region, illegal_kills, online) = r.take()?;
            rows.push(WantedRow {
                name: r.take()?,
                notoriety,
                remaining_s,
                last_region,
                illegal_kills,
                online,
            });
        }
        Ok(Self {
            epoch,
            page,
            pages,
            rows,
        })
    }
}
