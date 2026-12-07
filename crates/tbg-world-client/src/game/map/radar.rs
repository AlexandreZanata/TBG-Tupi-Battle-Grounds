//! Circular gold-bezeled minimap radar shader material synchronized with `MapSketch`.

use bevy::{
    prelude::*,
    reflect::TypePath,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    ui_render::{UiMaterialPlugin, prelude::UiMaterial},
};

#[derive(AsBindGroup, Asset, TypePath, Debug, Clone)]
pub(in crate::game) struct RadarMaterial {
    #[uniform(0)]
    pub uv_rect: Vec4,
    #[uniform(0)]
    pub rim_color: Vec4,
    #[uniform(0)]
    pub tint_color: Vec4,
    #[uniform(0)]
    pub flags: Vec4,
    #[texture(1)]
    #[sampler(2)]
    pub map_texture: Handle<Image>,
}

impl UiMaterial for RadarMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/radar_circle.wesl".into()
    }
}

pub(in crate::game) struct RadarPlugin;

impl Plugin for RadarPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(UiMaterialPlugin::<RadarMaterial>::default());
    }
}

/// Allocate the circular gold-bezeled radar material used by the compact top-right minimap.
pub(super) fn create_material(
    assets: &AssetServer,
    materials: &mut Assets<RadarMaterial>,
    rim: Color,
) -> Handle<RadarMaterial> {
    let rim_lin = rim.to_linear();
    materials.add(RadarMaterial {
        uv_rect: Vec4::new(0.0, 0.0, 1.0, 1.0),
        rim_color: Vec4::new(rim_lin.red, rim_lin.green, rim_lin.blue, rim_lin.alpha),
        tint_color: Vec4::new(1.04, 1.02, 1.00, 0.98),
        flags: Vec4::new(0.0, 0.024, 0.055, 0.34),
        map_texture: assets.load("ui/map_icons/atlas.png"),
    })
}

/// Update the shader texture and normalized UV sub-window from the active survey bounds.
pub(super) fn sync_material(
    materials: &mut Assets<RadarMaterial>,
    handle: &Handle<RadarMaterial>,
    texture: &Handle<Image>,
    bounds: Rect,
    window: Rect,
) {
    let span = bounds.size();
    if span.x <= 0.0 || span.y <= 0.0 {
        return;
    }
    let min_uv = (window.min - bounds.min) / span;
    let max_uv = (window.max - bounds.min) / span;
    let uv_rect = Vec4::new(min_uv.x, min_uv.y, max_uv.x, max_uv.y);
    let Some(mut mat) = materials.get_mut(handle) else {
        return;
    };
    if mat.map_texture != *texture {
        mat.map_texture = texture.clone();
    }
    if mat.uv_rect != uv_rect {
        mat.uv_rect = uv_rect;
    }
}
