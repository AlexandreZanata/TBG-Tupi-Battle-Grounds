//! Where a decorative ranch worker stands on its authored round at a given time: walking a leg
//! or busy at a stop. Pure, so every client that shares the clock draws the same rounds.

use bevy::math::Vec2;
use tbg_world_core::content::WorkerTask;

pub(super) const WALK_SPEED_M: f32 = 1.15;

/// One authored stop, in metres.
#[derive(Clone, Copy, Debug)]
pub(super) struct Stop {
    pub(super) at: Vec2,
    pub(super) task: WorkerTask,
    pub(super) seconds: f32,
}

/// The worker's pose on its round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Moment {
    pub(super) at: Vec2,
    pub(super) yaw: f32,
    /// The chore at the current stop; `None` while walking or simply waiting.
    pub(super) busy: Option<WorkerTask>,
    pub(super) walking: bool,
}

/// Seconds one full loop takes.
pub(super) fn period(route: &[Stop]) -> f32 {
    (0..route.len())
        .map(|i| route[i].seconds + leg(route, i).length() / WALK_SPEED_M)
        .sum()
}

fn leg(route: &[Stop], i: usize) -> Vec2 {
    route[(i + 1) % route.len()].at - route[i].at
}

fn yaw_of(d: Vec2) -> f32 {
    d.x.atan2(d.y)
}

/// The worker's place at `time` seconds into the round's clock.
pub(super) fn moment(route: &[Stop], time: f32) -> Option<Moment> {
    let total = period(route);
    if route.len() < 2 || total <= 0.0 {
        return None;
    }
    let mut t = time.rem_euclid(total);
    for i in 0..route.len() {
        let d = leg(route, i);
        // While busy the worker faces the way it will walk next, which the authoring points
        // toward the pen it tends.
        let arriving = leg(route, (i + route.len() - 1) % route.len());
        if t < route[i].seconds {
            let task = route[i].task;
            let busy = (task != WorkerTask::Walk).then_some(task);
            let face = if arriving.length() > 0.0 { arriving } else { d };
            return Some(Moment {
                at: route[i].at,
                yaw: yaw_of(face),
                busy,
                walking: false,
            });
        }
        t -= route[i].seconds;
        let walk = d.length() / WALK_SPEED_M;
        if t < walk {
            return Some(Moment {
                at: route[i].at + d * (t / walk),
                yaw: yaw_of(d),
                busy: None,
                walking: true,
            });
        }
        t -= walk;
    }
    Some(Moment {
        at: route[0].at,
        yaw: yaw_of(leg(route, 0)),
        busy: None,
        walking: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route() -> Vec<Stop> {
        vec![
            Stop {
                at: Vec2::new(0.0, 0.0),
                task: WorkerTask::Feed,
                seconds: 8.0,
            },
            Stop {
                at: Vec2::new(11.5, 0.0),
                task: WorkerTask::Walk,
                seconds: 0.0,
            },
        ]
    }

    #[test]
    fn a_round_works_its_stop_then_walks_the_closed_loop() {
        let route = route();
        assert!((period(&route) - (8.0 + 2.0 * 10.0)).abs() < 1e-4);
        let busy = moment(&route, 3.0).unwrap();
        assert_eq!(busy.busy, Some(WorkerTask::Feed));
        assert_eq!(busy.at, Vec2::ZERO);
        let out = moment(&route, 13.0).unwrap();
        assert!(out.busy.is_none() && out.walking && (out.at.x - 5.75).abs() < 1e-3);
        let back = moment(&route, 23.0).unwrap();
        assert!((back.at.x - 5.75).abs() < 1e-3, "returns along the loop");
        assert_eq!(moment(&route, 3.0), moment(&route, 3.0 + period(&route)));
    }
}
