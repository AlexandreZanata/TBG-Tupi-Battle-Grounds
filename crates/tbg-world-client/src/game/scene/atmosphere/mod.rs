//! Compose region, celestial motion and the authoritative weather forecast into the shared sky.

mod celestial;
mod lighting;
mod preview;
mod profiles;
mod regional;
mod uniform;
mod weather;

use bevy::{
    light::EnvironmentMapLight,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};
use tbg_world_core::{
    RegionId,
    climate::{WeatherState, WorldTime},
    content::RegionBiome,
};

use super::{WorldCamera, sky::Sky};
use crate::game::{
    GameCatalog, GameFrame, Session, publish,
    settings::{SettingsState, quality::Detail},
};
use celestial::{Celestial, smooth};
pub(in crate::game) use lighting::CelestialLight;
use preview::Preview;
use profiles::Atmosphere;
use weather::CloudDrift;

const BLEND_S: f32 = 2.4;
const UPDATE_S: f32 = 1.0 / 30.0;
const FALLBACK_TIME_MS: u64 = 36_000_000;

/// The main directional light follows the sun and gives way to the moon at night.
#[derive(Component)]
pub(in crate::game) struct Sun;

#[derive(Resource)]
pub(in crate::game) struct SkyMaterial(pub(in crate::game) Handle<Sky>);

pub(in crate::game) struct AtmospherePlugin;

#[derive(Clone, Copy)]
struct SkySample {
    time: WorldTime,
    weather: Option<WeatherState>,
    lunar_phase_offset_turns: u16,
}

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Sky>::default())
            .init_resource::<Preview>()
            .init_resource::<CelestialLight>()
            .add_systems(Startup, read_preview)
            .add_systems(Update, apply.after(publish));
    }
}

fn read_preview(session: Res<Session>, mut preview: ResMut<Preview>) {
    *preview = Preview::from_env(&session.endpoint);
}

#[derive(Default)]
struct RegionBlend {
    region: Option<RegionId>,
    elapsed: f32,
    from: Option<Atmosphere>,
    shown: Option<Atmosphere>,
    weather_from: Option<WeatherState>,
    shown_weather: Option<WeatherState>,
    /// Seconds the new region's forecast has been available. It starts on arrival, which can
    /// be later than the region packet, so a late forecast eases in instead of popping.
    weather_elapsed: f32,
}

impl RegionBlend {
    fn sample(
        &mut self,
        region: Option<RegionId>,
        base: Atmosphere,
        weather: Option<WeatherState>,
        dt: f32,
    ) -> (Atmosphere, Option<WeatherState>) {
        if self.region != region {
            let blend_passage = self.region.is_some() && region.is_some();
            self.from = self.shown.filter(|_| blend_passage);
            self.weather_from = self.shown_weather.filter(|_| blend_passage);
            if region.is_none() {
                self.shown_weather = None;
            }
            self.elapsed = if blend_passage { 0.0 } else { BLEND_S };
            self.weather_elapsed = self.elapsed;
            self.region = region;
        }
        self.elapsed = (self.elapsed + dt).min(BLEND_S);
        if weather.is_some() {
            self.weather_elapsed = (self.weather_elapsed + dt).min(BLEND_S);
        }
        let weight = smooth(0.0, BLEND_S, self.elapsed);
        if weight >= 1.0 {
            self.from = None;
        }
        let shown = self.from.map_or(base, |from| from.mix(&base, weight));
        // The world clock carries across an epoch while the region packet arrives.
        // Keep the previous rendered weather during that short handoff.
        let target = weather.or(self.weather_from).or(self.shown_weather);
        let weather_weight = smooth(0.0, BLEND_S, self.weather_elapsed);
        let shown_weather = target.map(|target| {
            self.weather_from.map_or(target, |from| {
                from.interpolate(target, (weather_weight * 1000.0).round() as u16)
            })
        });
        if weather_weight >= 1.0 && weather.is_some() {
            self.weather_from = None;
        }
        self.shown = Some(shown);
        self.shown_weather = shown_weather;
        (shown, shown_weather)
    }
}

#[derive(Default)]
struct Presentation {
    blend: RegionBlend,
    clouds: CloudDrift,
    until_update: f32,
    last_tier: Option<u8>,
}

/// Static clouds, drifting clouds, and drifting clouds with sun-facing shading taps.
const fn tier(detail: Detail) -> u8 {
    match detail {
        Detail::Low => 0,
        Detail::Medium => 1,
        Detail::High | Detail::Ultra => 2,
    }
}

