//! A single bundled texture atlas shared by live markers and chart callouts on every target.

use bevy::prelude::*;
use std::collections::BTreeMap;

#[derive(Resource)]
pub(in crate::game) struct MapIcons {
    pub texture: Handle<Image>,
    tiles: BTreeMap<String, Rect>,
}

impl MapIcons {
    pub(super) fn new(assets: &AssetServer) -> Self {
        let entries: Vec<String> = serde_json::from_str(include_str!(
            "../../../../../assets/ui/map_icons/index.json"
        ))
        .expect("bundled map icon directory must be valid JSON");
        let tiles = entries
            .into_iter()
            .enumerate()
            .map(|(i, key)| {
                let corner = Vec2::new((i % 6) as f32, (i / 6) as f32) * 64.;
                (key, Rect::from_corners(corner, corner + 64.))
            })
            .collect();
        Self {
            texture: assets.load("ui/map_icons/atlas.png"),
            tiles,
        }
    }
    /// Icons with no texture behind them, for tests that only build the nodes.
    #[cfg(test)]
    pub(super) fn blank() -> Self {
        Self {
            texture: default(),
            tiles: BTreeMap::new(),
        }
    }
    pub fn tile(&self, key: &str) -> Option<Rect> {
        self.tiles
            .get(key)
            .or_else(|| self.tiles.get("trail"))
            .copied()
    }
    pub fn image(&self, key: &str) -> ImageNode {
        ImageNode {
            image: self.texture.clone(),
            rect: self.tile(key),
            ..default()
        }
    }
}
