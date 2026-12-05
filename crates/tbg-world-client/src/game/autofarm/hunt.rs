//! Auto-Farm progress watch: an animal the hunt neither closes on nor hurts for a while is set
//! aside, and a drop it cannot pick up is given up, so the autopilot never stands stuck.

use std::time::Duration;

use tbg_world_core::Position;
use tbg_world_protocol::GroundDrop;

/// No headway on a target (closer by half a metre, or a hit) for this long sets it aside.
const STALL: Duration = Duration::from_secs(8);
/// How long a set-aside target or drop stays out of the hunt.
const SET_ASIDE: Duration = Duration::from_secs(30);
/// Drops within this distance of the explorer are collected.
const COLLECT_RADIUS_CM: i64 = 1_000;
/// A drop still on the ground after this long is given up (a full bag, a blocked spot).
const COLLECT_FOR: Duration = Duration::from_secs(6);

type Key = (u64, u64);

#[derive(Debug)]
struct Chase {
    key: Key,
    closest_cm: i64,
    hp: u16,
    headway: Duration,
}

#[derive(Debug, Default)]
pub(super) struct Hunt {
    chase: Option<Chase>,
    set_aside: Vec<(Key, Duration)>,
    collecting: Option<(u64, Duration)>,
    given_up: Vec<(u64, Duration)>,
}

impl Hunt {
    /// Forget set-asides whose time is up.
    pub fn expire(&mut self, now: Duration) {
        self.set_aside.retain(|(_, until)| *until > now);
        self.given_up.retain(|(_, until)| *until > now);
    }

    pub fn eligible(&self, key: Key) -> bool {
        self.set_aside.iter().all(|(aside, _)| *aside != key)
    }

    /// Record the chase of `key`; `true` when it made no headway for too long and was set aside.
    pub fn stalled(&mut self, key: Key, distance_cm: i64, hp: u16, now: Duration) -> bool {
        let Some(chase) = self.chase.as_mut().filter(|chase| chase.key == key) else {
            self.chase = Some(Chase {
                key,
                closest_cm: distance_cm,
                hp,
                headway: now,
            });
            return false;
        };
        if distance_cm + 50 < chase.closest_cm || hp < chase.hp {
            chase.headway = now;
            chase.closest_cm = chase.closest_cm.min(distance_cm);
        }
        chase.hp = hp;
        if now.saturating_sub(chase.headway) <= STALL {
            return false;
        }
        self.set_aside.push((key, now + SET_ASIDE));
        self.chase = None;
        true
    }

    /// The drop to walk over next: the one under way while it lies there and time remains,
    /// otherwise the nearest one within reach that was not given up.
    pub fn drop_to_collect(
        &mut self,
        drops: &[GroundDrop],
        at: Position,
        now: Duration,
    ) -> Option<(Position, i64)> {
        let place = |drop: &GroundDrop| Position::new(drop.x_cm, drop.z_cm);
        if let Some((id, since)) = self.collecting {
            match drops.iter().find(|drop| drop.id == id) {
                Some(drop) if now.saturating_sub(since) <= COLLECT_FOR => {
                    return Some((place(drop), distance(at, place(drop))));
                }
                Some(_) => self.given_up.push((id, now + SET_ASIDE)),
                None => {}
            }
            self.collecting = None;
        }
        let (drop, cm) = drops
            .iter()
            .filter(|drop| self.given_up.iter().all(|(id, _)| *id != drop.id))
            .map(|drop| (drop, distance(at, place(drop))))
            .filter(|(_, cm)| *cm <= COLLECT_RADIUS_CM)
            .min_by_key(|(_, cm)| *cm)?;
        self.collecting = Some((drop.id, now));
        Some((place(drop), cm))
    }

    /// The explorer left the chase to collect a drop; its headway clock starts again later.
    pub fn forget_chase(&mut self) {
        self.chase = None;
    }

    /// A drop walk was set aside for a fight; the timer restarts when it resumes.
    pub fn pause_collecting(&mut self) {
        self.collecting = None;
    }
}

fn distance(from: Position, to: Position) -> i64 {
    let dx = i64::from(to.x_cm) - i64::from(from.x_cm);
    let dz = i64::from(to.z_cm) - i64::from(from.z_cm);
    (dx * dx + dz * dz).isqrt()
}
