//! Contract countdowns (`ADR-0067` P-04): every view carries the authority's UNIX time
//! (`periods.now_unix`) beside the period ends, so countdowns follow the server and never the
//! player's own clock. The clock re-anchors on each view and advances with Bevy's real-time
//! clock in between; nothing here reads the system clock (F4).

use bevy::prelude::*;

#[derive(Resource, Clone, Copy, Default)]
pub(in crate::game) struct ServerClock {
    unix: u64,
    at_secs: u64,
}

impl ServerClock {
    /// The server's UNIX second now, or `0` before the first view arrived.
    pub(in crate::game) fn now(&self, time: &Time<Real>) -> u64 {
        if self.unix == 0 {
            return 0;
        }
        self.unix + time.elapsed().as_secs().saturating_sub(self.at_secs)
    }

    /// Anchor to the authority's time carried by a view that just arrived.
    pub(super) fn sync(&mut self, server_unix: u32, time: &Time<Real>) {
        self.unix = u64::from(server_unix);
        self.at_secs = time.elapsed().as_secs();
    }
}

/// `h:mm` (or `Nd h h`) left until `end`, or `None` once it passed.
pub(in crate::game) fn left(now: u64, end: u32) -> Option<String> {
    let left = u64::from(end).checked_sub(now).filter(|s| *s > 0)?;
    let (days, hours, minutes) = (left / 86_400, (left % 86_400) / 3600, (left % 3600) / 60);
    Some(if days > 0 {
        format!("{days}d {hours}h")
    } else {
        format!("{hours}:{minutes:02}")
    })
}

#[cfg(test)]
mod tests {
    use super::left;

    #[test]
    fn adr0067_clock_follows_the_server_and_waits_for_a_view() {
        use bevy::prelude::*;
        let mut time = Time::<Real>::default();
        let mut clock = super::ServerClock::default();
        assert_eq!(clock.now(&time), 0, "no view yet");
        time.advance_by(std::time::Duration::from_secs(40));
        clock.sync(1_800_000_000, &time);
        assert_eq!(clock.now(&time), 1_800_000_000);
        time.advance_by(std::time::Duration::from_secs(90));
        assert_eq!(clock.now(&time), 1_800_000_090);
    }

    #[test]
    fn adr0067_countdown_formats_days_hours_and_minutes() {
        assert_eq!(left(0, 3 * 3600 + 5 * 60 + 30).as_deref(), Some("3:05"));
        assert_eq!(left(0, 2 * 86_400 + 7200).as_deref(), Some("2d 2h"));
        assert_eq!(left(100, 50), None);
    }
}