#[allow(clippy::too_many_arguments)]
fn apply(
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    preview: Res<Preview>,
    time: Res<Time>,
    sky: Option<Res<SkyMaterial>>,
    mut skies: ResMut<Assets<Sky>>,
    mut camera: Query<
        (&mut DistanceFog, &mut EnvironmentMapLight, &Transform),
        (With<WorldCamera>, Without<Sun>),
    >,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut celestial_light: ResMut<CelestialLight>,
    mut presentation: Local<Presentation>,
) {
    let Some(sky) = sky else { return };
    let sample = preview.sample().unwrap_or_else(|| {
        frame.climate.map_or_else(
            || SkySample {
                time: WorldTime::at(FALLBACK_TIME_MS),
                weather: None,
                lunar_phase_offset_turns: 0,
            },
            |climate| SkySample {
                time: WorldTime::at(climate.virtual_time_ms),
                weather: climate.weather,
                lunar_phase_offset_turns: climate.lunar_phase_offset_turns,
            },
        )
    });
    let dt = time.delta_secs();
    let tier = tier(settings.detail);
    if tier != 0 {
        let wind = sample.weather.or(presentation.blend.shown_weather);
        presentation.clouds.advance(wind, dt);
    }
    presentation.until_update -= dt;
    let region_changed = presentation.blend.region != frame.region_id;
    if presentation.until_update > 0.0 && presentation.last_tier == Some(tier) && !region_changed {
        return;
    }
    let blend_dt = if presentation.last_tier.is_none() {
        0.0
    } else {
        (UPDATE_S - presentation.until_update).max(0.0)
    };
    presentation.until_update = UPDATE_S;
    presentation.last_tier = Some(tier);
    let region = frame.region_id.and_then(|id| catalog.0.region_by_id(id));
    let (key, biome, centre) = region.map_or(
        ("outer-forest", RegionBiome::Frontier, Vec2::ZERO),
        |region| {
            let bounds = region.bounds();
            let centre = Vec2::new(
                (bounds.min().x_cm + bounds.max().x_cm) as f32,
                (bounds.min().z_cm + bounds.max().z_cm) as f32,
            ) * 0.005;
            (region.key(), region.biome(), centre)
        },
    );
    let (base, weather) = presentation.blend.sample(
        frame.region_id,
        profiles::region(key, biome),
        sample.weather,
        blend_dt,
    );
    let air = profiles::at_hour(base, sample.time);
    let air = weather.map_or(air, |state| weather::shade(air, state));
    let (lunar_days, lunar) = catalog.0.climate().map_or_else(
        || (8, Default::default()),
        |climate| (climate.lunar_cycle_days(), climate.lunar()),
    );
    let phase = sample
        .time
        .lunar_phase_with_offset(lunar_days, sample.lunar_phase_offset_turns);
    let inclination = f32::from(lunar.orbit_inclination_millidegrees) * 0.001;
    let celestial = Celestial::at(sample.time, phase, inclination.to_radians(), weather);
    let transmitted = CelestialLight::sample(celestial, base.sun_lux, &air, lunar);
    let key_light = transmitted.key(celestial, &air, lunar);
    if *celestial_light != transmitted {
        *celestial_light = transmitted;
    }
    // The distant tiers shift with the eye (parallax); a quarter metre is far below a pixel.
    let eye = camera
        .iter()
        .next()
        .map_or(Vec3::ZERO, |(_, _, transform)| transform.translation);
    let eye = ((eye - Vec3::new(centre.x, 0.0, centre.y)) * 4.0).round() * 0.25;
    let params = uniform::pack(&air, celestial, tier, presentation.clouds.packed(), eye);
    if skies
        .get(&sky.0)
        .is_some_and(|material| material.extension.params != params)
        && let Some(mut material) = skies.get_mut(&sky.0)
    {
        material.extension.params = params;
    }
    for (mut fog, mut skylight, _) in &mut camera {
        fog.color = srgb(air.haze);
        fog.directional_light_color = key_light.fog_color;
        fog.falloff = FogFalloff::Linear {
            start: air.fog.x,
            end: air.fog.y,
        };
        skylight.intensity = air.skylight;
    }
    for (mut light, mut transform) in &mut sun {
        transform.look_to(-key_light.direction, key_light.up);
        light.color = key_light.color;
        light.illuminance = key_light.illuminance;
        light.shadow_maps_enabled = key_light.shadows(light.shadow_maps_enabled);
    }
    ambient.color = srgb(air.ambient);
    ambient.brightness = air.ambient_lux;
    clear.0 = srgb(air.haze);
}

fn srgb(c: Vec3) -> Color {
    Color::srgb(c.x, c.y, c.z)
}

/// Whether a landscape profile's atmosphere name has a table (ADR-0068).
pub(in crate::game) fn known(name: &str) -> bool {
    profiles::preset(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_weather_does_not_restart_the_regional_blend() {
        let mut blend = RegionBlend::default();
        let city = profiles::region("capital", RegionBiome::Frontier);
        let basin = profiles::region("river-basin", RegionBiome::Frontier);
        blend.sample(RegionId::new(1), city, Some(WeatherState::default()), 0.0);
        for rain in [180, 250, 300, 550] {
            blend.sample(
                RegionId::new(3),
                basin,
                Some(WeatherState {
                    precipitation_permille: rain,
                    ..WeatherState::default()
                }),
                0.6,
            );
        }
        assert!((blend.elapsed - BLEND_S).abs() < 1e-6);
        let (base, weather) = blend.sample(RegionId::new(3), basin, None, 0.1);
        assert!(base.haze.distance(basin.haze) < 1e-6);
        assert_eq!(weather.unwrap().precipitation_permille, 550);
    }

    #[test]
    fn a_forecast_that_arrives_after_the_regional_blend_eases_in_instead_of_popping() {
        let mut blend = RegionBlend::default();
        let city = profiles::region("capital", RegionBiome::Frontier);
        let basin = profiles::region("river-basin", RegionBiome::Frontier);
        let clear = WeatherState::default();
        blend.sample(RegionId::new(1), city, Some(clear), 0.0);
        // The new region's forecast is late: the geometry blend finishes without it.
        for _ in 0..12 {
            let (_, held) = blend.sample(RegionId::new(3), basin, None, 0.5);
            assert_eq!(
                held.unwrap().precipitation_permille,
                0,
                "keeps the last weather"
            );
        }
        let storm = WeatherState {
            precipitation_permille: 800,
            ..clear
        };
        let (_, first) = blend.sample(RegionId::new(3), basin, Some(storm), 0.1);
        assert!(
            first.unwrap().precipitation_permille < 100,
            "no one-frame jump"
        );
        let mut previous = first.unwrap().precipitation_permille;
        for _ in 0..30 {
            let (_, now) = blend.sample(RegionId::new(3), basin, Some(storm), 0.1);
            let now = now.unwrap().precipitation_permille;
            assert!(now >= previous);
            previous = now;
        }
        assert_eq!(previous, 800, "settles on the forecast");
    }
}
