//! NPC quest markers (`ADR-0067` §7, P-06): the server's per-explorer marker values over the NPCs
//! of the current region, as pooled world badges and as marks on the map and minimap. The marks
//! are rebuilt only when the markers or the region change.

pub(in crate::game) mod glyph;
mod world;

use bevy::prelude::*;
use tbg_world_core::RegionId;

use super::{npcs::NpcDirectory, state::Chronicles};
use crate::game::GameFrame;

pub(super) use world::{needed as badges_needed, setup, update as update_world};

/// One NPC mark of the current region, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Mark {
    pub at: Vec2,
    pub marker: u8,
}

/// What the map, minimap and world badges draw: the marked NPCs and the trail of the region the
/// explorer stands in.
#[derive(Resource, Default)]
pub(in crate::game) struct ChronicleMarks {
    pub region: Option<RegionId>,
    pub marks: Vec<Mark>,
    /// Footprint centres the map draws when the trail is shown on it, in metres.
    pub trail: Vec<Vec2>,
    /// Some map or minimap mark is on screen; the map keeps drawing until it hid them.
    pub map_shown: bool,
    epoch: Option<u32>,
}

impl ChronicleMarks {
    pub(in crate::game) fn any(&self) -> bool {
        !self.marks.is_empty() || !self.trail.is_empty()
    }
}

/// Rebuild the marks when the server's markers or the explorer's region change.
pub(super) fn rebuild(
    frame: Res<GameFrame>,
    journal: Res<Chronicles>,
    npcs: Res<NpcDirectory>,
    mut marks: ResMut<ChronicleMarks>,
) {
    let epoch = Some(journal.markers_epoch);
    if marks.epoch == epoch && marks.region == frame.region_id {
        return;
    }
    let mut list: Vec<Mark> = frame
        .region_id
        .map(|region| {
            npcs.in_region(region)
                .filter_map(|npc| {
                    let marker = *journal.markers.get(&npc.id)?;
                    glyph::glyph(marker)?;
                    Some(Mark {
                        at: Vec2::new(npc.at.x_cm as f32, npc.at.z_cm as f32) * 0.01,
                        marker,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by_key(|m| glyph::priority(m.marker));
    let marks = &mut *marks;
    marks.epoch = epoch;
    if marks.region != frame.region_id {
        marks.region = frame.region_id;
    }
    if marks.marks != list {
        marks.marks = list;
    }
}
