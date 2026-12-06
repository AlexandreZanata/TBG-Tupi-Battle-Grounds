//! Render budget of each graphics profile: internal resolution, antialiasing, contact shade
//! and shadow maps.
//!
//! High is the reference look and keeps every value the world camera used before profiles
//! carried render budgets. Low and Medium trade image detail for frame rate on weak hardware;
//! Ultra adds detail where the machine has headroom.

use serde::Serialize;

use super::quality::Detail;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
pub enum Antialiasing {
    /// TAA with its depth and motion-vector prepasses, where the renderer supports it.
    Temporal,
    /// Single-pass FXAA: no prepass and no history.
    Fxaa,
}

/// Screen-space ambient occlusion quality; `Off` also drops the normal prepass.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
pub enum ContactShade {
    Off,
    Medium,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct RenderBudget {
    /// Fraction of the window's width and height the world is rendered at before it is
    /// stretched to the window. The interface is always drawn at full resolution.
    pub render_scale: f32,
    pub antialiasing: Antialiasing,
    /// Contact shade only runs on the temporal path, whose history hides its sampling noise.
    pub contact_shade: ContactShade,
    /// Square sun shadow-map size in texels.
    pub sun_shadow_map: usize,
    /// Whether point and spot lights keep the shadows their models author.
    pub light_shadows: bool,
    /// Light motes one Ancestral Materialization draws (ADR-0061). Simultaneous effects share
    /// this number, so a crowd at a gateway costs no more than one traveller.
    pub transit_particles: u32,
}

const HIGH: RenderBudget = RenderBudget {
    render_scale: 1.0,
    antialiasing: Antialiasing::Temporal,
    contact_shade: ContactShade::Medium,
    sun_shadow_map: 2048,
    light_shadows: true,
    transit_particles: 384,
};

const ULTRA: RenderBudget = RenderBudget {
    contact_shade: ContactShade::High,
    sun_shadow_map: 4096,
    transit_particles: 768,
    ..HIGH
};

const MEDIUM: RenderBudget = RenderBudget {
    render_scale: 0.85,
    contact_shade: ContactShade::Off,
    light_shadows: false,
    transit_particles: 192,
    ..HIGH
};

const LOW: RenderBudget = RenderBudget {
    render_scale: 0.6,
    antialiasing: Antialiasing::Fxaa,
    contact_shade: ContactShade::Off,
    sun_shadow_map: 1024,
    light_shadows: false,
    transit_particles: 96,
};

impl Detail {
    pub const fn budget(self) -> RenderBudget {
        match self {
            Self::Low => LOW,
            Self::Medium => MEDIUM,
            Self::High => HIGH,
            Self::Ultra => ULTRA,
        }
    }
}
