//! Drive bounded local routes from authoritative positions and visible targets.

use tbg_world_core::{
    Position, RegionId,
    content::{Catalog, ContentId, DefinitionKind},
};
use tbg_world_protocol::{EntityLife, IntentKind, Snapshot};

use crate::{Distribution, Scenario};

const CAPITAL: u64 = RegionId::FIRST.get();
const FOREST: u64 = 2;
// The 200 ms action cadence plus one 10 Hz view interval still allows
// several 15 cm steps before a new direction is seen.
const ARRIVED_CM: u32 = 100;
const FOREST_SPREAD: [[Position; 2]; 3] = [
    [Position::new(-3150, -3150), Position::new(-3150, -650)],
    [Position::new(-3150, 3150), Position::new(-3150, 720)],
    [Position::new(3400, 0), Position::new(2100, 0)],
];

pub(crate) struct Route {
    scenario: Scenario,
    variation: usize,
    to_forest: bool,
    forest_member: usize,
    waypoint: usize,
}

impl Route {
    pub fn new(scenario: Scenario, distribution: Distribution, index: usize, seed: u64) -> Self {
        let shift = usize::try_from(seed % 12).unwrap_or(0);
        Self {
            scenario,
            variation: index + shift,
            to_forest: distribution == Distribution::Split && (index + shift) % 2 != 0,
            forest_member: (index + shift) / 2,
            waypoint: 0,
        }
    }

    pub fn next(
        &mut self,
        catalog: &Catalog,
        region: u64,
        position: Position,
        snapshot: &Snapshot,
    ) -> IntentKind {
        match self.scenario {
            Scenario::Passage => self.passage(catalog, region, position),
            Scenario::Spread | Scenario::Companions => {
                self.spread(catalog, region, position, snapshot)
            }
            Scenario::Concentrated | Scenario::Reconnect | Scenario::SlowReader => {
                let side = if self.variation % 2 == 0 { 650 } else { -650 };
                self.patrol(position, [Position::new(side, 0), Position::new(-side, 0)])
            }
        }
    }

    fn spread(
        &mut self,
        catalog: &Catalog,
        region: u64,
        position: Position,
        snapshot: &Snapshot,
    ) -> IntentKind {
        if region == CAPITAL && self.to_forest {
            return self.passage(catalog, region, position);
        }
        if region == FOREST {
            return self.forest(catalog, position, snapshot);
        }
        let end = match (self.variation / 2) % 3 {
            0 => Position::new(-3300, 0),
            1 => Position::new(0, 2530),
            _ => Position::new(0, -2530),
        };
        self.patrol(position, [end, Position::new(0, 0)])
    }

    fn forest(&mut self, catalog: &Catalog, position: Position, snapshot: &Snapshot) -> IntentKind {
        if self.forest_member % 4 != 0 {
            return self.patrol(
                position,
                FOREST_SPREAD[self.forest_member % FOREST_SPREAD.len()],
            );
        }
        // A small seeded subset visits the approved habitat. The current
        // view and server cooldown decide when it can send a normal strike.
        if let Some(strike) = attack(catalog, position, snapshot) {
            return strike;
        }
        self.patrol(
            position,
            [
                Position::new(1800, 0),
                Position::new(1800, 1030),
                Position::new(1800, 620),
            ],
        )
    }

    fn patrol<const N: usize>(&mut self, from: Position, points: [Position; N]) -> IntentKind {
        self.waypoint %= N;
        if near(from, points[self.waypoint], ARRIVED_CM) {
            self.waypoint = (self.waypoint + 1) % N;
        }
        steer(from, points[self.waypoint], ARRIVED_CM / 2)
    }

    fn passage(&self, catalog: &Catalog, region: u64, from: Position) -> IntentKind {
        let key = if region == CAPITAL {
            "capital"
        } else {
            "outer-forest"
        };
        let Some(gate) = catalog.region(key).and_then(|area| area.passages().first()) else {
            return steer(from, from, 0);
        };
        let min = gate.trigger().min();
        let max = gate.trigger().max();
        let center = Position::new((min.x_cm + max.x_cm) / 2, (min.z_cm + max.z_cm) / 2);
        // Reserve the open centre corridor before approaching the trigger.
        if from.z_cm.abs_diff(center.z_cm) > 60 {
            return steer(from, Position::new(from.x_cm, center.z_cm), 35);
        }
        steer(from, center, 35)
    }
}

fn attack(catalog: &Catalog, from: Position, snapshot: &Snapshot) -> Option<IntentKind> {
    if snapshot.server_tick < snapshot.self_attack_ready_tick {
        return None;
    }
    let creature = ContentId {
        kind: DefinitionKind::Creature,
        key: catalog.creature().key(),
    };
    let ordinal = catalog.content_ref(creature)?;
    let area = catalog.region(catalog.creature().region_key())?;
    for row in &snapshot.rows {
        let target = Position::new(row.x_cm, row.z_cm);
        if row.content_ref == ordinal
            && row.life == EntityLife::Live
            && in_contact(from, target, reach(catalog))
            && area.clear_attack_line(from, target)
        {
            return Some(IntentKind::AttackTarget {
                entity_id: row.entity_id,
                entity_generation: row.entity_generation,
            });
        }
    }
    None
}

/// C012-I01 with ADR-0024: the range plus both bodies' half extents.
fn reach(catalog: &Catalog) -> i64 {
    i64::from(catalog.attack().tuning().range_cm)
        + i64::from(catalog.mount().footprint_half_extent_cm())
        + i64::from(catalog.creature().footprint_half_extent_cm())
}

fn in_contact(from: Position, to: Position, range: i64) -> bool {
    let dx = i64::from(from.x_cm.abs_diff(to.x_cm));
    let dz = i64::from(from.z_cm.abs_diff(to.z_cm));
    dx <= range && dz <= range && dx * dx + dz * dz <= range * range
}

fn near(from: Position, to: Position, tolerance: u32) -> bool {
    from.x_cm.abs_diff(to.x_cm) <= tolerance && from.z_cm.abs_diff(to.z_cm) <= tolerance
}

/// ADR-0024: bots hold an analog heading straight at the waypoint, like
/// click-to-move players, instead of zig-zagging between keypad octants.
fn steer(from: Position, to: Position, tolerance: u32) -> IntentKind {
    if near(from, to, tolerance) {
        return IntentKind::Steer { dir_x: 0, dir_z: 0 };
    }
    let (dir_x, dir_z) = tbg_world_core::Direction::toward(from, to).components();
    IntentKind::Steer { dir_x, dir_z }
}
