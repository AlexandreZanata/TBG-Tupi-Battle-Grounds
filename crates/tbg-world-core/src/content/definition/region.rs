//! Validated region layout, structures, spawn pads, water, and passages (`ADR-0029`).

use serde::Deserialize;

use super::super::fauna::{MAX_SPECIES, MAX_TERRITORIES, SpeciesDefinition, TerritoryDefinition};
use super::super::geometry::{Area, Bounds};
use super::super::limited_vec;
use crate::{CharacterId, Position};

/// ADR-0070 raised 128 to 192 for the coliseum's staircase rings (proposed).
pub(in crate::content) const MAX_OBSTACLES: usize = 192;
pub(in crate::content) const MAX_SPAWN_PADS: usize = 24;
pub(in crate::content) const MAX_PASSAGES: usize = 8;
pub(in crate::content) const MAX_WATER: usize = 16;
pub(in crate::content) const MAX_STRUCTURES: usize = 192;
pub(in crate::content) const MAX_EXPANSION_PLOTS: usize = 8;

/// High-level surface and flora biome authored on a region (`ADR-0065`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RegionBiome {
    #[default]
    Frontier,
    Scorched,
    SandDesert,
    FrozenDesert,
}

/// Whether a passage crosses an ancestral portal monument or an open direct road (`ADR-0065`).
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PassageKind {
    #[default]
    Portal,
    Road,
}

fn default_scale_pct() -> u16 {
    100
}

/// Declarative settlement structure role (ADR-0029): lets regions place
/// buildings, fences, gateways and props through content JSON alone.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StructureKind {
    Building,
    Fence,
    Gate,
    Prop,
    /// A fenced yard whose footprint is its own obstacle: pens, rings and reserved plots (ADR-0051).
    Enclosure,
}

/// One declarative static structure anchored to an authoritative obstacle or
/// outer backdrop (ADR-0029). Coordinates stay integer centimeters/degrees so
/// `tbg-world-core` remains strictly float-free.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructureDefinition {
    pub(in crate::content) id: String,
    pub(in crate::content) asset_id: String,
    pub(in crate::content) kind: StructureKind,
    pub(in crate::content) x_cm: i32,
    pub(in crate::content) z_cm: i32,
    #[serde(default)]
    pub(in crate::content) yaw_deg: i16,
    #[serde(default = "default_scale_pct")]
    pub(in crate::content) scale_pct: u16,
    #[serde(default)]
    pub(in crate::content) footprint: Option<Bounds>,
}

impl StructureDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn asset_id(&self) -> &str {
        &self.asset_id
    }
    pub fn kind(&self) -> StructureKind {
        self.kind
    }
    pub fn position(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }
    pub fn yaw_deg(&self) -> i16 {
        self.yaw_deg
    }
    pub fn scale_pct(&self) -> u16 {
        self.scale_pct
    }
    pub fn footprint(&self) -> Option<Bounds> {
        self.footprint
    }
}

/// Central settlement plaza surface definition (ADR-0029).
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlazaDefinition {
    pub(in crate::content) x_cm: i32,
    pub(in crate::content) z_cm: i32,
    pub(in crate::content) radius_cm: i32,
}

