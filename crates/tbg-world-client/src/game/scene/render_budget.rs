//! Applies the graphics profile's render budget (`settings::graphics`) to the world camera,
//! the sun's shadow map and local light shadows, on the first frame and on every change.

use bevy::{light::DirectionalLightShadowMap, prelude::*, render::renderer::RenderAdapter};

use super::{WorldCamera, antialias, look};
use crate::game::settings::{
    SettingsState,
    graphics::{Antialiasing, ContactShade},
    hardware::supports_temporal,
    quality::Detail,
};

/// Whether a point or spot light's model asked for shadows, kept so a profile that drops
/// light shadows can give them back.
#[derive(Component)]
pub(in crate::game) struct AuthoredShadows(bool);

pub(in crate::game) struct AppliedBudget {
    camera: Entity,
    detail: Detail,
    antialiasing: Antialiasing,
    contact_shade: ContactShade,
}

/// Runs before the first frame is extracted, so the renderer never builds the passes of a
/// profile this machine does not use.
pub(in crate::game) fn apply(
    settings: Res<SettingsState>,
    adapter: Option<Res<RenderAdapter>>,
    camera: Query<Entity, With<WorldCamera>>,
    shadow_map: Option<ResMut<DirectionalLightShadowMap>>,
    mut commands: Commands,
    mut applied: Local<Option<AppliedBudget>>,
) {
    let Ok(camera) = camera.single() else {
        return;
    };
    let budget = settings.detail.budget();
    let temporal_supported = supports_temporal(adapter.as_deref());
    let temporal = budget.antialiasing == Antialiasing::Temporal && temporal_supported;
    let antialiasing = if temporal {
        Antialiasing::Temporal
    } else {
        Antialiasing::Fxaa
    };
    let contact_shade = if temporal {
        budget.contact_shade
    } else {
        ContactShade::Off
    };
    let previous = applied.as_ref().filter(|state| state.camera == camera);
    let change_aa = previous.is_none_or(|state| state.antialiasing != antialiasing);
    let change_shade = previous.is_none_or(|state| state.contact_shade != contact_shade);
    if !change_aa && !change_shade && previous.is_some_and(|state| state.detail == settings.detail)
    {
        return;
    }
    info!("Graphics profile {:?}: {budget:?}", settings.detail);
    let mut entity = commands.entity(camera);
    if change_aa {
        antialias::clear(&mut entity);
        antialias::configure(&mut entity, antialiasing, temporal_supported);
    }
    if change_aa || change_shade {
        look::contact_shade(&mut entity, contact_shade);
    }
    *applied = Some(AppliedBudget {
        camera,
        detail: settings.detail,
        antialiasing,
        contact_shade,
    });
    if let Some(mut shadow_map) = shadow_map
        && shadow_map.size != budget.sun_shadow_map
    {
        shadow_map.size = budget.sun_shadow_map;
    }
}

/// Lights arrive with region models at any time, so each one is checked as it appears and
/// again when the profile changes; a light is only written when its state must change.
pub(in crate::game) fn light_shadows(
    settings: Res<SettingsState>,
    mut commands: Commands,
    mut points: Query<(Entity, &mut PointLight, Option<&AuthoredShadows>)>,
    mut spots: Query<(Entity, &mut SpotLight, Option<&AuthoredShadows>)>,
) {
    let allowed = settings.detail.budget().light_shadows;
    for (entity, mut light, authored) in &mut points {
        // Remember first: a light seen while shadows are off must keep its authored value.
        let authored = remember(&mut commands, entity, authored, light.shadow_maps_enabled);
        let wanted = allowed && authored;
        if light.shadow_maps_enabled != wanted {
            light.shadow_maps_enabled = wanted;
        }
    }
    for (entity, mut light, authored) in &mut spots {
        // Remember first: a light seen while shadows are off must keep its authored value.
        let authored = remember(&mut commands, entity, authored, light.shadow_maps_enabled);
        let wanted = allowed && authored;
        if light.shadow_maps_enabled != wanted {
            light.shadow_maps_enabled = wanted;
        }
    }
}

fn remember(
    commands: &mut Commands,
    entity: Entity,
    authored: Option<&AuthoredShadows>,
    current: bool,
) -> bool {
    match authored {
        Some(authored) => authored.0,
        None => {
            commands.entity(entity).insert(AuthoredShadows(current));
            current
        }
    }
}
