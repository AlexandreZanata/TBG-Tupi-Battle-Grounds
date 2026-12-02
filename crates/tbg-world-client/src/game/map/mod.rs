//! One north-up regional survey shared by the compact instrument and tactical route planner.

mod chart;
mod icons;
mod interaction;
mod landmarks;
mod legend;
pub(super) use legend::update as update_legend;
mod layout;
mod markers;
mod places;
mod presentation;
mod route;
mod zones;

use crate::game::{GameFrame, world_layout::Layout};
use bevy::prelude::*;
use places::Landmark;
use tbg_world_core::{content::RegionDefinition, preview_region_key};

pub(super) use interaction::{input, world_input_enabled};
pub(super) use landmarks::{populate as populate_places, update as update_places};
pub(super) use layout::setup;
pub(super) use markers::update as update_markers;
pub(super) use presentation::update;
pub(super) use route::draw as draw_route;
pub(super) use zones::update_hud as update_zone;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MapScale {
    Mini,
    Full,
}

impl MapScale {
    fn extent(self) -> f32 {
        match self {
            Self::Mini => 202.,
            Self::Full => 438.,
        }
    }
}

/// The fullscreen atlas owns the screen while a gameplay HUD surface is underneath it.
#[derive(Component)]
pub(in crate::game) struct GameplayHud;

#[derive(Resource, Default)]
pub(in crate::game) struct TacticalMap {
    pub open: bool,
    consumed: bool,
}

#[derive(Resource)]
pub(in crate::game) struct MapSketch {
    region: String,
    bounds: Rect,
    places: Vec<Landmark>,
    art: Option<Image>,
    handle: Handle<Image>,
}

impl MapSketch {
    pub(in crate::game) fn new(layout: &Layout, region: &RegionDefinition) -> Self {
        let places = places::landmarks(region);
        let art = Some(chart::paint(layout, &places, region));
        Self {
            region: region.key().into(),
            bounds: layout.bounds,
            places,
            art,
            handle: default(),
        }
    }
}

fn window_bounds(scale: MapScale, frame: &GameFrame, sketch: &MapSketch) -> Option<Rect> {
    if frame.region_id.and_then(preview_region_key) != Some(sketch.region.as_str()) {
        return None;
    }
    if scale == MapScale::Full {
        return Some(sketch.bounds);
    }
    let local = frame.entities.iter().find(|e| e.local)?;
    let center = Vec2::new(local.draw_x_cm, local.draw_z_cm) * 0.01;
    let span = Vec2::splat(64.).min(sketch.bounds.size());
    let low = (center - span * 0.5).clamp(sketch.bounds.min, sketch.bounds.max - span);
    Some(Rect::from_corners(low, low + span))
}

impl TacticalMap {
    pub(in crate::game) fn captures_input(&self) -> bool {
        self.open || self.consumed
    }
}
