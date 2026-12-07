//! Pure combat inputs, outcomes and life-local state.

use crate::{ClientSeq, ControlLease, CreatureLifetime, EntityHandle, Tick};

/// What an entity is visibly doing (ADR-0025), so every viewer animates the
/// same strike, windup or charge at the same tick.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EntityAction {
    #[default]
    None,
    Strike,
    Windup,
    Charge,
    /// The rider climbs onto its mount (ADR-0027).
    Mounting,
    /// The rider climbs down from its mount (ADR-0027).
    Dismounting,
    /// The rider fires the Besta Tupi crossbow (ADR-0028).
    Shoot,
    /// The rider reloads the Besta Tupi crossbow (ADR-0028).
    Reload,
    /// Mounted dinosaur melee attack and rider weapon shot fired simultaneously.
    DualAttack,
    Working,
    Stomp,
    Bite,
    TailSweep,
}

/// Whether an attack candidate is a mounted melee strike or a ranged weapon shot (ADR-0028).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum AttackKind {
    #[default]
    Melee,
    Ranged,
}

/// One ordered combat action submitted for resolution on a region tick (ADR-0028).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CombatAction {
    pub candidate: AttackCandidate,
    pub kind: AttackKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntityLife {
    Live,
    Returning,
    Defeated,
    /// A mount waiting where its rider dismounted; never a target (ADR-0027).
    Parked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttackCandidate {
    pub lease: ControlLease,
    pub seq: ClientSeq,
    pub target: EntityHandle,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AttackOutcome {
    Applied,
    UnknownTarget,
    RuleRejected,
    Busy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AttackResult {
    pub candidate: AttackCandidate,
    pub outcome: AttackOutcome,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DefeatEvent {
    pub lease: ControlLease,
    pub lifetime: CreatureLifetime,
    pub species: String,
    pub position: crate::Position,
    pub encounter: bool,
    /// The defeated individual's level; zero for the encounter creature (ADR-0035).
    pub level: u16,
    /// The level's multiplier of the species' drop chance, applied by the loot roll.
    pub drop_bps: u16,
    /// The final drop chance never exceeds this percentage.
    pub drop_ceiling: u8,
    /// Authoritative risk tier where the creature was defeated (`ADR-0057`).
    pub risk: crate::RiskTier,
}

impl DefeatEvent {
    pub const NEUTRAL_DROP_BPS: u16 = 10_000;
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub(crate) struct Vitals {
    pub hp: u16,
    pub max_hp: u16,
    pub next_attack: Tick,
    pub next_melee: Tick,
    pub locked_until: Tick,
    pub respawn_at: Option<Tick>,
    pub pvp_tag_until: Tick,
    pub spawn_shield_until: Tick,
    pub defeated_in_pvp: bool,
    pub returning: bool,
}

impl Vitals {
    pub fn new(max_hp: u16) -> Self {
        Self {
            hp: max_hp,
            max_hp,
            next_attack: Tick::ZERO,
            next_melee: Tick::ZERO,
            locked_until: Tick::ZERO,
            respawn_at: None,
            pvp_tag_until: Tick::ZERO,
            spawn_shield_until: Tick::ZERO,
            defeated_in_pvp: false,
            returning: false,
        }
    }

    pub fn life(self) -> EntityLife {
        if self.hp == 0 {
            EntityLife::Defeated
        } else if self.returning {
            EntityLife::Returning
        } else {
            EntityLife::Live
        }
    }

    pub fn passage_allowed(self, tick: Tick) -> bool {
        self.hp > 0 && tick >= self.locked_until
    }
}

pub(crate) fn after(tick: Tick, ticks: u16) -> Option<Tick> {
    tick.get().checked_add(u64::from(ticks)).map(Tick::new)
}

pub(crate) fn elapsed(tick: Tick, from: Tick, interval: u16) -> bool {
    tick.get().saturating_sub(from.get()) >= u64::from(interval)
}
