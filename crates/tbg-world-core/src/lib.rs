//! Pure fixed-tick domain simulation and checked Origins content.

#![forbid(unsafe_code)]

pub mod appearance;
pub mod climate;
pub mod collision;
mod combat;
pub mod contact;
pub mod content;
pub mod discovery;
mod entity;
pub mod genetics;
/// Carriage may be empty after an outpost deposit.
pub const NO_WEAPON: u8 = u8::MAX;
mod identity;
mod movement;
pub mod navigation;
mod player_identity;
mod region;
mod rider_aim;
mod rng;
mod spatial;
mod stamina;
mod world;

pub use appearance::{
    APPEARANCE_BYTES, APPEARANCE_SCHEMA, AppearanceError, AppearanceLimits, BodyFrame,
    CharacterAppearance,
};
pub use collision::{
    BODY_MARGIN_CM, BodyCollider, CollisionCategory, clear_of_bodies, point_clear_of_bodies,
    sweep_and_slide,
};
pub use combat::{
    AttackCandidate, AttackKind, AttackOutcome, AttackResult, CombatAction, DefeatEvent,
    EntityAction, EntityLife,
};
pub use content::{
    CaravanConfig, ChatConfig, ExpiryPolicy, LawlessConfig, LawlessFlags, RiskPolicy, RiskTier,
    WorldEventConfig,
};
pub use discovery::{
    ChartCost, DISCOVERY_CELL_CM, DISCOVERY_RADIUS_CM, DiscoveryGrid, MAX_DISCOVERY_BYTES,
    MAX_DISCOVERY_REGIONS, chart_cost_for,
};
pub use entity::{ControlLease, CreatureLifetime, EntityView, MountLedger, SessionBinding};
pub use identity::{
    CharacterId, CharacterRevision, ClientSeq, EntityGeneration, EntityHandle, EntityId,
    IngressOrder, RegionEpoch, RegionId, RegionRunId, SessionGeneration, SpawnOrdinal, Tick,
    WorldId,
};
pub use movement::{
    Direction, Facing, MAX_STEP_CM, MovePose, MoveProfile, Position, TICK_DURATION_MS,
    TICKS_PER_SECOND, step_movement, step_movement_with,
};
pub use player_identity::{PlayerIdentity, PlayerIdentityError, suggest_player_id};
pub use region::{
    AGGRESSION_TICKS, BANDIT_CAP_TICKS, BANDIT_KILL_TICKS, BANDIT_TICKS, FUGITIVE_TICKS,
    INITIATOR_TAG_TICKS, OUTSIDER_TICKS, Reputation, Standing, VIGILANTE_TICKS,
};
pub use region::{
    ArenaEntrant, ArenaEvent, ArenaInvite, ArenaRefusal, ArenaStatus, BoutKind, BoutPhase,
    BoutRecord, BoutView, FighterView, Knockout, MAX_BOUTS, MAX_INCOMING_INVITES, MAX_INVITES,
};
pub use region::{
    ArmedWeapon, CharacterReservation, EncounterEvent, LoadoutCommand, MAX_ARMED,
    MAX_CHARACTERS_PER_REGION, MAX_ENTITIES_PER_REGION, MountGrowth, MountIndividual, MountPreview,
    MovementResult, OwnedMountView, PassageEntry, RegionState, RideCommand, RosterEntry,
    StepResult, UNARMED, ViewCandidates, WeaponProfile, upgraded_damage,
};
pub use region::{
    BODY_SLOT, GEAR_SPEED_MAX_BPS, GEAR_SPEED_MIN_BPS, GearModifiers, GearPiece, MAX_GEAR_SLOTS,
    SADDLE_SLOT, gear_totals, with_gear,
};
pub use region::{
    DEFAULT_HUMAN_HP, HumanVitals, INCAPACITATION_WEAR_PERCENT, LifeEvent, MountHealth,
    PVE_DEATH_WEAR_PERCENT, PVP_DEATH_WEAR_PERCENT,
};
pub use region::{
    MAX_WEAR_SLOTS, OutfitTotals, WEAR_DEFENSE_MAX, WEAR_HP_MAX, WEAR_SPEED_MAX_BPS,
    WEAR_SPEED_MIN_BPS, WearModifiers, WornPiece, outfit_totals, walking_step,
};
pub use rider_aim::mounted_shot_in_arc;
pub use rng::SimulationRng;
pub use spatial::{CELL_SIDE_CM, Cell, ENTER_RADIUS_CM, EXIT_RADIUS_CM};
pub use stamina::{MAX_STAMINA, Pace, RunRules, Runner, RunnerRules, Stamina};
pub use world::{ArenaRequest, PassageDestination, RegionActivation, WorldError, WorldState};
