//! Per-region atmosphere (ENV04–ENV06): sky dome, fog, sun, ambient and skylight follow the
//! region's declarative profile and blend smoothly across a passage.
//!
//! The profile is written once per change (region, quality tier or prepared climate), never
//! every frame, so the sky material is not re-uploaded while nothing moves.

mod profiles;

use bevy::{
    light::EnvironmentMapLight,
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};
use tbg_world_core::RegionId;

pub(crate) use profiles::{Atmosphere, TimeOfDay, Weather};

use super::{WorldCamera, sky::Sky};
use crate::game::{GameCatalog, GameFrame, settings::SettingsState, settings::quality::Detail};

/// Seconds a passage takes to carry one region's air into the next.
const BLEND_S: f32 = 2.4;
/// Cloud drift in noise tiles per second on the tiers that animate.
const DRIFT: f32 = 0.0011;
/// Yaw of the daytime sun (Bevy YXZ euler y); shared by every profile.
const SUN_YAW: f32 = -0.74;

/// The scene's sun; only this light follows the atmosphere.
#[derive(Component)]
pub(in crate::game) struct Sun;

#[derive(Resource)]
pub(in crate::game) struct SkyMaterial(pub(in crate::game) Handle<Sky>);

/// Prepared hour and weather. ponytail: read once from `TBG_TIME_OF_DAY` / `TBG_WEATHER` for
/// captures; a server world clock will drive it once the game has one.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub(in crate::game) struct Climate {
    time: TimeOfDay,
    weather: Weather,
}

impl Climate {
    fn from_env() -> Self {
        let read = |name: &str| std::env::var(name).unwrap_or_default().to_ascii_lowercase();
        Self {
            time: TimeOfDay::parse(&read("TBG_TIME_OF_DAY")).unwrap_or_default(),
            weather: Weather::parse(&read("TBG_WEATHER")).unwrap_or_default(),
        }
    }
}

pub(in crate::game) struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<Sky>::default())
            .insert_resource(Climate::from_env())
            .add_systems(Update, apply);
    }
}

#[derive(Default)]
struct Blend {
    region: Option<RegionId>,
    shown: Option<Atmosphere>,
    from: Option<Atmosphere>,
    target: Option<Atmosphere>,
    t: f32,
    tier: Option<u8>,
}

/// Sky quality per graphics profile: static clouds, drifting clouds, sun-shaded clouds.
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
    climate: Res<Climate>,
    time: Res<Time>,
    sky: Option<Res<SkyMaterial>>,
    mut skies: ResMut<Assets<Sky>>,
    mut camera: Query<(&mut DistanceFog, &mut EnvironmentMapLight), With<WorldCamera>>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    mut blend: Local<Blend>,
) {
    let Some(sky) = sky else { return };
    let key = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id))
        .map_or("outer-forest", |region| region.key());
    let target = climate
        .weather
        .apply(climate.time.apply(profiles::region(key)));
    let tier = tier(settings.detail);
    // The first region after login appears at once; later passages blend.
    let snap = blend.region.is_none() || blend.shown.is_none();
    if blend.region != frame.region_id {
        blend.region = frame.region_id;
    }
    if blend.target != Some(target) {
        blend.from = if snap { None } else { blend.shown };
        blend.target = Some(target);
        blend.t = 0.0;
    }
    if blend.t >= 1.0 && blend.tier == Some(tier) {
        return;
    }
    blend.t = if blend.from.is_none() {
        1.0
    } else {
        (blend.t + time.delta_secs() / BLEND_S).min(1.0)
    };
    let eased = blend.t * blend.t * (3.0 - 2.0 * blend.t);
    let shown = blend.from.map_or(target, |from| from.mix(&target, eased));
    blend.shown = Some(shown);
    blend.tier = Some(tier);
    if let Some(mut material) = skies.get_mut(&sky.0) {
        material.extension.params = sky_parameters(&shown, tier);
    }
    for (mut fog, mut skylight) in &mut camera {
        fog.color = srgb(shown.haze);
        let glow = shown.fog_sun;
        fog.directional_light_color = Color::srgba(glow.x, glow.y, glow.z, glow.w);
        fog.falloff = FogFalloff::Linear {
            start: shown.fog.x,
            end: shown.fog.y,
        };
        skylight.intensity = shown.skylight;
    }
    for (mut light, mut transform) in &mut sun {
        light.color = srgb(shown.sun);
        light.illuminance = shown.sun_lux;
        transform.rotation = Quat::from_euler(EulerRot::YXZ, SUN_YAW, shown.sun_pitch, 0.0);
    }
    ambient.color = srgb(shown.ambient);
    ambient.brightness = shown.ambient_lux;
    clear.0 = srgb(shown.haze);
}

fn srgb(c: Vec3) -> Color {
    Color::srgb(c.x, c.y, c.z)
}

fn linear(c: Vec3) -> Vec3 {
    let l = srgb(c).to_linear();
    Vec3::new(l.red, l.green, l.blue)
}

/// Pack a profile into the dome's uniform layout (see `SkyDome::params`).
fn sky_parameters(a: &Atmosphere, tier: u8) -> [Vec4; 8] {
    let drift = if tier == 0 { 0.0 } else { DRIFT };
    [
        linear(a.zenith).extend(a.brightness),
        linear(a.horizon).extend(a.warmth),
        linear(a.haze).extend(a.mist),
        linear(a.cloud_lit).extend(a.cover),
        linear(a.cloud_shade).extend(a.softness),
        Vec4::new(drift, a.cirrus, f32::from(tier), 1.0),
        a.ridges.extend(a.roughness),
        linear(a.ridge_tint).extend(a.ridge_mist),
    ]
}
