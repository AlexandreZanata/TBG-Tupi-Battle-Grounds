//! Count enabled shadow-casting lights and configured cascades in the measured scene.

use bevy::{
    ecs::system::SystemParam,
    light::{CascadeShadowConfig, DirectionalLightShadowMap},
    prelude::*,
};

#[derive(SystemParam)]
pub(super) struct LightBudget<'w, 's> {
    directional: Query<
        'w,
        's,
        (
            &'static DirectionalLight,
            &'static CascadeShadowConfig,
            &'static InheritedVisibility,
        ),
    >,
    point: Query<'w, 's, (&'static PointLight, &'static InheritedVisibility)>,
    spot: Query<'w, 's, (&'static SpotLight, &'static InheritedVisibility)>,
    atlas: Option<Res<'w, DirectionalLightShadowMap>>,
}

impl LightBudget<'_, '_> {
    pub(super) fn snapshot(&self) -> serde_json::Value {
        let mut lights = 0;
        let mut cascades = 0;
        for (light, config, visibility) in &self.directional {
            if visibility.get() && light.illuminance > 0.0 && light.shadow_maps_enabled {
                lights += 1;
                cascades += config.bounds.len();
            }
        }
        serde_json::json!({
            "directional": lights,
            "directional_cascades": cascades,
            "directional_map_px": self.atlas.as_ref().map(|atlas| atlas.size),
            "point": self.point.iter().filter(|(light, visibility)| visibility.get() && light.intensity > 0.0 && light.shadow_maps_enabled).count(),
            "spot": self.spot.iter().filter(|(light, visibility)| visibility.get() && light.intensity > 0.0 && light.shadow_maps_enabled).count(),
        })
    }
}
