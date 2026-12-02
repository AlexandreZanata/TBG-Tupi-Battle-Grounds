//! Versioned gameplay definitions and validated region geometry access.

mod entity;
mod region;

pub use entity::{
    AttackDefinition, AttackTuning, CreatureDefinition, CreatureTuning, EvolutionStage,
    MountDefinition, RewardDefinition, RiderDefinition, StableMountDefinition, WeaponDefinition,
};
pub(super) use region::RegionSource;
pub use region::{
    PadRole, PassageDefinition, PlazaDefinition, RegionDefinition, StructureDefinition,
    StructureKind,
};
