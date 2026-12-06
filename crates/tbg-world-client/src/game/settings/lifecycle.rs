//! Keeps the Settings modal in the UI tree only while it is open (`docs/perf/RULES.md`, F8).
//!
//! The engine lays out a hidden node on every frame like a shown one, so the closed modal is
//! despawned and built again, from the current settings, on the frame it opens.

use bevy::prelude::*;

use super::{SettingsState, panel::Modal, view};
use crate::{frontier_ui as ui, game::i18n::UiFont};

/// Header art and title font, held from startup so the modal opens complete on its first frame.
#[derive(Resource)]
pub(in crate::game) struct Art {
    pub banner: Handle<Image>,
    pub icon: Handle<Image>,
    pub title: Handle<Font>,
}

pub(in crate::game) fn preload(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Art {
        banner: assets.load("ui/main_menu/frontier_1280.png"),
        icon: assets.load("ui/main_menu/icons/settings.png"),
        title: ui::title_font(&assets),
    });
}

/// Runs after the systems that open or close the modal and before those that fill it; the
/// schedule applies the spawn or despawn between them.
pub(in crate::game) fn sync(
    mut commands: Commands,
    settings: Res<SettingsState>,
    font: Res<UiFont>,
    art: Res<Art>,
    modal: Query<Entity, With<Modal>>,
) {
    if !settings.open {
        for entity in &modal {
            commands.entity(entity).despawn();
        }
    } else if modal.is_empty() {
        view::spawn(&mut commands, &font, &art, &settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::settings::panel::{Page, Section};
    use bevy::ecs::system::RunSystemOnce;

    fn nodes(world: &mut World) -> usize {
        world.query_filtered::<(), With<Node>>().iter(world).count()
    }

    /// F8: the closed modal is not in the tree, and it opens on the page in use.
    #[test]
    fn the_modal_is_in_the_tree_only_while_settings_are_open() {
        let mut world = World::new();
        world.insert_resource(UiFont(default()));
        world.insert_resource(Art {
            banner: default(),
            icon: default(),
            title: default(),
        });
        world.insert_resource(SettingsState {
            section: Section::Audio,
            ..default()
        });

        world.run_system_once(sync).unwrap();
        assert_eq!(nodes(&mut world), 0);

        world.resource_mut::<SettingsState>().open = true;
        world.run_system_once(sync).unwrap();
        world.run_system_once(sync).unwrap();
        let modals = world.query::<&Modal>().iter(&world).count();
        assert_eq!(modals, 1);
        assert!(nodes(&mut world) > 150);
        for (page, node) in world.query::<(&Page, &Node)>().iter(&world) {
            assert_eq!(node.display == Display::Flex, page.0 == Section::Audio);
        }

        world.resource_mut::<SettingsState>().open = false;
        world.run_system_once(sync).unwrap();
        assert_eq!(nodes(&mut world), 0);
    }
}
