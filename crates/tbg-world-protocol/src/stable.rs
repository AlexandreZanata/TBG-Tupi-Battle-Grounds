//! The recipient's own mounts and what each one has earned (ADR-0031), bounded before allocation.
use crate::{
    WireError,
    codec::{Reader, Writer},
};

/// The starter line plus the sixteen Casa da Montaria entries a catalog may define.
pub const MAX_STABLE_ROWS: usize = 17;

/// One mount of the recipient: its public definition ordinal and its own experience.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MountExperience {
    pub mount_ref: u16,
    pub experience: u32,
}

/// One owned dinosaur as an individual (ADR-0035). Every value is the authority's; the
/// client only shows it. The birth seed never travels.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct MountInstanceRow {
    /// The permanent `MountInstanceId`, also the public registry number.
    pub instance_id: u64,
    pub mount_ref: u16,
    pub level: u16,
    /// Experience earned toward the next level, and that level's full cost.
    pub earned: u32,
    pub to_next: u32,
    /// Vitality, strength, resistance, agility (0..=100 each).
    pub genes: [u8; 4],
    pub quality_bps: u16,
    /// 0 common, 1 uncommon, 2 rare, 3 legendary, 4 mythic.
    pub rarity: u8,
    pub max_hp: u16,
    pub damage: u16,
    pub defense: u16,
    pub step_cm: u8,
    /// Bit 0: ridden now. Bit 1: wears its saddle.
    pub flags: u8,
}

pub const INSTANCE_ACTIVE: u8 = 1;
pub const INSTANCE_SADDLED: u8 = 2;

impl MountInstanceRow {
    fn validate(&self) -> Result<(), WireError> {
        if self.instance_id == 0
            || self.mount_ref == 0
            || self.level == 0
            || self.genes.iter().any(|gene| *gene > 100)
            || self.quality_bps > 10_000
            || self.rarity > 4
            || !(1..=10_000).contains(&self.max_hp)
            || self.defense > 300
            || self.step_cm == 0
            || self.flags > 3
        {
            return Err(WireError::InvalidOrdinal);
        }
        Ok(())
    }
}

/// Private to the recipient. An owned mount is listed even before it earns any experience.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StableView {
    pub mounts: Vec<MountExperience>,
    /// The recipient's dinosaurs, in increasing instance order (1.14).
    pub individuals: Vec<MountInstanceRow>,
}

impl StableView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        if self.mounts.len() > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut previous = 0;
        for row in &self.mounts {
            if row.mount_ref <= previous {
                return Err(WireError::InvalidOrdinal);
            }
            previous = row.mount_ref;
        }
        if self.individuals.len() > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut last = 0;
        for row in &self.individuals {
            row.validate()?;
            if row.instance_id <= last {
                return Err(WireError::InvalidOrdinal);
            }
            last = row.instance_id;
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        let count = u8::try_from(self.mounts.len()).map_err(|_| WireError::InvalidCount)?;
        writer.append(&count)?;
        for row in &self.mounts {
            writer.append(&(row.mount_ref, row.experience))?;
        }
        let count = u8::try_from(self.individuals.len()).map_err(|_| WireError::InvalidCount)?;
        writer.append(&count)?;
        for row in &self.individuals {
            writer.append(&(
                row.instance_id,
                row.mount_ref,
                row.level,
                row.earned,
                row.to_next,
            ))?;
            writer.append(&(row.genes, row.quality_bps, row.rarity))?;
            writer.append(&(row.max_hp, row.damage, row.defense, row.step_cm, row.flags))?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader) -> Result<Self, WireError> {
        let count: u8 = reader.take()?;
        if usize::from(count) > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut mounts = Vec::with_capacity(count.into());
        for _ in 0..count {
            let (mount_ref, experience) = reader.take()?;
            mounts.push(MountExperience {
                mount_ref,
                experience,
            });
        }
        let count: u8 = reader.take()?;
        if usize::from(count) > MAX_STABLE_ROWS {
            return Err(WireError::InvalidCount);
        }
        let mut individuals = Vec::with_capacity(count.into());
        for _ in 0..count {
            let (instance_id, mount_ref, level, earned, to_next) = reader.take()?;
            let (genes, quality_bps, rarity) = reader.take()?;
            let (max_hp, damage, defense, step_cm, flags) = reader.take()?;
            individuals.push(MountInstanceRow {
                instance_id,
                mount_ref,
                level,
                earned,
                to_next,
                genes,
                quality_bps,
                rarity,
                max_hp,
                damage,
                defense,
                step_cm,
                flags,
            });
        }
        Ok(Self {
            mounts,
            individuals,
        })
    }
}