impl PlazaDefinition {
    pub fn center(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }
    pub fn radius_cm(&self) -> i32 {
        self.radius_cm
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionSource {
    #[serde(default)]
    pub(in crate::content) online_id: Option<u64>,
    #[serde(default)]
    pub(in crate::content) pt_br: Option<String>,
    #[serde(default)]
    pub(in crate::content) en_us: Option<String>,
    pub(in crate::content) schema_version: u16,
    pub(in crate::content) id: String,
    #[serde(default)]
    pub(in crate::content) biome: RegionBiome,
    pub(in crate::content) bounds: Bounds,
    /// Placement of this sector in the island atlas, in centimeters.
    #[serde(default)]
    pub(in crate::content) world_origin: WorldOrigin,
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, {super::MAX_SAFE_ZONES}>"
    )]
    pub(in crate::content) safe_zones: Vec<Bounds>,
    /// Portal arrival sanctuary corridors protecting arriving players from camping (`ADR-0057`).
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, {super::MAX_SAFE_ZONES}>"
    )]
    pub(in crate::content) arrival_sanctuaries: Vec<Bounds>,
    /// High-risk Lawless Red zones (`ADR-0057`); free PvP without new crimes.
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, {super::MAX_RED_ZONES}>"
    )]
    pub(in crate::content) red_zones: Vec<Bounds>,
    /// Region baseline risk tier outside safe zones, sanctuaries, and red zones (`ADR-0057`).
    #[serde(default)]
    pub(in crate::content) default_risk: super::super::RiskTier,
    #[serde(
        default,
        deserialize_with = "limited_vec::<_, _, {super::MAX_MAP_PLACES}>"
    )]
    pub(in crate::content) map_places: Vec<super::MapPlace>,
    #[serde(default)]
    pub(in crate::content) map_palette: super::MapPalette,
    pub(in crate::content) default_spawn_pad: String,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_OBSTACLES>")]
    pub(in crate::content) obstacles: Vec<Bounds>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_SPAWN_PADS>")]
    pub(in crate::content) spawn_pads: Vec<SpawnPad>,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_PASSAGES>")]
    pub(in crate::content) passages: Vec<PassageDefinition>,
    /// Impassable water; like obstacles, but it does not block a strike line.
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_WATER>")]
    pub(in crate::content) water: Vec<Bounds>,
    /// Farm species living in the region (ADR-0024, ADR-0025).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_SPECIES>")]
    pub(in crate::content) species: Vec<SpeciesDefinition>,
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_TERRITORIES>")]
    pub(in crate::content) territories: Vec<TerritoryDefinition>,
    #[serde(default, deserialize_with = "limited_vec::<_, _, 3>")]
    pub(in crate::content) farmers: Vec<crate::content::FarmerDefinition>,
    #[serde(default, deserialize_with = "limited_vec::<_, _, 32>")]
    pub(in crate::content) settlement_services: Vec<crate::content::SettlementService>,
    /// Optional central plaza for settlement regions (ADR-0029).
    #[serde(default)]
    pub(in crate::content) plaza: Option<PlazaDefinition>,
    /// Optional Mount Stable (`Casa da Montaria`) interaction yard (ADR-0030).
    #[serde(default)]
    pub(in crate::content) stable: Option<Bounds>,
    /// Optional declarative settlement structures (ADR-0029).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_STRUCTURES>")]
    pub(in crate::content) structures: Vec<StructureDefinition>,
    /// Optional open plots reserved for future buildings (ADR-0029).
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_EXPANSION_PLOTS>")]
    pub(in crate::content) expansion_plots: Vec<Bounds>,
    /// Optional Grand Frontier Ranch pens, display slots and decorative workers (ADR-0051).
    #[serde(default)]
    pub(in crate::content) ranch: Option<crate::content::RanchSource>,
    /// Optional Ancestral Arena: a competitive field with its own combat policy (ADR-0070).
    #[serde(default)]
    pub(in crate::content) arena: Option<super::ArenaDefinition>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::content) struct WorldOrigin {
    x_cm: i32,
    z_cm: i32,
}

/// Region geometry whose references and required spawns passed catalog validation.
#[derive(Clone, Debug)]
pub struct RegionDefinition {
    pub(in crate::content) source: RegionSource,
    pub(in crate::content) default_spawn_position: Position,
    pub(in crate::content) arrival_positions: Vec<Position>,
    pub(in crate::content) road_seams: Vec<super::road::RoadSeam>,
}

