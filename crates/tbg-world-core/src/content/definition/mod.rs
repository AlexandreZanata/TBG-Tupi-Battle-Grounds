//! Versioned gameplay definitions and validated region geometry access.

mod arena;
mod entity;
mod map;
mod region;
mod road;
pub use arena::{
    ArenaDefinition, ArenaField, ArenaPoint, ArenaTuning, DuelMarks, MAX_DUEL_MARKS,
    PREPARATION_POINTS,
};
pub use map::{MAX_MAP_PLACES, MapPalette, MapPlace};
pub(in crate::content) use map::{MAX_RED_ZONES, MAX_SAFE_ZONES};
pub(in crate::content) use road::bind_explorer_roads;

pub use entity::{
    AttackDefinition, AttackTuning, CreatureDefinition, CreatureTuning, EvolutionStage,
    MountDefinition, RewardDefinition, RiderDefinition, StableMountDefinition, WeaponDefinition,
};
pub(super) use region::RegionSource;
pub use region::{
    PadRole, PassageDefinition, PassageKind, PlazaDefinition, RegionBiome, RegionDefinition,
    StructureDefinition, StructureKind,
};
