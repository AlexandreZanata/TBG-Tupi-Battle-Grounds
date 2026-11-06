// EXPERIMENTAL M-78 (owner trial, 2026-11-05): temporary lane queue scenario.
// Not canon and not committed; delete with sim/lane_flow.rs.
use tbg_moba_core::{
    geom::Pos,
    map,
    state::{Brain, MobaMatch},
    types::{Lane, MinionKind, Side, Team, UnitKind},
};

fn main() {
    let mut g = MobaMatch::new(1);
    g.units.clear();
    g.tick = 201;
    for c in &mut g.camps {
        c.respawn_at = Some(u32::MAX);
    }
    let from = map::waypoint(Lane::Top, Team::Blue, 0);
    let to = map::waypoint(Lane::Top, Team::Blue, 1);
    let mut ids = Vec::new();
    if std::env::args().any(|a| a == "heavy") {
        let at = Pos {
            x: from.x + (to.x - from.x) * 10 / 100,
            y: from.y + (to.y - from.y) * 10 / 100,
        };
        ids.push(g.spawn(
            UnitKind::Troop(tbg_moba_core::Champion::Colossus),
            Side::Team(Team::Blue),
            None,
            at,
            Brain::Lane {
                lane: Lane::Top,
                waypoint: 1,
            },
        ));
    }
    for k in 0..10 {
        let t = 10 + k * 3;
        let at = Pos {
            x: from.x + (to.x - from.x) * t / 100,
            y: from.y + (to.y - from.y) * t / 100,
        };
        ids.push(g.spawn(
            UnitKind::Minion(MinionKind::Melee),
            Side::Team(Team::Blue),
            None,
            at,
            Brain::Lane {
                lane: Lane::Top,
                waypoint: 1,
            },
        ));
    }
    for tick in 0..400 {
        g.step();
        g.events.clear();
        if tick % 50 == 49 {
            let line: Vec<_> = ids
                .iter()
                .map(|&id| {
                    let u = g.unit(id).unwrap();
                    format!(
                        "({:.1},{:.1}) wp={} {:?}",
                        u.pos.x as f32 / 1000.,
                        u.pos.y as f32 / 1000.,
                        u.brain_lane_waypoint(),
                        u.decision.phase
                    )
                })
                .collect();
            println!("t{} {}", g.tick, line.join(" "));
        }
    }
}

trait LaneWaypoint {
    fn brain_lane_waypoint(&self) -> u8;
}
impl LaneWaypoint for tbg_moba_core::state::Unit {
    fn brain_lane_waypoint(&self) -> u8 {
        match self.brain {
            Brain::Lane { waypoint, .. } => waypoint,
            _ => 0,
        }
    }
}