impl RegionDefinition {
    pub fn name_pt_br(&self) -> &str {
        self.source.pt_br.as_deref().unwrap_or(self.key())
    }
    pub fn name_en_us(&self) -> &str {
        self.source.en_us.as_deref().unwrap_or(self.key())
    }
    pub fn farmers(&self) -> &[crate::content::FarmerDefinition] {
        &self.source.farmers
    }
    pub fn key(&self) -> &str {
        &self.source.id
    }
    pub fn biome(&self) -> RegionBiome {
        self.source.biome
    }
    /// The region's competitive arena, when it has one (ADR-0070).
    pub fn arena(&self) -> Option<&super::ArenaDefinition> {
        self.source.arena.as_ref()
    }
    pub fn bounds(&self) -> Bounds {
        self.source.bounds
    }
    pub fn world_origin(&self) -> Position {
        let origin = self.source.world_origin;
        Position::new(origin.x_cm, origin.z_cm)
    }
    pub fn obstacles(&self) -> &[Bounds] {
        &self.source.obstacles
    }
    pub fn passages(&self) -> &[PassageDefinition] {
        &self.source.passages
    }
    pub fn water(&self) -> &[Bounds] {
        &self.source.water
    }
    pub fn species(&self) -> &[SpeciesDefinition] {
        &self.source.species
    }
    pub fn territories(&self) -> &[TerritoryDefinition] {
        &self.source.territories
    }
    pub fn plaza(&self) -> Option<PlazaDefinition> {
        self.source.plaza
    }
    pub fn stable(&self) -> Option<Bounds> {
        self.source.stable
    }
    pub fn structures(&self) -> &[StructureDefinition] {
        &self.source.structures
    }
    pub fn expansion_plots(&self) -> &[Bounds] {
        &self.source.expansion_plots
    }
    pub fn ranch(&self) -> Option<&crate::content::RanchSource> {
        self.source.ranch.as_ref()
    }

    /// Every validated arrival pad center in deterministic order, beginning
    /// with `default_spawn_position` so single-player tests stay stable while
    /// newly created characters distribute across safe plaza points (ADR-0029).
    pub fn arrival_positions(&self) -> Vec<Position> {
        self.arrival_positions.clone()
    }

    /// Borrow precomputed arrival pad centers without allocating on hot simulation paths.
    pub fn arrival_positions_slice(&self) -> &[Position] {
        &self.arrival_positions
    }

    /// Deterministic server-validated safe arrival point for a new character.
    pub fn spawn_position_for(&self, character: CharacterId) -> Position {
        let points = self.arrival_positions_slice();
        let index = usize::try_from(character.get().saturating_sub(1)).unwrap_or(0) % points.len();
        points[index]
    }

    /// A regular or elite species by its public key.
    pub fn species_named(&self, key: &str) -> Option<&SpeciesDefinition> {
        self.source.species.iter().find_map(|species| {
            if species.key() == key {
                Some(species)
            } else {
                species.elite().filter(|elite| elite.key() == key)
            }
        })
    }

    pub fn default_spawn_position(&self) -> Position {
        self.default_spawn_position
    }

    pub fn spawn_pad_position(&self, key: &str) -> Option<Position> {
        self.spawn_pad_bounds(key).map(Bounds::center)
    }
    pub(crate) fn spawn_pad_bounds(&self, key: &str) -> Option<Bounds> {
        self.source.spawn_pad(key).map(|pad| pad.bounds)
    }

    /// Check the fully occupied square, including contact at closed obstacle edges.
    pub fn is_walkable(&self, position: Position, half_extent_cm: i32) -> bool {
        self.sweep_axis(position, position, half_extent_cm)
    }

    /// C012-I01: a closed obstacle blocks even a tangent strike.
    pub fn clear_attack_line(&self, from: Position, to: Position) -> bool {
        self.obstacles()
            .iter()
            .all(|obstacle| !obstacle.intersects_segment(from, to))
    }

