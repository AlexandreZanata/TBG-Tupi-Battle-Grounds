// EXPERIMENTAL M-78 (owner trial, 2026-11-05): lane queue overlay.
// Temporary alternative to M-77 crowd pressure for unengaged Lane missions:
// keep the proven M-77 route and local steering, but never walk past an ally
// ahead on the same lane leg. Not canon and not committed; remove this file,
// its `mod lane_flow;` line in sim/mod.rs and the `lane_flow` calls in
// sim/movement.rs to revert.
//! Queue unengaged lane missions in route order instead of letting crowd
//! pressure shove them into each other.
use super::bodies::{gap, planted};
use crate::{
    geom::Pos,
    map,
    state::{Activity, Brain, MobaMatch, Unit},
    types::{Lane, Team},
};

// Toggle for the controlled A/B measurement only.
const ENABLED: bool = true;

pub(super) fn is_marcher(u: &Unit) -> bool {
    ENABLED
        && u.alive()
        && u.mobile()
        && u.fx.carrier == 0
        && u.target == 0
        && matches!(u.brain, Brain::Lane { .. })
        && matches!(u.activity, Activity::Advance)
}

struct Leg {
    from: Pos,
    forward: (i64, i64),
    length: i64,
}

impl Leg {
    fn of(from: Pos, to: Pos) -> Option<Self> {
        let dx = i64::from(to.x - from.x);
        let dy = i64::from(to.y - from.y);
        let length = (dx * dx + dy * dy).isqrt();
        (length > 0).then_some(Self {
            from,
            forward: (dx, dy),
            length,
        })
    }

    fn progress(&self, p: Pos) -> i64 {
        let dx = i64::from(p.x - self.from.x);
        let dy = i64::from(p.y - self.from.y);
        ((dx * self.forward.0 + dy * self.forward.1) / self.length).clamp(0, self.length)
    }
}

fn lane(u: &Unit) -> Option<(Lane, u8, Team)> {
    match (u.brain, u.team()) {
        (Brain::Lane { lane, waypoint }, Some(team)) if waypoint > 0 => {
            Some((lane, waypoint, team))
        }
        _ => None,
    }
}

/// A packed gate is an untangling problem, not a queue problem: keep the
/// proven M-77 crowd handling until the bodies are clear of each other.
fn crowded(m: &MobaMatch, u: &Unit) -> bool {
    let deep = gap(u, u) / 2;
    m.units.iter().any(|b| {
        b.id != u.id
            && b.alive()
            && b.side == u.side
            && b.mobile()
            && !planted(b)
            && u.pos.dist(b.pos) < i64::from(deep)
    })
}

/// Nearest walking ally ahead on the same lane leg, with the contact room
/// this body needs to stop behind it.
fn front(m: &MobaMatch, u: &Unit, leg: &Leg, progress: i64) -> Option<(i64, i32)> {
    let (lane, waypoint, team) = lane(u)?;
    let mut best: Option<(i64, i32)> = None;
    for b in &m.units {
        if b.id == u.id
            || !is_marcher(b)
            || b.team() != Some(team)
            || !matches!(b.brain, Brain::Lane { lane: other, waypoint: other_wp }
                if other == lane && other_wp == waypoint)
        {
            continue;
        }
        let ahead = leg.progress(b.pos);
        if ahead <= progress + 1 {
            continue;
        }
        let room = gap(u, b);
        best = Some(best.map_or((ahead, room), |(old, old_room)| {
            (old.min(ahead), if ahead < old { room } else { old_room })
        }));
    }
    best
}

pub(super) enum Gate {
    Allow,
    Queue,
}

/// Should this lane marcher take the route step, or hold behind its front?
pub(super) fn gate(m: &MobaMatch, i: usize, from: Pos, next: Pos) -> Gate {
    let u = &m.units[i];
    if crowded(m, u) {
        return Gate::Allow;
    }
    let Some((lane, waypoint, team)) = lane(u) else {
        return Gate::Allow;
    };
    let leg = Leg::of(
        map::waypoint(lane, team, usize::from(waypoint - 1)),
        map::waypoint(lane, team, usize::from(waypoint)),
    );
    let Some(leg) = leg else {
        return Gate::Allow;
    };
    let progress = leg.progress(from);
    let Some((ahead, room)) = front(m, u, &leg, progress) else {
        return Gate::Allow;
    };
    if leg.progress(next) > ahead - i64::from(room) {
        Gate::Queue
    } else {
        Gate::Allow
    }
}
