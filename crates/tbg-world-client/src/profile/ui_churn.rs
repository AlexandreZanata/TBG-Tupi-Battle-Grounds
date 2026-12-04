//! Profile-only count of UI components written each frame and of the client markers they carry.
//!
//! Any write through `Mut<Node>` marks the node changed, and a changed node makes
//! `bevy_ui` recompute the Taffy layout. Unconditional per-frame writes therefore cost a
//! layout pass every frame even when nothing visible moved; this observation names them.

use std::collections::BTreeMap;

use bevy::{ecs::query::QueryState, prelude::*};
use serde::Serialize;

/// Sample marker names on one recorded frame in this many, to keep the probe cheap.
const SOURCE_STRIDE: u32 = 30;
const CLIENT_PATH: &str = "tbg_world_client::";

#[derive(Default)]
pub(super) struct UiChurn {
    frames: u32,
    node: Vec<u32>,
    text: Vec<u32>,
    color: Vec<u32>,
    sampled_frames: u32,
    sources: BTreeMap<String, u32>,
}

#[derive(Serialize)]
pub(super) struct ChurnSummary {
    frames: u32,
    node_changed_per_frame: Spread,
    text_changed_per_frame: Spread,
    color_changed_per_frame: Spread,
    sampled_frames: u32,
    /// Changed `Node`s per sampled frame, by the first client component of the entity.
    node_sources: BTreeMap<String, u32>,
}

#[derive(Serialize)]
struct Spread {
    mean: f32,
    p50: u32,
    max: u32,
}

impl Spread {
    fn of(samples: &[u32]) -> Self {
        let mut ordered = samples.to_vec();
        ordered.sort_unstable();
        let mean =
            samples.iter().map(|&count| count as f32).sum::<f32>() / samples.len().max(1) as f32;
        Self {
            mean,
            p50: ordered.get(ordered.len() / 2).copied().unwrap_or(0),
            max: ordered.last().copied().unwrap_or(0),
        }
    }
}

impl UiChurn {
    pub(super) fn summary(&self) -> ChurnSummary {
        ChurnSummary {
            frames: self.frames,
            node_changed_per_frame: Spread::of(&self.node),
            text_changed_per_frame: Spread::of(&self.text),
            color_changed_per_frame: Spread::of(&self.color),
            sampled_frames: self.sampled_frames,
            node_sources: self.sources.clone(),
        }
    }
}

type ChurnQueries = (
    QueryState<Entity, Changed<Node>>,
    QueryState<(), Changed<Text>>,
    QueryState<(), Or<(Changed<TextColor>, Changed<BackgroundColor>)>>,
);

/// Exclusive so it can name components; it runs in `Last`, after the UI layout it explains.
pub(super) fn observe(world: &mut World, mut queries: Local<Option<ChurnQueries>>) {
    let (nodes, texts, colors) = queries.get_or_insert_with(|| {
        (
            world.query_filtered(),
            world.query_filtered(),
            world.query_filtered(),
        )
    });
    let changed: Vec<Entity> = nodes.iter(world).collect();
    let text = texts.iter(world).count() as u32;
    let color = colors.iter(world).count() as u32;
    let now = world.resource::<Time<Real>>().elapsed_secs();
    let Some(mut run) = world.get_resource_mut::<super::ProfileRun>() else {
        return;
    };
    if run.recording(now).is_none() {
        return;
    }
    let churn = &mut run.ui_churn;
    churn.frames += 1;
    churn.node.push(changed.len() as u32);
    churn.text.push(text);
    churn.color.push(color);
    if churn.frames % SOURCE_STRIDE != 0 {
        return;
    }
    churn.sampled_frames += 1;
    drop(run);
    let names: Vec<String> = changed
        .iter()
        .map(|&entity| client_marker(world, entity))
        .collect();
    let mut run = world.resource_mut::<super::ProfileRun>();
    for name in names {
        *run.ui_churn.sources.entry(name).or_default() += 1;
    }
}

fn client_marker(world: &World, entity: Entity) -> String {
    world
        .inspect_entity(entity)
        .ok()
        .and_then(|mut components| {
            components.find_map(|(_, info)| {
                let name = info.name().to_string();
                name.starts_with(CLIENT_PATH).then_some(name)
            })
        })
        .unwrap_or_else(|| "(no client component)".to_owned())
}
