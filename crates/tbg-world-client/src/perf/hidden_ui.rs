//! Diagnostic inventory of the UI nodes that are laid out but not shown (`--features system-trace`).
//!
//! `TBG_HIDDEN_UI=FILE` lists every subtree hidden with `Display::None`, largest first, beside
//! the count of nodes on screen. The engine walks a hidden node on every frame like a shown
//! one, so a closed panel that stays in the tree is paid for all session long
//! (`docs/perf/RULES.md`, F8). The list says which panels to spawn on open first.

use std::{collections::HashMap, fmt::Write as _, path::PathBuf};

use bevy::{ecs::world::EntityRef, prelude::*};

use super::write_census::group_of;

/// Frames between rewrites of the file.
const EVERY: u32 = 300;

#[derive(Resource)]
struct InventoryOut(PathBuf);

pub(super) fn install(app: &mut App) {
    let Some(path) = std::env::var_os("TBG_HIDDEN_UI").map(PathBuf::from) else {
        return;
    };
    app.insert_resource(InventoryOut(path))
        .add_systems(Last, inventory);
}

fn inventory(
    world: &World,
    out: Res<InventoryOut>,
    nodes: Query<(EntityRef, &Node)>,
    children: Query<&Children>,
    mut frames: Local<u32>,
    mut groups: Local<HashMap<bevy::ecs::archetype::ArchetypeId, String>>,
) {
    *frames += 1;
    if !(*frames).is_multiple_of(EVERY) {
        return;
    }
    let hidden = |entity: Entity| {
        nodes
            .get(entity)
            .is_ok_and(|(_, node)| node.display == Display::None)
    };
    let mut subtrees: Vec<(usize, String)> = Vec::new();
    let mut hidden_nodes = 0;
    for (entity, node) in &nodes {
        if node.display != Display::None {
            continue;
        }
        // A hidden node inside a hidden subtree is counted with its outermost ancestor.
        let mut parent = entity.get::<ChildOf>().map(ChildOf::parent);
        let mut nested = false;
        while let Some(ancestor) = parent {
            if hidden(ancestor) {
                nested = true;
                break;
            }
            parent = world.get::<ChildOf>(ancestor).map(ChildOf::parent);
        }
        if nested {
            continue;
        }
        let size = 1 + children
            .iter_descendants(entity.id())
            .filter(|child| nodes.contains(*child))
            .count();
        hidden_nodes += size;
        subtrees.push((size, group_of(world, &mut groups, entity)));
    }
    subtrees.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let total = nodes.iter().count();
    let mut text = format!(
        "nodes={total} hidden={hidden_nodes} shown={}\nnodes hidden_subtree\n",
        total - hidden_nodes
    );
    for (size, group) in subtrees {
        let _ = writeln!(text, "{size:5} {group}");
    }
    if std::fs::write(&out.0, text).is_err() {
        warn!("Could not write the hidden UI inventory");
    }
}
