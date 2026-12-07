//! Contract countdowns (`ADR-0067` P-04): the view carries period ends in server UNIX seconds but
//! not the server's time, so the client reads the wall clock once at startup and advances it with
//! Bevy's real-time clock. Frame code never reads the wall clock again (F4).

use bevy::prelude::*;

use super::demo::Demo;

#[derive(Resource, Clone, Copy, Default)]
pub(in crate::game) struct WallAnchor {
    unix: u64,
}

impl WallAnchor {
    /// The current UNIX second, measured from the startup anchor.
    pub(in crate::game) fn now(&self, time: &Time<Real>) -> u64 {
        self.unix + time.elapsed().as_secs()
    }
}

pub(super) fn setup(mut commands: Commands, demo: Option<Res<Demo>>) {
    let unix = if demo.is_some() {
        u64::from(Demo::now_unix())
    } else {
        web_time::SystemTime::now()
            .duration_since(web_time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    };
    commands.insert_resource(WallAnchor { unix });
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
    fn adr0067_countdown_formats_days_hours_and_minutes() {
        assert_eq!(left(0, 3 * 3600 + 5 * 60 + 30).as_deref(), Some("3:05"));
        assert_eq!(left(0, 2 * 86_400 + 7200).as_deref(), Some("2d 2h"));
        assert_eq!(left(100, 50), None);
    }
}
