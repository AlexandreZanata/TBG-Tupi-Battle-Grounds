//! Client synchronization constants, action codes, and error types.

use std::time::Duration;

use tbg_world_core::{Direction, Facing, Pace};

/// Wire row actions of ADR-0027, ADR-0028, and ADR-0030.
pub(in crate::game) const ACTION_MOUNTING: u8 = 4;
pub(in crate::game) const ACTION_DISMOUNTING: u8 = 5;
pub(in crate::game) const ACTION_SHOOT: u8 = 6;
pub(in crate::game) const ACTION_RELOAD: u8 = 7;
pub(in crate::game) const ACTION_DUAL_ATTACK: u8 = 8;

// The wire budget is separate from accepted movement waiting for its baseline.
pub(super) const IN_FLIGHT_LIMIT: usize = 8;
/// Steering is sampled once per fixed step and never retried inside it, so other intents
/// leave it this much of the in-flight window.
pub(super) const STEERING_SLOTS: usize = 1;
pub(super) const MOVEMENT_HISTORY_LIMIT: usize = 64;
/// Twelve views (600 ms) cover the interpolation delay plus network jitter.
pub(super) const REMOTE_SAMPLES: usize = 12;
pub(super) const INTERPOLATION_DELAY: Duration = Duration::from_millis(200);
pub(super) const VIEW_STALE: Duration = Duration::from_millis(500);
pub(super) const VIEW_DEADLINE: Duration = Duration::from_secs(2);
pub(super) const RESYNC_INTERVAL: Duration = Duration::from_secs(1);
/// A refused strike (out of reach, unarmed, outside the encounter) is retried after four
/// ticks (200 ms) instead of on every receipt, which kept engaged auto-strikes near 20/s
/// and, with held steering, above the C008 inbound rate of 30 messages/s.
pub(super) const ATTACK_RETRY_TICKS: u64 = 4;

pub(super) type EntityKey = (u64, u64);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum SyncError {
    UnexpectedControl,
    InvalidSequence,
    InvalidPrediction,
    UnsupportedRegion,
}

impl SyncError {
    pub(in crate::game) const fn label(self) -> &'static str {
        match self {
            Self::UnexpectedControl => "Unexpected server control",
            Self::InvalidSequence => "Connection sequence could not be synchronized",
            Self::InvalidPrediction => "Local movement could not be synchronized",
            Self::UnsupportedRegion => "Region is unavailable in this catalog",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct PendingMove {
    pub seq: u64,
    pub direction: Direction,
    /// ADR-0062: walk or run, held with the direction.
    pub pace: Pace,
    /// The local fixed prediction step that sampled it.
    pub step: u64,
}

pub(in crate::game) fn decode_facing(facing: u8) -> Option<Facing> {
    Some(match facing {
        0 => Facing::North,
        1 => Facing::NorthEast,
        2 => Facing::East,
        3 => Facing::SouthEast,
        4 => Facing::South,
        5 => Facing::SouthWest,
        6 => Facing::West,
        7 => Facing::NorthWest,
        _ => return None,
    })
}
