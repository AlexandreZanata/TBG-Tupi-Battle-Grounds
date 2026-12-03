//! Farm fauna runtime state, body separating-axis collision, and territory configuration.

use crate::content::{FaunaAttack, FaunaCharge, FaunaTuning, SpeciesDefinition, Temperament};
use crate::{EntityHandle, Facing, MoveProfile, Position, Tick, WorldError};

use super::RegionState;

/// Bodies keep this gap besides their footprints.
pub(super) const BODY_GAP_CM: i32 = 10;
/// Unit axis scale for the integer separating-axis test.
const AXIS: i64 = 1_000;

#[derive(Clone)]
pub(super) struct Species {
    pub(super) key: String,
    pub(super) temperament: Temperament,
    pub(super) walk: MoveProfile,
    pub(super) run: MoveProfile,
    pub(super) max_hp: u16,
    pub(super) experience: u32,
    pub(super) attack: Option<FaunaAttack>,
    pub(super) charge: Option<FaunaCharge>,
    pub(super) tuning: FaunaTuning,
    pub(super) half_length: i32,
    pub(super) half_width: i32,
}

impl Species {
    pub(super) fn new(definition: &SpeciesDefinition) -> Option<Self> {
        let extent = definition.footprint_half_extent_cm();
        Some(Self {
            key: definition.key().to_owned(),
            temperament: definition.temperament(),
            walk: MoveProfile::new(definition.step_cm(), extent)?,
            run: MoveProfile::new(definition.run_step_cm(), extent)?,
            max_hp: definition.max_hp(),
            experience: definition.experience(),
            attack: definition.attack(),
            charge: definition.charge(),
            tuning: definition.tuning(),
            half_length: definition.body_half_length_cm(),
            half_width: definition.body_half_width_cm(),
        })
    }

    pub(super) fn body(&self, center: Position, facing: Facing) -> BodyBox {
        BodyBox {
            center,
            half_length: i64::from(self.half_length),
            half_width: i64::from(self.half_width),
            facing,
        }
    }
}

/// An animal body as a box oriented along one of the eight facings.
#[derive(Clone, Copy)]
pub(in crate::region) struct BodyBox {
    pub(super) center: Position,
    pub(super) half_length: i64,
    pub(super) half_width: i64,
    pub(super) facing: Facing,
}

impl BodyBox {
    /// Forward and sideways axes, scaled to `AXIS` (diagonals use 707).
    fn axes(self) -> [(i64, i64); 2] {
        let (x, z) = facing_vector(self.facing);
        let diagonal = x != 0 && z != 0;
        let scale = if diagonal { 707 } else { AXIS };
        let forward = (i64::from(x) * scale, i64::from(z) * scale);
        [forward, (-forward.1, forward.0)]
    }

    /// Project a rider onto the rounded trunk's spine for the movement narrow phase.
    pub(in crate::region) fn nearest_spine(self, at: Position) -> (Position, i32) {
        crate::movement::nearest_spine(
            self.center,
            self.facing,
            self.half_length,
            self.half_width,
            at,
        )
    }

    pub(super) fn clear_terrain(self, region: &crate::content::RegionDefinition) -> bool {
        // A conservative axis-aligned envelope covers the complete torso during
        // each of the eight possible turns, even between those poses.
        self.half_length <= 300
            || region.is_walkable(
                self.center,
                (self.half_length.pow(2) + self.half_width.pow(2)).isqrt() as i32 + 1,
            )
    }

    fn radius_along(self, axis: (i64, i64)) -> i64 {
        let [forward, side] = self.axes();
        let dot = |a: (i64, i64)| (a.0 * axis.0 + a.1 * axis.1).abs();
        (dot(forward) * self.half_length + dot(side) * self.half_width) / (AXIS * AXIS)
    }

    /// Squared separation from an upright circular rider footprint to the edge of this box.
    fn distance_to_point(self, point: Position) -> i64 {
        let (dx, dz) = (
            i64::from(point.x_cm) - i64::from(self.center.x_cm),
            i64::from(point.z_cm) - i64::from(self.center.z_cm),
        );
        let [forward, side] = self.axes();
        let gap = |(x, z): (i64, i64), half: i64| (((dx * x + dz * z).abs() / AXIS) - half).max(0);
        gap(forward, self.half_length).pow(2) + gap(side, self.half_width).pow(2)
    }

