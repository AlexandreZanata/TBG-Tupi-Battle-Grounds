//! Declarative gateway presentation: a few biome looks and where each passage places one (ADR-0061).

use super::{road::RoadLook, world_layout::Layout};
use bevy::prelude::*;
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};
use tbg_world_core::content::{PassageDefinition, PassageKind, RegionDefinition};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    looks: BTreeMap<String, Look>,
    placements: Vec<Style>,
    road_looks: BTreeMap<String, RoadLook>,
}

/// What one biome's portal is: its model, the solid parts a mount must pass between, and how
/// the energy, jewels, light and lettering are drawn on it. All anchors are model-space metres.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Look {
    pub asset: String,
    /// Authoring data shared with the core clearance test (`adr0061_gateway_clearance`), which
    /// reads the same file; the client checks it in its own tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub opening: Opening,
    /// Authoring data for the same clearance test: where the model's solid bases stand.
    #[cfg_attr(not(test), allow(dead_code))]
    pub pylons: Vec<Pylon>,
    pub veil: Veil,
    pub jewels: Vec<Jewel>,
    pub plaque: [f32; 3],
    pub palette: Palette,
    pub motes: Motes,
    pub light: Glow,
}

/// The free road between the pylons, before the placement scale.
#[derive(Deserialize)]
#[cfg_attr(not(test), allow(dead_code))]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Opening {
    pub half_width_m: f32,
    /// Minimum mounted clearance checked offline. The road remains open above it.
    pub height_m: f32,
}

/// A solid pylon base on the ground plane: centre and half extents in the model's x and z.
#[derive(Deserialize)]
#[cfg_attr(not(test), allow(dead_code))]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Pylon {
    pub x: f32,
    pub z: f32,
    pub half: [f32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Veil {
    pub size: [f32; 2],
    pub at: [f32; 3],
    pub shape: Shape,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Jewel {
    pub at: [f32; 3],
    pub size: [f32; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Palette {
    pub deep: [f32; 3],
    pub bright: [f32; 3],
}

/// Rising motes drawn inside the veil by its shader: no entities, no wire data.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Motes {
    pub density: f32,
    pub rise_m: f32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Glow {
    pub color: [f32; 3],
    pub lumens: f32,
    pub range_m: f32,
    pub height_m: f32,
}

/// Silhouette of the energy veil; each biome moves the same blue/cyan light differently.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum Shape {
    Curtain,
    Tendrils,
    Ripples,
    Shafts,
}

impl Shape {
    pub(super) fn code(self) -> f32 {
        match self {
            Self::Curtain => 0.,
            Self::Tendrils => 1.,
            Self::Ripples => 2.,
            Self::Shafts => 3.,
        }
    }
}

/// Where one passage places a look: the road side it stands on and its facade yaw.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Style {
    pub region: String,
    pub passage: String,
    pub look: String,
    pub road_entry_yaw_degrees: f32,
    pub front_yaw_degrees: f32,
    pub before_trigger_m: f32,
    pub scale: [f32; 3],
}

static CATALOG: LazyLock<File> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../assets/presentation/gateways.json"
    ))
    .expect("bundled gateway presentation catalog")
});

pub(super) fn looks() -> impl Iterator<Item = (&'static str, &'static Look)> {
    CATALOG
        .looks
        .iter()
        .map(|(name, look)| (name.as_str(), look))
}

#[cfg(test)]
pub(super) fn placements() -> &'static [Style] {
    &CATALOG.placements
}

#[derive(Clone, Copy)]
pub(in crate::game) struct Chosen {
    pub name: &'static str,
    pub style: &'static Style,
    pub look: &'static Look,
}

pub(in crate::game) fn style(
    region: &RegionDefinition,
    passage: &PassageDefinition,
) -> Option<Chosen> {
    if passage.kind() != PassageKind::Portal {
        return None;
    }
    let style = CATALOG
        .placements
        .iter()
        .find(|s| s.region == region.key() && s.passage == passage.key())?;
    let (name, look) = CATALOG.looks.get_key_value(&style.look)?;
    Some(Chosen {
        name: name.as_str(),
        style,
        look,
    })
}

pub(super) fn road_look(name: &str) -> Option<&'static RoadLook> {
    CATALOG.road_looks.get(name)
}

impl Style {
    pub(super) fn placement(&self, area: Rect, layout: &Layout) -> Transform {
        let rotation = Quat::from_rotation_y(self.front_yaw_degrees.to_radians());
        let normal =
            (Quat::from_rotation_y(self.road_entry_yaw_degrees.to_radians()) * Vec3::Z).xz();
        let half = area.half_size();
        let edge = (half.x / normal.x.abs().max(1e-6)).min(half.y / normal.y.abs().max(1e-6));
        let at = area.center() + normal * (edge + self.before_trigger_m);
        Transform::from_xyz(at.x, layout.height(at), at.y)
            .with_rotation(rotation)
            .with_scale(Vec3::from_array(self.scale))
    }
}

/// The look of the passages standing in a region: its biome ("" when it has none).
pub(in crate::game) fn biome(region: &str) -> &'static str {
    CATALOG
        .placements
        .iter()
        .find(|p| p.region == region)
        .map_or("", |p| p.look.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_frames_its_opening_with_two_pylons_and_a_veil_that_fills_it() {
        for (name, look) in looks() {
            assert_eq!(look.pylons.len(), 2, "{name}");
            let (left, right) = (&look.pylons[0], &look.pylons[1]);
            assert!(
                left.z.abs() < 2.0 && right.z.abs() < 2.0,
                "{name}: pylons stand on the gate line"
            );
            assert!(
                left.x < -look.opening.half_width_m && right.x > look.opening.half_width_m,
                "{name}: pylons flank the road"
            );
            // The veil spans the opening between the pylons and fades above the mounted clearance.
            assert!(
                look.veil.size[0] >= 2.0 * look.opening.half_width_m,
                "{name}: veil width"
            );
            assert!(
                look.veil.size[0] <= right.x - left.x,
                "{name}: veil inside the pylons"
            );
            assert!(
                look.veil.at[1] + look.veil.size[1] * 0.5 > look.opening.height_m,
                "{name}: veil height"
            );
            for jewel in &look.jewels {
                assert!(left.half.iter().chain(&right.half).all(|h| *h > 0.2));
                assert!(jewel.size[0] > 0.0 && jewel.size[1] > 0.0);
            }
        }
    }
}
