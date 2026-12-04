//! Render bounded, weather-responsive lights for the currently dressed region.

mod budget;
mod city;
mod fire;

use bevy::{pbr::MaterialPlugin, prelude::*};
use tbg_world_core::climate::{WeatherState, WorldTime};

use super::{ClientStatus, GameFrame, publish, world_dressing};

pub(super) struct LightingPlugin;

impl Plugin for LightingPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<fire::FireMaterial>::default())
            .add_systems(Startup, (budget::setup, fire::setup))
            .add_systems(
                Update,
                (city::dress, fire::update, budget::update)
                    .chain()
                    .after(publish)
                    .after(world_dressing::update),
            );
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FixtureKind {
    Lantern,
    Hearth,
    Kiln,
    Window,
}

impl FixtureKind {
    fn profile(self) -> (Color, f32, f32, f32) {
        match self {
            // Colour, lumens, range and source radius. The near pool alone emits light.
            Self::Lantern => (Color::srgb(1.0, 0.70, 0.43), 2_900.0, 8.0, 0.10),
            Self::Hearth => (Color::srgb(1.0, 0.61, 0.33), 5_000.0, 11.0, 0.24),
            Self::Kiln => (Color::srgb(1.0, 0.54, 0.27), 3_800.0, 9.0, 0.21),
            Self::Window => (Color::srgb(1.0, 0.65, 0.34), 1_650.0, 6.0, 0.17),
        }
    }

    fn exposure(self) -> f32 {
        match self {
            Self::Lantern => 0.11,
            Self::Hearth => 0.46,
            Self::Kiln => 0.17,
            Self::Window => 0.02,
        }
    }

    fn range_in_fog(self, fog: f32) -> f32 {
        self.profile().2 * (1.0 - 0.40 * fog)
    }
}

const IGNITION_GROUPS: usize = 4;

#[derive(Component, Clone, Copy)]
pub(in crate::game) struct Emitter {
    kind: FixtureKind,
    origin: Vec3,
    scale: f32,
    group: usize,
    priority: f32,
}

impl Emitter {
    /// The same world origin and night fade used by the visible open fires.
    pub(in crate::game) fn hearth_sound(&self, frame: &GameFrame) -> Option<(Vec3, f32)> {
        if !matches!(self.kind, FixtureKind::Hearth | FixtureKind::Kiln) {
            return None;
        }
        let strength = Conditions::at(frame).strength(self.kind, self.group);
        (strength > 0.002).then_some((self.origin, strength))
    }
}

#[derive(Clone, Copy, Default)]
struct Conditions {
    hour: Option<f32>,
    rainfall: f32,
    fog: f32,
    wind: Vec2,
}

/// The world is still on screen while the client recovers its view. Lights keep burning
/// through a resync or a region handover instead of going dark and being rebuilt.
pub(super) fn shows_world(status: ClientStatus) -> bool {
    matches!(
        status,
        ClientStatus::Active | ClientStatus::ResyncPending | ClientStatus::AwaitingBaseline
    )
}

impl Conditions {
    fn at(frame: &GameFrame) -> Self {
        if !shows_world(frame.status) {
            return Self::default();
        }
        let Some(climate) = frame.climate else {
            return Self::default();
        };
        let hour = WorldTime::at(climate.virtual_time_ms).ms_of_day as f32 / 3_600_000.0;
        let mut conditions = Self {
            hour: Some(hour),
            ..Self::default()
        };
        if let Some(WeatherState {
            precipitation_permille,
            fog_permille,
            wind_direction_turns,
            wind_speed_cm_s,
            ..
        }) = climate.weather
        {
            conditions.rainfall = f32::from(precipitation_permille) / 1000.0;
            conditions.fog = f32::from(fog_permille) / 1000.0;
            let bearing = f32::from(wind_direction_turns) * std::f32::consts::TAU / 65_536.0;
            let (x, z) = bearing.sin_cos();
            conditions.wind = Vec2::new(x, z) * (f32::from(wind_speed_cm_s) / 1_800.0).min(1.0);
        }
        conditions
    }

    fn strength(self, kind: FixtureKind, group: usize) -> f32 {
        let Some(hour) = self.hour else { return 0.0 };
        night(hour, group) * (1.0 - self.rainfall * kind.exposure())
    }
}

fn night(hour: f32, group: usize) -> f32 {
    let stagger = group as f32 * 0.15;
    let smooth = |start: f32, end: f32| {
        let t = ((hour - start) / (end - start)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    1.0 - smooth(5.35 + stagger, 6.45 + stagger) + smooth(17.9 + stagger, 18.8 + stagger)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn city_lights_survive_a_resync_but_not_a_closed_session() {
        use ClientStatus::*;
        for status in [Active, ResyncPending, AwaitingBaseline] {
            assert!(shows_world(status), "{status:?} must keep the lights");
        }
        for status in [Connecting, AwaitingRegion, Closed("test")] {
            assert!(!shows_world(status), "{status:?} has no world to light");
        }
    }

    #[test]
    fn c022_city_ignition_staggers_and_wraps_at_midnight() {
        for group in 0..IGNITION_GROUPS {
            assert_eq!(night(0.0, group), night(24.0, group));
            assert_eq!(night(12.0, group), 0.0);
            assert_eq!(night(22.0, group), 1.0);
            assert!(night(18.65, group) > night(18.35, group));
            assert!(night(6.25, group) < night(5.95, group));
        }
        assert!(night(18.4, 0) > night(18.4, IGNITION_GROUPS - 1));
        assert_eq!(Conditions::default().strength(FixtureKind::Lantern, 0), 0.0);
    }

    #[test]
    fn c022_sheltered_lamps_retain_more_light_during_rain() {
        let clear = Conditions {
            hour: Some(23.0),
            ..Conditions::default()
        };
        let rain = Conditions {
            rainfall: 1.0,
            fog: 1.0,
            ..clear
        };
        assert!(rain.strength(FixtureKind::Lantern, 0) > rain.strength(FixtureKind::Hearth, 0));
        assert!(
            FixtureKind::Lantern.range_in_fog(rain.fog)
                < FixtureKind::Lantern.range_in_fog(clear.fog)
        );
    }
}
