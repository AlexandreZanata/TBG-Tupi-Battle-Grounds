//! Grand Frontier Ranch exhibit contract (ADR-0051): pens, display slots and decorative workers.
//!
//! The contract is geometry and identity only. A slot never carries an individual, its genes or
//! a price: the commercial stage binds slots to real stock later, and until then the client only
//! shows representative animals of families that have mount support. Decorative workers walk
//! authored routes on each client; none of this reaches the simulation.

use serde::Deserialize;

use super::geometry::Bounds;
use super::limited_vec;
use crate::Position;

pub(in crate::content) const MAX_PENS: usize = 12;
pub(in crate::content) const MAX_SLOTS_PER_PEN: usize = 6;
pub(in crate::content) const MAX_WORKERS: usize = 8;
pub(in crate::content) const MAX_ROUTE_STOPS: usize = 12;

/// The mount families a pen can be prepared for.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ExhibitFamily {
    Raptor,
    Carnotaurus,
    Ankylosaurus,
    Parasaurolophus,
    Triceratops,
    Tyrannosaurus,
    Brontosaurus,
}

/// Predators and herbivores never share a pen or a fence (ADR-0051 rule RANCH-A2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diet {
    Predator,
    Herbivore,
}

impl ExhibitFamily {
    const ALL: [Self; 7] = [
        Self::Raptor,
        Self::Carnotaurus,
        Self::Ankylosaurus,
        Self::Parasaurolophus,
        Self::Triceratops,
        Self::Tyrannosaurus,
        Self::Brontosaurus,
    ];

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|family| family.key() == key)
    }

    /// The catalog key, as content and the ranch commerce policy spell it.
    pub fn key(self) -> &'static str {
        match self {
            Self::Raptor => "raptor",
            Self::Carnotaurus => "carnotaurus",
            Self::Ankylosaurus => "ankylosaurus",
            Self::Parasaurolophus => "parasaurolophus",
            Self::Triceratops => "triceratops",
            Self::Tyrannosaurus => "tyrannosaurus",
            Self::Brontosaurus => "brontosaurus",
        }
    }

    pub fn diet(self) -> Diet {
        match self {
            Self::Raptor | Self::Carnotaurus | Self::Tyrannosaurus => Diet::Predator,
            Self::Ankylosaurus | Self::Parasaurolophus | Self::Triceratops | Self::Brontosaurus => {
                Diet::Herbivore
            }
        }
    }

    /// Least distance between two display slots of one pen: body length, tail sweep and a turn.
    pub fn slot_spacing_cm(self) -> i32 {
        match self {
            Self::Raptor => 300,
            Self::Carnotaurus | Self::Ankylosaurus => 400,
            Self::Parasaurolophus | Self::Triceratops => 500,
            Self::Tyrannosaurus => 1_000,
            Self::Brontosaurus => 1_490,
        }
    }

    /// Shortest side of a pen that lets the largest Evolution form walk and turn inside.
    pub fn min_pen_side_cm(self) -> i32 {
        match self {
            Self::Raptor => 1000,
            Self::Carnotaurus | Self::Ankylosaurus => 1100,
            Self::Parasaurolophus | Self::Triceratops => 1200,
            Self::Tyrannosaurus => 2_000,
            Self::Brontosaurus => 2_200,
        }
    }

    /// RANCH-A1: an owned coat is the starter, the family key or one of its variants.
    pub fn matches_mount_key(self, key: &str) -> bool {
        if self == Self::Raptor {
            return key == "starter-mount";
        }
        let family = self.key();
        key == family
            || key
                .strip_prefix(family)
                .is_some_and(|suffix| suffix.starts_with('-'))
    }

    /// RANCH-A2: wide titan pens leave a broader corridor from the opposite diet.
    pub fn diet_gap_cm(self) -> i32 {
        match self {
            Self::Tyrannosaurus | Self::Brontosaurus => 1_200,
            _ => 800,
        }
    }

    /// RANCH-A3: proposed mount-pivot turn clearance at the display scale, including sway.
    pub fn titan_turn_clearance_cm(self) -> Option<i32> {
        match self {
            Self::Tyrannosaurus => Some(495),
            Self::Brontosaurus => Some(742),
            _ => None,
        }
    }

    /// Display scale preserves the motion envelope and the inspection reach.
    pub fn display_scale(self) -> f32 {
        match self {
            Self::Brontosaurus => 0.95,
            _ => 1.0,
        }
    }
}

/// What a pen is for. Only exhibit pens hold animals the commercial stage may sell.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PenPurpose {
    Exhibit,
    Training,
    Recovery,
    /// Reserved for future reproduction; it has no family and no slot.
    Breeding,
}

/// Open pens show their family; prepared pens wait for a family without mount support yet.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PenStatus {
    Open,
    Prepared,
}