    /// True when the boxes, grown by `gap`, overlap on every separating axis.
    pub(super) fn overlaps(self, other: Self, gap: i64) -> bool {
        let dx = i64::from(other.center.x_cm) - i64::from(self.center.x_cm);
        let dz = i64::from(other.center.z_cm) - i64::from(self.center.z_cm);
        self.axes().into_iter().chain(other.axes()).all(|axis| {
            let distance = (dx * axis.0 + dz * axis.1).abs() / AXIS;
            distance <= self.radius_along(axis) + other.radius_along(axis) + gap
        })
    }
}

pub(super) struct Population {
    pub(super) regular: Species,
    pub(super) elite: Option<Species>,
    pub(super) elite_every: u16,
    /// Regular spawns since the last elite.
    pub(super) since_elite: u16,
    pub(super) respawn_ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) enum Plan {
    Graze,
    Wander(Position),
    Flee(EntityHandle),
    Pursue(EntityHandle),
    Windup(EntityHandle, Facing),
    Charge(EntityHandle, Facing),
    Recover(EntityHandle),
    Return(Position),
    Alert(EntityHandle),
    RestAtHome,
    PlantedAttack(EntityHandle, crate::EntityAction),
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Member {
    pub(super) population: usize,
    pub(super) elite: bool,
    pub(super) handle: Option<EntityHandle>,
    pub(super) plan: Plan,
    pub(super) until: Tick,
    /// Spawn position, also the preferred quiet spot after a chase.
    #[serde(default)]
    pub(super) nest: Option<Position>,
    /// Stable destination during flight or a short detour around another body.
    #[serde(default)]
    pub(super) waypoint: Option<Position>,
    #[serde(default)]
    pub(super) replan_at: Option<Tick>,
    #[serde(default)]
    pub(super) blocked_since: Option<Tick>,
    /// The end of the current chase, if any.
    pub(super) chase_until: Tick,
    pub(super) next_charge: Tick,
    pub(super) remove_at: Option<Tick>,
    pub(super) respawn_at: Option<Tick>,
    /// Characters a charge already hit.
    pub(super) charged: Vec<Option<EntityHandle>>,
}

pub(crate) struct Territory {
    pub(super) home: Position,
    pub(super) habitat: i32,
    pub(super) spread: i32,
    pub(super) spawn_interval: u16,
    pub(super) next_spawn: Tick,
    pub(super) populations: Vec<Population>,
    pub(super) members: Vec<Member>,
}

impl Territory {
    pub(super) fn contains(&self, position: Position) -> bool {
        self.inside_leash(position, 0)
    }
    pub(super) fn inside_leash(&self, position: Position, margin: i32) -> bool {
        let half = i64::from(self.habitat + margin);
        (i64::from(position.x_cm) - i64::from(self.home.x_cm)).abs() <= half
            && (i64::from(position.z_cm) - i64::from(self.home.z_cm)).abs() <= half
    }

    pub(super) fn clamp(&self, position: Position, extent: i32) -> Position {
        let reach = self.habitat - extent;
        let clamp = |value: i32, center: i32| value.clamp(center - reach, center + reach);
        Position::new(
            clamp(position.x_cm, self.home.x_cm),
            clamp(position.z_cm, self.home.z_cm),
        )
    }

    pub(super) fn species(&self, member: &Member) -> &Species {
        let population = &self.populations[member.population];
        match (&population.elite, member.elite) {
            (Some(elite), true) => elite,
            _ => &population.regular,
        }
    }

    pub(super) fn elite_alive(&self) -> bool {
        self.members
            .iter()
            .any(|member| member.elite && member.handle.is_some())
    }
}

impl RegionState {
    pub(crate) fn configure_territory(
        &mut self,
        territory: &crate::content::TerritoryDefinition,
    ) -> Result<(), WorldError> {
        let definition = &self.definition;
        let home = definition
            .spawn_pad_position(territory.home_pad_key())
            .ok_or(WorldError::InvalidContent)?;
        let mut populations = Vec::new();
        let mut members = Vec::new();
        for resident in territory.residents() {
            let species = definition
                .species_named(resident.species_key())
                .ok_or(WorldError::InvalidContent)?;
            let population = Population {
                regular: Species::new(species).ok_or(WorldError::InvalidContent)?,
                elite: match species.elite() {
                    Some(elite) => Some(Species::new(elite).ok_or(WorldError::InvalidContent)?),
                    None => None,
                },
                elite_every: species.elite_every_spawns(),
                since_elite: 0,
                respawn_ticks: resident.respawn_ticks(),
            };
            for _ in 0..resident.count() {
                members.push(Member {
                    population: populations.len(),
                    elite: false,
                    handle: None,
                    plan: Plan::Graze,
                    until: Tick::ZERO,
                    nest: None,
                    waypoint: None,
                    replan_at: None,
                    blocked_since: None,
                    chase_until: Tick::ZERO,
                    next_charge: Tick::ZERO,
                    remove_at: None,
                    respawn_at: Some(Tick::ZERO),
                    charged: Vec::new(),
                });
            }
            populations.push(population);
        }
        self.territories.push(Territory {
            home,
            habitat: territory.habitat_half_extent_cm(),
            spread: territory.spread_cm(),
            spawn_interval: territory.spawn_interval_ticks(),
            next_spawn: Tick::ZERO,
            populations,
            members,
        });
        Ok(())
    }

    /// Another animal's body (besides `own`) would touch this body.
    pub(in crate::region) fn overlaps_animal(
        &self,
        own: Option<EntityHandle>,
        body: BodyBox,
    ) -> bool {
        self.spatial.candidates(body.center).any(|other| {
            own.is_none_or(|own| other.id != own.id)
                && self
                    .animal_body(other)
                    .is_some_and(|other| body.overlaps(other, i64::from(BODY_GAP_CM)))
        })
    }

    /// The same player/parked-mount colliders used by owner movement, with oriented animal bodies.
    pub(super) fn blocks_fauna_step(
        &self,
        own: EntityHandle,
        before: BodyBox,
        next: BodyBox,
    ) -> bool {
        if !next.clear_terrain(&self.definition) {
            return true;
        }
        let reach = (next.half_length + next.half_width) as i32
            + crate::content::MAX_TORSO_HALF_LENGTH_CM
            + 300
            + BODY_GAP_CM;
        self.spatial.nearby(next.center, reach).any(|other| {
            if other == own {
                return false;
            }
            if let Some(body) = self.animal_body(other) {
                return next.overlaps(body, i64::from(BODY_GAP_CM));
            }
            let Some(collider) = self.blocking_collider(other) else {
                return false;
            };
            let radius = i64::from(collider.radius_cm + crate::collision::BODY_MARGIN_CM);
            let separation = next.distance_to_point(collider.center);
            if separation > radius * radius {
                return false;
            }
            // Newly attached riders can already overlap a herd member. Allow only steps that
            // separate the centres without deepening penetration, so both can get out.
            let previous = before.distance_to_point(collider.center);
            let apart = super::super::encounter::squared_distance(next.center, collider.center)
                > super::super::encounter::squared_distance(before.center, collider.center);
            !(apart && previous <= radius * radius && separation >= previous)
        })
    }

    /// The species of a farm member.
    pub(super) fn species_of(&self, handle: EntityHandle) -> Option<&Species> {
        let member = self.entity(handle).ok()?.fauna_member()?;
        let territory = self.territories.get(member.territory)?;
        let state = territory.members.get(member.slot)?;
        Some(territory.species(state))
    }

    pub(in crate::region) fn colossal_body(&self, handle: EntityHandle) -> Option<BodyBox> {
        self.species_of(handle)?.attack?.contact?;
        self.animal_body(handle)
    }

    /// An animal's body box; the forest creature is a square of its footprint.
    pub(in crate::region) fn animal_body(&self, handle: EntityHandle) -> Option<BodyBox> {
        let entity = self.entity(handle).ok()?;
        if !entity.is_animal() {
            return None;
        }
        Some(match self.species_of(handle) {
            Some(species) => species.body(entity.pose.position, entity.pose.facing),
            None => {
                let extent = i64::from(entity.profile.half_extent_cm());
                BodyBox {
                    center: entity.pose.position,
                    half_length: extent,
                    half_width: extent,
                    facing: Facing::North,
                }
            }
        })
    }
}

/// The eight-way heading closest to a displacement (C007 facing order).
pub(super) fn facing_toward(from: Position, to: Position) -> Option<Facing> {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    if dx == 0 && dz == 0 {
        return None;
    }
    // Snap to the nearest octant using the tangent of 22.5 degrees (~ 5/12).
    let (ax, az) = (dx.abs(), dz.abs());
    let x = if ax * 12 >= az * 5 { dx.signum() } else { 0 };
    let z = if az * 12 >= ax * 5 { dz.signum() } else { 0 };
    Facing::from_displacement(x, z)
}

pub(super) fn facing_vector(facing: Facing) -> (i8, i8) {
    match facing {
        Facing::North => (0, 1),
        Facing::NorthEast => (1, 1),
        Facing::East => (1, 0),
        Facing::SouthEast => (1, -1),
        Facing::South => (0, -1),
        Facing::SouthWest => (-1, -1),
        Facing::West => (-1, 0),
        Facing::NorthWest => (-1, 1),
    }
}
