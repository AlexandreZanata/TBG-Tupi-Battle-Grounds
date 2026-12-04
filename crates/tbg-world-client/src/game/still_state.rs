//! Profile-only text dump of the frozen scene next to a still capture.
//!
//! Two captures of one build should be pixel-identical. When they are not, diffing their
//! dumps names the entity, component or material that carried a different value into the
//! frame, instead of guessing from the image.

use std::path::Path;

use bevy::{prelude::*, reflect::TypeRegistry};

/// Components whose debug text names asset slots or render bookkeeping rather than scene
/// state; their identifiers depend on load and system order, not on what is drawn.
const SKIPPED: [&str; 4] = ["Handle", "Mesh3d", "MeshMaterial", "RenderEntity"];

pub(super) fn write(world: &mut World, path: &Path) {
    let entities: Vec<Entity> = world.query::<Entity>().iter(world).collect();
    let registry = world.resource::<AppTypeRegistry>().clone();
    let registry = registry.read();
    let mut blocks: Vec<String> = entities
        .into_iter()
        .map(|entity| describe(world, &registry, entity))
        .collect();
    blocks.sort_unstable();
    let mut materials: Vec<String> = world
        .resource::<Assets<StandardMaterial>>()
        .iter()
        .map(|(_, material)| format!("{material:?}"))
        .collect();
    materials.sort_unstable();
    let text = format!(
        "# entities {}\n{}\n# standard materials {}\n{}\n",
        blocks.len(),
        blocks.join("\n"),
        materials.len(),
        materials.join("\n")
    );
    match std::fs::write(path, text) {
        Ok(()) => info!("Still state written to {}", path.display()),
        Err(error) => warn!("Still state not written to {}: {error}", path.display()),
    }
}

/// One entity as sorted `component = value` lines; unreflected components keep their name.
fn describe(world: &World, registry: &TypeRegistry, entity: Entity) -> String {
    let Ok(components) = world.inspect_entity(entity) else {
        return String::new();
    };
    let mut lines: Vec<String> = components
        .filter_map(|(_, info)| {
            let name = info.name().to_string();
            if SKIPPED.iter().any(|skipped| name.contains(skipped)) {
                return None;
            }
            let value = info
                .type_id()
                .and_then(|id| registry.get(id))
                .and_then(|registration| registration.data::<ReflectComponent>())
                .and_then(|reflect| reflect.reflect(world.entity(entity)));
            Some(match value {
                Some(value) => format!("{name} = {value:?}"),
                None => name,
            })
        })
        .collect();
    lines.sort_unstable();
    format!("entity\n  {}", lines.join("\n  "))
}
