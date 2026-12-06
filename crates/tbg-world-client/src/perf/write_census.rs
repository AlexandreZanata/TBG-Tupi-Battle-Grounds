//! Diagnostic census of the components a frame wrote, by the game components beside them (`--features system-trace`).
//!
//! `TBG_WRITE_CENSUS=FILE` counts each frame the entities whose layout, text, colour,
//! transform or visibility was written, and keeps `FILE` at the mean per frame of the last
//! full window. A write costs more than its own store: a written `Node` is laid out again,
//! and a written `Transform` is propagated and extracted again. A scene in which nothing
//! happens should list only what moves on screen (`docs/perf/RULES.md`, F3).
//!
//! The feature gives components their names; a normal build has none to print.

use std::{collections::HashMap, fmt::Write as _, path::PathBuf};

use bevy::{
    ecs::{
        archetype::{Archetype, ArchetypeId},
        world::EntityRef,
    },
    prelude::*,
};

/// Frames in one window. The file is rewritten when a window closes.
const WINDOW: u32 = 300;
const GAME_TYPES: &str = "tbg_world_client::";
/// Game components named in one group, so a group stays one readable line.
const NAMED: usize = 3;
/// Parents looked at to name an entity that has no game component of its own.
const ANCESTORS: usize = 12;

#[derive(Resource)]
struct CensusOut(PathBuf);

#[derive(Default)]
struct Census {
    frames: u32,
    /// Entity writes in the open window, by written component and entity group.
    writes: HashMap<(&'static str, String), u32>,
    /// Game components of each archetype seen, empty when it has none.
    groups: HashMap<ArchetypeId, String>,
}

pub(super) fn install(app: &mut App) {
    let Some(path) = std::env::var_os("TBG_WRITE_CENSUS").map(PathBuf::from) else {
        return;
    };
    app.insert_resource(CensusOut(path))
        .add_systems(Last, count);
}

type Written<'w, 's, T> = Query<'w, 's, EntityRef<'static>, Changed<T>>;

#[allow(clippy::too_many_arguments)]
fn count(
    world: &World,
    out: Res<CensusOut>,
    nodes: Written<Node>,
    texts: Written<Text>,
    backgrounds: Written<BackgroundColor>,
    images: Written<ImageNode>,
    transforms: Written<Transform>,
    visibilities: Written<Visibility>,
    mut census: Local<Census>,
) {
    let census = &mut *census;
    tally(world, census, "Node", &nodes);
    tally(world, census, "Text", &texts);
    tally(world, census, "BackgroundColor", &backgrounds);
    tally(world, census, "ImageNode", &images);
    tally(world, census, "Transform", &transforms);
    tally(world, census, "Visibility", &visibilities);
    census.frames += 1;
    if census.frames == WINDOW {
        if std::fs::write(&out.0, report(census)).is_err() {
            warn!("Could not write the write census");
        }
        census.frames = 0;
        census.writes.clear();
    }
}

fn tally<T: Component>(
    world: &World,
    census: &mut Census,
    written: &'static str,
    entities: &Written<T>,
) {
    for entity in entities {
        let group = group_of(world, &mut census.groups, entity);
        *census.writes.entry((written, group)).or_default() += 1;
    }
}

/// The entity's game components, or those of its nearest ancestor that has any: a bone or a
/// text span is named by the character or panel it belongs to.
pub(super) fn group_of(
    world: &World,
    groups: &mut HashMap<ArchetypeId, String>,
    entity: EntityRef,
) -> String {
    let own = game_components(world, groups, entity.archetype());
    if !own.is_empty() {
        return own.to_owned();
    }
    let mut parent = entity.get::<ChildOf>().map(ChildOf::parent);
    for _ in 0..ANCESTORS {
        let Some(ancestor) = parent.and_then(|id| world.get_entity(id).ok()) else {
            break;
        };
        let named = game_components(world, groups, ancestor.archetype());
        if !named.is_empty() {
            return format!("under {named}");
        }
        parent = ancestor.get::<ChildOf>().map(ChildOf::parent);
    }
    "(engine components only)".to_owned()
}

fn game_components<'a>(
    world: &World,
    groups: &'a mut HashMap<ArchetypeId, String>,
    archetype: &Archetype,
) -> &'a str {
    groups.entry(archetype.id()).or_insert_with(|| {
        let mut names: Vec<String> = archetype
            .iter_components()
            .filter_map(|id| world.components().get_info(id))
            .filter_map(|info| info.name().strip_prefix(GAME_TYPES).map(str::to_owned))
            .collect();
        names.sort();
        let more = names.len().saturating_sub(NAMED);
        names.truncate(NAMED);
        let mut group = names.join(" + ");
        if more > 0 {
            let _ = write!(group, " + {more} more");
        }
        group
    })
}

fn report(census: &Census) -> String {
    let mut rows: Vec<_> = census.writes.iter().collect();
    rows.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
    let mut text = format!(
        "frames={} (entities written per frame, mean of the last window)\nper_frame written entities\n",
        census.frames
    );
    for ((written, group), count) in rows {
        let per_frame = f64::from(*count) / f64::from(census.frames);
        let _ = writeln!(text, "{per_frame:9.2} {written} {group}");
    }
    text
}
