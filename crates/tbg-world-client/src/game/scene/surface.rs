//! Calibrate imported dielectric reflectance while preserving the baked material maps.

use bevy::prelude::*;

pub(in crate::game) fn finish(
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    server: Res<AssetServer>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for event in events.read() {
        let AssetEvent::Added { id } = event else {
            continue;
        };
        let Some(path) = server.get_path(*id) else {
            continue;
        };
        let mut parts = path.path().iter().filter_map(|s| s.to_str());
        let (Some(category), Some(model)) = (parts.next(), parts.next()) else {
            continue;
        };
        let reflectance = match category {
            "characters" => 0.37,
            "creatures" if model.starts_with("capybara") || model.starts_with("toxodon") => 0.31,
            "creatures" if model.starts_with("irritator") => 0.45,
            "creatures" if model.starts_with("megatherium") => 0.27,
            "creatures" if model.starts_with("terror_bird") => 0.44,
            "creatures" => 0.41,
            "equipment" if model.ends_with("_saddle") || model.starts_with("bag_") => 0.33,
            "equipment" => 0.47,
            _ => continue,
        };
        if let Some(mut material) = materials.get_mut(*id) {
            material.reflectance = reflectance;
        }
    }
}
