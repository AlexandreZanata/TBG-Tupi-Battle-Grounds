//! Presentation cues: the visible moments (muzzle release, contact, footfall, defeat) other senses follow.
//!
//! Effects, locomotion and the avatar presenter push a cue at the frame where the
//! player sees the moment. Audio drains the queue after `PostUpdate`, so sound follows
//! the presented timeline instead of snapshot arrival. Presentation only.

use bevy::prelude::*;

/// A cue waiting longer than this was not presented in time and is dropped unheard.
pub(in crate::game) const STALE_CUE_S: f32 = 0.4;
/// The queue never grows without a consumer.
const MAX_PENDING: usize = 96;

/// Ground material under a footfall, read from the dressed region layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(in crate::game) enum Surface {
    #[default]
    Grass,
    Dirt,
    Mud,
    Water,
}

impl Surface {
    /// The manifest `surface` value of this ground.
    pub(in crate::game) const fn key(self) -> &'static str {
        match self {
            Self::Grass => "grass",
            Self::Dirt => "dirt",
            Self::Mud => "mud",
            Self::Water => "water",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) enum CueKind {
    /// A projectile left the weapon. `burst` numbers the barrels of one confirmed shot.
    Shot { weapon_id: u8, seq: u16, burst: u8 },
    /// The first projectile of a confirmed shot reached its contact point.
    Impact { weapon_id: u8, seq: u16 },
    /// The shot or reload phase crossed one of its profile's markers (ART-015 audio markers):
    /// `marker` indexes `presentation::profile::MARKERS`.
    Foley { weapon_id: u8, seq: u16, marker: u8 },
    /// A close strike pose started, including the locally anticipated one.
    Strike,
    /// A foot touched the ground.
    Footfall { run: bool, surface: Surface },
    /// The visible damage reaction started.
    Hit,
    /// The visible defeat started.
    Defeat,
    /// The defeat animation reached the ground.
    BodyFall,
    /// An Evolution visibly grew the body.
    Growth,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::game) struct Cue {
    /// The authoritative lifetime the moment belongs to (shooter, walker or victim).
    pub source: (u64, u64),
    /// World position in meters.
    pub at: Vec3,
    pub kind: CueKind,
    /// Presentation time (`Time::elapsed_secs`) at which the moment is visible.
    pub due: f32,
}

#[derive(Resource, Default)]
pub(in crate::game) struct PresentationCues {
    queue: Vec<Cue>,
}

impl PresentationCues {
    pub(in crate::game) fn push(&mut self, cue: Cue) {
        if self.queue.len() >= MAX_PENDING {
            self.queue.remove(0);
        }
        self.queue.push(cue);
    }

    /// Move every cue whose moment has come into `out`, in push order. Stale ones are dropped.
    pub(in crate::game) fn take_due(&mut self, now: f32, out: &mut Vec<Cue>) {
        self.queue.retain(|cue| {
            if cue.due > now {
                return true;
            }
            if now - cue.due <= STALE_CUE_S {
                out.push(*cue);
            }
            false
        });
    }

    /// A new region or epoch owes nothing to the scene that was left.
    pub(in crate::game) fn clear(&mut self) {
        self.queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(due: f32, seq: u16) -> Cue {
        Cue {
            source: (7, 1),
            at: Vec3::ZERO,
            kind: CueKind::Shot {
                weapon_id: 3,
                seq,
                burst: 0,
            },
            due,
        }
    }

    #[test]
    fn delayed_bursts_wait_and_stale_or_abandoned_cues_are_never_replayed() {
        let mut cues = PresentationCues::default();
        cues.push(cue(1.000, 1));
        cues.push(cue(1.048, 2));
        cues.push(cue(0.200, 3));
        let mut due = Vec::new();
        cues.take_due(1.010, &mut due);
        // The first barrel sounds now, the second waits, the stale one is discarded.
        assert_eq!(due.len(), 1);
        assert!(matches!(due[0].kind, CueKind::Shot { seq: 1, .. }));
        due.clear();
        cues.take_due(1.050, &mut due);
        assert!(matches!(due[0].kind, CueKind::Shot { seq: 2, .. }));
        due.clear();
        cues.take_due(9.0, &mut due);
        assert!(due.is_empty());

        for i in 0..200 {
            cues.push(cue(20.0, i));
        }
        cues.clear();
        cues.take_due(20.0, &mut due);
        assert!(due.is_empty());
    }
}