    /// Validate a whole single-axis component from the current center.
    /// Chokepoint safeguard (MOTION08, ADR-0044): passages, arrival pads and the
    /// Casa da Montaria yard let explorers overlap, so crowds never deadlock there.
    /// Shared by the server and the client's contact prediction.
    pub fn in_anti_blocking_zone(&self, at: Position) -> bool {
        let near_pad = |pad: &Position| {
            (i64::from(at.x_cm) - i64::from(pad.x_cm)).abs() <= 140
                && (i64::from(at.z_cm) - i64::from(pad.z_cm)).abs() <= 140
        };
        self.passages()
            .iter()
            .any(|passage| passage.trigger().contains(at))
            || self.near_road_edge(at)
            || self.stable().is_some_and(|stable| stable.contains(at))
            || self.arrival_positions_slice().iter().any(near_pad)
    }

    pub fn sweep_axis(&self, from: Position, to: Position, half_extent_cm: i32) -> bool {
        if half_extent_cm < 0 || (from.x_cm != to.x_cm && from.z_cm != to.z_cm) {
            return false;
        }
        let swept = Area::swept(from, to, half_extent_cm);
        (self.source.bounds.wide().contains(swept)
            || self.overlaps_road_edge(from, to, half_extent_cm))
            && self.source.clear_of_obstacles(swept)
    }
}

impl RegionSource {
    pub(in crate::content) fn spawn_pad(&self, key: &str) -> Option<&SpawnPad> {
        self.spawn_pads.iter().find(|pad| pad.id == key)
    }

    pub(in crate::content) fn clear_of_obstacles(&self, area: Area) -> bool {
        !self
            .obstacles
            .iter()
            .chain(&self.water)
            .any(|obstacle| obstacle.wide().intersects(area))
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpawnPad {
    pub(in crate::content) id: String,
    pub(in crate::content) role: PadRole,
    pub(in crate::content) bounds: Bounds,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PadRole {
    Arrival,
    CreatureHome,
    HerdHome,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassageDefinition {
    pub(in crate::content) id: String,
    #[serde(default)]
    pub(in crate::content) kind: PassageKind,
    pub(in crate::content) trigger: Bounds,
    pub(in crate::content) destination_region: String,
    pub(in crate::content) destination_pad: String,
    #[serde(default)]
    preserve_arrival_lane: bool,
}

impl PassageDefinition {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn kind(&self) -> PassageKind {
        self.kind
    }
    pub fn is_portal(&self) -> bool {
        self.kind == PassageKind::Portal
    }
    /// Project the crossing's transverse fraction onto the usable destination pad.
    /// Older passages keep their centre spawn.
    pub(crate) fn arrival(&self, from: Position, pad: Bounds, extent: i32) -> Position {
        let centre = pad.center();
        if !self.preserve_arrival_lane {
            return centre;
        }
        let origin = self.trigger.center();
        let hx = i64::from(self.trigger.max().x_cm) - i64::from(origin.x_cm);
        let hz = i64::from(self.trigger.max().z_cm) - i64::from(origin.z_cm);
        let offset = |value: i32, source: i32, half: i64, dest: i32, min: i32, max: i32| {
            let available = ((i64::from(max) - i64::from(dest))
                .min(i64::from(dest) - i64::from(min))
                - i64::from(extent))
            .max(0);
            let transverse = (i64::from(value) - i64::from(source)).clamp(-half, half);
            (i64::from(dest) + transverse * available / half.max(1)) as i32
        };
        if hx > hz {
            Position::new(
                offset(
                    from.x_cm,
                    origin.x_cm,
                    hx,
                    centre.x_cm,
                    pad.min().x_cm,
                    pad.max().x_cm,
                ),
                centre.z_cm,
            )
        } else {
            Position::new(
                centre.x_cm,
                offset(
                    from.z_cm,
                    origin.z_cm,
                    hz,
                    centre.z_cm,
                    pad.min().z_cm,
                    pad.max().z_cm,
                ),
            )
        }
    }

    pub fn trigger(&self) -> Bounds {
        self.trigger
    }
    pub fn destination_region(&self) -> &str {
        &self.destination_region
    }
    pub fn destination_pad(&self) -> &str {
        &self.destination_pad
    }
}
