//! Compose region, celestial motion and the authoritative weather forecast into the shared sky.

mod celestial;
mod preview;
mod profiles;
mod weather;

use bevy::{
    light::EnvironmentMapLight,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};
use tbg_world_core::{
    RegionId,
    climate::{WeatherState, WorldTime},
};

use super::{WorldCamera, sky::Sky};
use crate::game::{
    GameCatalog, GameFrame, Session, publish,
    settings::{SettingsState, quality::Detail},
};
use celestial::{Celestial, smooth};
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

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Sky>::default())
            .init_resource::<Preview>()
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
            self.region = region;
        }
        self.elapsed = (self.elapsed + dt).min(BLEND_S);
        let weight = smooth(0.0, BLEND_S, self.elapsed);
        if weight >= 1.0 {
            self.from = None;
        }
        let shown = self.from.map_or(base, |from| from.mix(&base, weight));
        // The world clock carries across an epoch while the region packet arrives.
        // Keep the previous rendered weather during that short handoff.
        let target = weather.or(self.weather_from).or(self.shown_weather);
        let shown_weather = target.map(|target| {
            self.weather_from.map_or(target, |from| {
                from.interpolate(target, (weight * 1000.0).round() as u16)
            })
        });
        if weight >= 1.0 && weather.is_some() {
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
    mut camera: Query<(&mut DistanceFog, &mut EnvironmentMapLight), With<WorldCamera>>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut presentation: Local<Presentation>,
) {
    let Some(sky) = sky else { return };
    let (world_time, weather) = preview.sample().unwrap_or_else(|| {
        frame
            .climate
            .map_or((WorldTime::at(FALLBACK_TIME_MS), None), |climate| {
                (WorldTime::at(climate.virtual_time_ms), climate.weather)
            })
    });
    let dt = time.delta_secs();
    let tier = tier(settings.detail);
    if tier != 0 {
        let wind = weather.or(presentation.blend.shown_weather);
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
    let key = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id))
        .map_or("outer-forest", |region| region.key());
    let (base, weather) =
        presentation
            .blend
            .sample(frame.region_id, profiles::region(key), weather, blend_dt);
    let air = profiles::at_hour(base, world_time);
    let air = weather.map_or(air, |state| weather::shade(air, state));
    let lunar_days = catalog
        .0
        .climate()
        .map(|climate| climate.lunar_cycle_days());
    let celestial = Celestial::at(world_time, lunar_days);
    let params = sky_parameters(&air, celestial, tier, presentation.clouds.packed());
    if skies
        .get(&sky.0)
        .is_some_and(|material| material.extension.params != params)
        && let Some(mut material) = skies.get_mut(&sky.0)
    {
        material.extension.params = params;
    }
    for (mut fog, mut skylight) in &mut camera {
        fog.color = srgb(air.haze);
        let glow = air.fog_sun;
        fog.directional_light_color =
            Color::srgba(glow.x, glow.y, glow.z, glow.w * celestial.sun_strength);
        fog.falloff = FogFalloff::Linear {
            start: air.fog.x,
            end: air.fog.y,
        };
        skylight.intensity = air.skylight;
    }
    for (mut light, mut transform) in &mut sun {
        let solar = celestial.solar_light();
        let direction = if solar { celestial.sun } else { celestial.moon };
        transform.look_to(-direction, Vec3::Y);
        light.color = if solar {
            srgb(air.sun)
        } else {
            Color::srgb(0.62, 0.76, 1.0)
        };
        light.illuminance = if solar {
            air.sun_lux * celestial.sun_strength
        } else {
            490.0 * celestial.moon_strength
        };
        light.shadow_maps_enabled = solar && light.illuminance >= 50.0;
    }
    ambient.color = srgb(air.ambient);
    ambient.brightness = air.ambient_lux;
    clear.0 = srgb(air.haze);
}

fn srgb(c: Vec3) -> Color {
    Color::srgb(c.x, c.y, c.z)
}

fn linear(c: Vec3) -> Vec3 {
    let l = srgb(c).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Pack one shared atmosphere into the dome's uniform layout.
fn sky_parameters(a: &Atmosphere, celestial: Celestial, tier: u8, cloud: [Vec4; 2]) -> [Vec4; 13] {
    [
        linear(a.zenith).extend(a.brightness),
        linear(a.horizon).extend(a.warmth * celestial.daybreak),
        linear(a.haze).extend(a.mist),
        linear(a.cloud_lit).extend(a.cover),
        linear(a.cloud_shade).extend(a.softness),
        Vec4::new(0.0, a.cirrus, f32::from(tier), 1.0),
        a.ridges.extend(a.roughness),
        linear(a.ridge_tint).extend(a.ridge_mist),
        celestial.sun.extend(celestial.daybreak),
        celestial.moon.extend(celestial.moon_visibility),
        cloud[0],
        cloud[1],
        linear(a.sun).extend(celestial.sun_strength),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_weather_does_not_restart_the_regional_blend() {
        let mut blend = RegionBlend::default();
        let city = profiles::region("capital");
        let basin = profiles::region("river-basin");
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
}
