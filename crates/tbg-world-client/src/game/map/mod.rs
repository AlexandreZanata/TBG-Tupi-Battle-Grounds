//! One north-up regional survey shared by the compact instrument and tactical route planner.

mod atlas;
mod chart;
mod chronicles;
mod fog;
mod icons;
mod interaction;
mod landmarks;
mod legend;
pub(super) use legend::update as update_legend;
mod layout;
mod markers;
mod places;
mod presentation;
mod radar;
mod route;
mod viewport;
mod zones;

use crate::game::{GameFrame, world_layout::Layout};
use bevy::prelude::*;
use places::Landmark;
use tbg_world_core::{
    RegionId,
    content::{Catalog, RegionDefinition},
};

pub(super) use atlas::sync as sync_atlas;
pub(super) use chronicles::{draw as draw_chronicles, needed as chronicles_needed};
pub(super) use interaction::{WorldInput, input, world_input_enabled};
pub(super) use landmarks::{populate as populate_places, update as update_places};
pub(super) use layout::setup;
pub(super) use markers::update as update_markers;
pub(super) use presentation::update;
pub(in crate::game) use radar::RadarPlugin;
pub(super) use route::draw as draw_route;
pub(super) use zones::update_hud as update_zone;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MapScale {
    Mini,
    Full,
}

impl MapScale {
    fn sheet_size(self, window: Rect) -> Vec2 {
        let span = window.size();
        span * (self.extent() / span.max_element())
    }

    /// Reproduce the rounded absolute anchor from the layout in the transform, including the marker's physical size.
    fn centered_icon(
        self,
        window: Rect,
        position: Vec2,
        diameter: f32,
        angle: f32,
        computed: &ComputedNode,
    ) -> UiTransform {
        let logical_per_px = computed.inverse_scale_factor();
        let anchor_px = (position * self.sheet_size(window) / logical_per_px).round();
        let nominal_px = Vec2::splat(diameter / logical_per_px);
        // A recycled or newly visible marker may not have its new layout size until PostUpdate.
        let drawn_px = if (computed.size() - nominal_px).abs().max_element() <= 1.0 {
            computed.size()
        } else {
            nominal_px.round()
        };
        let corner = (anchor_px - 0.5 * drawn_px) * logical_per_px;
        UiTransform {
            translation: Val2::px(corner.x, corner.y),
            rotation: Rot2::radians(angle),
            ..default()
        }
    }

    fn extent(self) -> f32 {
        match self {
            Self::Mini => 192.,
            Self::Full => 438.,
        }
    }
}

/// True when a world position fits cleanly inside the circular minimap ring (`Mini`) or square atlas (`Full`).
pub(super) fn in_radar_disc(scale: MapScale, window: Rect, at: Vec2) -> bool {
    if !window.contains(at) {
        return false;
    }
    if scale == MapScale::Full {
        return true;
    }
    let uv = (at - window.min) / window.size();
    (uv - Vec2::splat(0.5)).length() <= 0.44
}

/// The fullscreen atlas owns the screen while a gameplay HUD surface is underneath it.
#[derive(Component)]
pub(in crate::game) struct GameplayHud;

#[derive(Resource, Default)]
pub(in crate::game) struct TacticalMap {
    pub open: bool,
    consumed: bool,
    viewport: viewport::AtlasViewport,
    // Charts for regions without a dressed sector in the scene.
    charts: std::collections::BTreeMap<RegionId, MapSketch>,
}

#[derive(Resource, Default)]
pub(in crate::game) struct MapSketch {
    region: String,
    bounds: Rect,
    places: Vec<Landmark>,
    size: UVec2,
    base_pixels: Vec<u8>,
    fog_sig: Option<u64>,
    art: Option<Image>,
    handle: Handle<Image>,
    used_as_remote_chart: bool,
}

impl MapSketch {
    fn upload(&mut self, images: &mut Assets<Image>) {
        if let Some(art) = self.art.take() {
            self.handle = images.add(art);
            self.fog_sig = None;
        }
    }

    fn apply_fog(&mut self, images: &mut Assets<Image>, fog: &fog::FogView<'_>) {
        let sig = fog.signature();
        if self.fog_sig == Some(sig) {
            return;
        }
        if let Some(mut image) = images.get_mut(&self.handle)
            && let Some(data) = image.data.as_mut()
            && data.len() == self.base_pixels.len()
        {
            fog::composite(
                &self.base_pixels,
                data,
                self.size,
                self.bounds.min,
                chart::PIXELS_PER_M,
                fog,
            );
            self.fog_sig = Some(sig);
        }
    }

    pub(in crate::game) fn new(layout: &Layout, region: &RegionDefinition) -> Self {
        let places = places::landmarks(region);
        let (art, base_pixels, size) = chart::paint(layout, &places, region);
        Self {
            region: region.key().into(),
            bounds: layout.bounds,
            places,
            size,
            base_pixels,
            fog_sig: None,
            art: Some(art),
            handle: default(),
            used_as_remote_chart: false,
        }
    }
}

fn window_bounds(
    state: &TacticalMap,
    scale: MapScale,
    frame: &GameFrame,
    sketch: &MapSketch,
    catalog: &Catalog,
) -> Option<Rect> {
    if scale == MapScale::Full {
        let region = catalog.region(&sketch.region)?;
        let bounds = state
            .viewport
            .retained_bounds(atlas_focus(frame, catalog))?;
        return Some(viewport::translate(bounds, -viewport::world_offset(region)));
    }
    if frame
        .region_id
        .and_then(|id| catalog.region_by_id(id))
        .map(|r| r.key())
        != Some(sketch.region.as_str())
    {
        return None;
    }
    let local = frame.entities.iter().find(|e| e.local)?;
    let center = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
    let span = Vec2::splat(64.).min(sketch.bounds.size());
    let low = (center - span * 0.5).clamp(sketch.bounds.min, sketch.bounds.max - span);
    Some(Rect::from_corners(low, low + span))
}

fn atlas_focus(frame: &GameFrame, catalog: &Catalog) -> Option<Vec2> {
    let region = catalog.region_by_id(frame.region_id?)?;
    let local = frame.entities.iter().find(|actor| actor.local)?;
    Some(viewport::world_offset(region) + Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01)
}

impl TacticalMap {
    pub(in crate::game) fn take_remote_chart(&mut self, region: RegionId) -> Option<MapSketch> {
        self.charts.remove(&region)
    }

    /// Keep the surveyed atlas image when its graphics sector is retired.
    pub(in crate::game) fn retain_remote_chart(
        &mut self,
        catalog: &Catalog,
        sketch: &mut MapSketch,
    ) {
        if sketch.used_as_remote_chart
            && let Some(region) = catalog.region_id(&sketch.region)
        {
            self.charts.insert(region, std::mem::take(sketch));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(in crate::game) fn focus_region(&mut self, region: &RegionDefinition) {
        self.viewport
            .recenter(viewport::world_bounds(region).center());
    }

    pub(in crate::game) fn captures_input(&self) -> bool {
        self.open || self.consumed
    }
}
