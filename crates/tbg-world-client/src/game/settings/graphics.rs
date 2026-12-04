//! Resolves all supported graphics presets into the budgets consumed by the renderer.

use serde::{Deserialize, Serialize};

pub const POINT_LIGHT_POOL_SIZE: usize = 24;

#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Deserialize, Serialize)]
pub enum Detail {
    Low,
    Medium,
    #[default]
    High,
    /// Stored as `Ultra`, the name the previous client knows: it resets every preference when it
    /// reads an unknown preset, so a rollback must find a spelling it accepts.
    #[serde(rename = "Ultra", alias = "ExtraHigh", alias = "Extra-High")]
    ExtraHigh,
}

impl Detail {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::ExtraHigh => "Extra-High",
        }
    }

    pub const fn configuration(self) -> GraphicsConfiguration {
        match self {
            Self::Low => LOW,
            Self::Medium => MEDIUM,
            Self::High => HIGH,
            Self::ExtraHigh => EXTRA_HIGH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct GraphicsConfiguration {
    pub render_scale: f32,
    pub anisotropic_filter: u16,
    pub vegetation_distance: f32,
    pub cover_skip_quarters: u8,
    pub vegetation_wind: bool,
    /// Maximum active birds, ground animals and insects, in that order.
    pub ambient_life: [usize; 3],
    pub cloud_quality: u8,
    pub fire_quality: u8,
    pub point_lights: usize,
    pub point_light_shadows: usize,
}

// Keep the existing presentation values until paired quality and performance captures justify
// changing them. Texture filtering only changes sampling; the same mip chains remain available.
const HIGH: GraphicsConfiguration = GraphicsConfiguration {
    render_scale: 1.0,
    anisotropic_filter: 8,
    vegetation_distance: 1.0,
    cover_skip_quarters: 0,
    vegetation_wind: true,
    ambient_life: [12, 8, 16],
    cloud_quality: 2,
    fire_quality: 2,
    point_lights: 12,
    point_light_shadows: 1,
};

const LOW: GraphicsConfiguration = GraphicsConfiguration {
    anisotropic_filter: 2,
    vegetation_distance: 0.55,
    cover_skip_quarters: 2,
    vegetation_wind: false,
    ambient_life: [4, 3, 6],
    cloud_quality: 0,
    fire_quality: 0,
    point_lights: 4,
    point_light_shadows: 0,
    ..HIGH
};

const MEDIUM: GraphicsConfiguration = GraphicsConfiguration {
    anisotropic_filter: 4,
    vegetation_distance: 0.72,
    cover_skip_quarters: 1,
    vegetation_wind: false,
    ambient_life: [8, 5, 10],
    cloud_quality: 1,
    fire_quality: 1,
    point_lights: 8,
    point_light_shadows: 0,
    ..HIGH
};

const EXTRA_HIGH: GraphicsConfiguration = GraphicsConfiguration {
    anisotropic_filter: 16,
    vegetation_distance: 1.28,
    ambient_life: [16, 10, 20],
    fire_quality: 3,
    point_lights: POINT_LIGHT_POOL_SIZE,
    point_light_shadows: 2,
    ..HIGH
};