/// The commercial states a slot will report once it is bound to real stock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExhibitState {
    /// An individual stands in the slot.
    Occupied,
    /// The individual in the slot may be acquired.
    Available,
    /// The individual was sold and leaves the slot.
    Sold,
    /// The slot is empty until the establishment restocks it.
    AwaitingRestock,
}

impl ExhibitState {
    /// The state shown before the commercial stage: an open pen displays a representative
    /// animal, a prepared pen waits. Neither is for sale.
    pub fn before_commerce(status: PenStatus) -> Self {
        match status {
            PenStatus::Open => Self::Occupied,
            PenStatus::Prepared => Self::AwaitingRestock,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExhibitSlot {
    pub(in crate::content) id: String,
    pub(in crate::content) x_cm: i32,
    pub(in crate::content) z_cm: i32,
    pub(in crate::content) yaw_deg: i16,
    /// Where the animal may wander; inside the pen and around the slot.
    pub(in crate::content) roam: Bounds,
    /// Where a visitor stands to inspect it, outside the pen.
    pub(in crate::content) inspect_x_cm: i32,
    pub(in crate::content) inspect_z_cm: i32,
    /// The information plaque on the fence.
    pub(in crate::content) sign_x_cm: i32,
    pub(in crate::content) sign_z_cm: i32,
    pub(in crate::content) sign_yaw_deg: i16,
}

impl ExhibitSlot {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn position(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }
    pub fn yaw_deg(&self) -> i16 {
        self.yaw_deg
    }
    pub fn roam(&self) -> Bounds {
        self.roam
    }
    pub fn inspection_point(&self) -> Position {
        Position::new(self.inspect_x_cm, self.inspect_z_cm)
    }
    pub fn sign(&self) -> (Position, i16) {
        (
            Position::new(self.sign_x_cm, self.sign_z_cm),
            self.sign_yaw_deg,
        )
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExhibitPen {
    pub(in crate::content) id: String,
    pub(in crate::content) structure_id: String,
    #[serde(default)]
    pub(in crate::content) family: Option<ExhibitFamily>,
    pub(in crate::content) purpose: PenPurpose,
    pub(in crate::content) status: PenStatus,
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_SLOTS_PER_PEN>")]
    pub(in crate::content) slots: Vec<ExhibitSlot>,
}

impl ExhibitPen {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn structure_key(&self) -> &str {
        &self.structure_id
    }
    pub fn family(&self) -> Option<ExhibitFamily> {
        self.family
    }
    pub fn purpose(&self) -> PenPurpose {
        self.purpose
    }
    pub fn status(&self) -> PenStatus {
        self.status
    }
    pub fn slots(&self) -> &[ExhibitSlot] {
        &self.slots
    }
}

/// Recognizable decorative crafts; the ranch merchant is the settlement service's own NPC.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkerRole {
    Keeper,
    Tamer,
    Caretaker,
    Veterinarian,
    Breeder,
}

/// What a worker does when it reaches a stop.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WorkerTask {
    Walk,
    CarryFeed,
    Feed,
    Clean,
    Observe,
    Bench,
    Organize,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerStop {
    pub(in crate::content) x_cm: i32,
    pub(in crate::content) z_cm: i32,
    pub(in crate::content) task: WorkerTask,
    #[serde(default)]
    pub(in crate::content) seconds: u16,
}

impl WorkerStop {
    pub fn position(&self) -> Position {
        Position::new(self.x_cm, self.z_cm)
    }
    pub fn task(&self) -> WorkerTask {
        self.task
    }
    pub fn seconds(&self) -> u16 {
        self.seconds
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RanchWorker {
    pub(in crate::content) id: String,
    pub(in crate::content) name: String,
    pub(in crate::content) role: WorkerRole,
    pub(in crate::content) model: String,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_ROUTE_STOPS>")]
    pub(in crate::content) route: Vec<WorkerStop>,
}

impl RanchWorker {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn role(&self) -> WorkerRole {
        self.role
    }
    pub fn model(&self) -> &str {
        &self.model
    }
    /// A closed loop: the last stop walks back to the first.
    pub fn route(&self) -> &[WorkerStop] {
        &self.route
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RanchSource {
    pub(in crate::content) id: String,
    /// The settlement counter that will sell from these pens.
    pub(in crate::content) service_id: String,
    #[serde(deserialize_with = "limited_vec::<_, _, MAX_PENS>")]
    pub(in crate::content) pens: Vec<ExhibitPen>,
    #[serde(default, deserialize_with = "limited_vec::<_, _, MAX_WORKERS>")]
    pub(in crate::content) workers: Vec<RanchWorker>,
}

impl RanchSource {
    pub fn key(&self) -> &str {
        &self.id
    }
    pub fn service_key(&self) -> &str {
        &self.service_id
    }
    pub fn pens(&self) -> &[ExhibitPen] {
        &self.pens
    }
    pub fn workers(&self) -> &[RanchWorker] {
        &self.workers
    }
}
