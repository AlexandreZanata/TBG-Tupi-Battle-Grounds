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
    preview: Option<usize>,
    charts: Vec<MapSketch>,
}

#[derive(Resource)]
pub(in crate::game) struct MapSketch {
    region: String,
    bounds: Rect,
    places: Vec<Landmark>,
    size: UVec2,
    base_pixels: Vec<u8>,
    fog_sig: Option<u64>,
    art: Option<Image>,
    handle: Handle<Image>,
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
        }
    }
}

fn window_bounds(
    scale: MapScale,
    frame: &GameFrame,
    sketch: &MapSketch,
    catalog: &Catalog,
) -> Option<Rect> {
    if scale == MapScale::Full {
        return Some(sketch.bounds);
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

impl TacticalMap {
    fn chart<'a>(&'a self, local: &'a MapSketch) -> &'a MapSketch {
        if self.open {
            self.preview
                .and_then(|index| self.charts.get(index))
                .unwrap_or(local)
        } else {
            local
        }
    }

    fn chart_mut<'a>(&'a mut self, local: &'a mut MapSketch) -> &'a mut MapSketch {
        if self.open
            && let Some(index) = self.preview
            && index < self.charts.len()
        {
            return &mut self.charts[index];
        }
        local
    }

    pub(in crate::game) fn show(
        &mut self,
        id: RegionId,
        local: RegionId,
        catalog: &Catalog,
        images: &mut Assets<Image>,
    ) {
        self.preview = if id == local {
            None
        } else {
            catalog.region_by_id(id).map(|region| {
                if let Some(index) = self.charts.iter().position(|s| s.region == region.key()) {
                    return index;
                }
                let layout = crate::game::world_layout::build(region, catalog);
                let mut sketch = MapSketch::new(&layout, region);
                sketch.upload(images);
                self.charts.push(sketch);
                self.charts.len() - 1
            })
        };
    }

    pub(in crate::game) fn captures_input(&self) -> bool {
        self.open || self.consumed
    }
}
