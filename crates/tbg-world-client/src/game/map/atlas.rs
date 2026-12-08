//! The full-screen atlas, in the UI tree only while the tactical map is open (`docs/perf/RULES.md`, F8).
//!
//! The engine lays out a hidden node on every frame like a shown one. The closed atlas is
//! despawned with its marker pool, pins and route legs, and built again on the frame it opens.

use super::{
    MapScale, TacticalMap,
    icons::MapIcons,
    landmarks::PinRegion,
    layout::{self, Caption, MapRoot, Readout, SectorAction, label},
    legend,
};
use crate::{
    frontier_ui::{self, BORDER, BRONZE, CARD, GOLD_BRIGHT, SCRIM, SECONDARY, SURFACE},
    game::{
        hud::viewport::{self, HudDock},
        settings::SettingsState,
    },
};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};

/// The title font, held from startup so the atlas opens complete on its first frame.
#[derive(Resource)]
pub(in crate::game) struct TitleFont(pub Handle<Font>);

/// Runs after the systems that open or close the map and before those that fill it; the
/// schedule applies the spawn or despawn between them.
pub(in crate::game) fn sync(
    mut commands: Commands,
    state: Res<TacticalMap>,
    settings: Res<SettingsState>,
    icons: Res<MapIcons>,
    title: Res<TitleFont>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut pins: ResMut<PinRegion>,
    roots: Query<(Entity, &MapRoot)>,
) {
    let mut atlas = roots.iter().filter(|(_, root)| root.0 == MapScale::Full);
    if !state.open {
        for (entity, _) in atlas {
            commands.entity(entity).despawn();
        }
    } else if atlas.next().is_none() {
        // A new sheet has no pins: the next `landmarks::populate` places them.
        pins.forget(MapScale::Full);
        // The viewport system writes dock transforms when the HUD scale changes, not on spawn.
        let dock = HudDock::ModalCentre.transform(viewport::scale(&window));
        spawn(&mut commands, &icons, &title.0, dock, &settings);
    }
}

fn spawn(
    commands: &mut Commands,
    icons: &MapIcons,
    title: &Handle<Font>,
    dock: UiTransform,
    settings: &SettingsState,
) {
    let overlay = commands
        .spawn((
            MapRoot(MapScale::Full),
            RelativeCursorPosition::default(),
            GlobalZIndex(80),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                // `presentation::update` shows it once the chart it draws is known.
                display: Display::None,
                ..default()
            },
            BackgroundColor(SCRIM),
        ))
        .id();
    let panel = commands
        .spawn((
            HudDock::ModalCentre,
            dock,
            Node {
                padding: UiRect::all(px(18)),
                row_gap: px(12),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::radius(),
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(BRONZE),
            ChildOf(overlay),
        ))
        .id();
    layout::header(commands, panel, MapScale::Full, title);
    let row = commands
        .spawn((
            Node {
                column_gap: px(16),
                align_items: AlignItems::Start,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    layout::chart(commands, row, MapScale::Full, icons);
    let side = commands
        .spawn((
            Node {
                width: px(220),
                padding: UiRect::axes(px(12), px(10)),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                border: UiRect::all(px(1.)),
                border_radius: frontier_ui::small_radius(),
                ..default()
            },
            BackgroundColor(CARD),
            BorderColor::all(BORDER),
            ChildOf(row),
        ))
        .id();
    sector_controls(commands, side);
    legend::setup(commands, side, icons, settings.active_locale());
    let hint = label(commands, panel, "", 14., GOLD_BRIGHT);
    commands.entity(hint).insert(Readout(Caption::Hint));
}

fn sector_controls(commands: &mut Commands, parent: Entity) {
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(4),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    for (action, text) in [
        (SectorAction::Previous, "‹"),
        (SectorAction::Travel, ""),
        (SectorAction::Next, "›"),
    ] {
        let travel = matches!(action, SectorAction::Travel);
        let button = commands
            .spawn((
                action,
                RelativeCursorPosition::default(),
                Node {
                    min_width: px(26),
                    height: px(32),
                    flex_grow: if travel { 1. } else { 0. },
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: frontier_ui::small_radius(),
                    ..default()
                },
                BackgroundColor(SURFACE),
                BorderColor::all(BRONZE),
                ChildOf(row),
            ))
            .id();
        let caption = label(
            commands,
            button,
            text,
            if travel { 14. } else { 19. },
            GOLD_BRIGHT,
        );
        if travel {
            commands
                .entity(caption)
                .insert(Readout(Caption::SectorTravel));
        }
    }
    let preference = commands
        .spawn((
            SectorAction::Button,
            RelativeCursorPosition::default(),
            Node {
                width: percent(100),
                height: px(21),
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    let text = label(commands, preference, "", 13., GOLD_BRIGHT);
    commands.entity(text).insert(Readout(Caption::RouteButton));
    // The fauna list of a sector is long: it wraps inside the side panel instead of running past it.
    let info = label(commands, parent, "", 13., SECONDARY);
    commands.entity(info).insert((
        Readout(Caption::SectorInfo),
        TextLayout::default(),
        Node {
            width: percent(100),
            ..default()
        },
    ));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{i18n::LanguagePreference, map::legend::LegendText};
    use bevy::{ecs::system::RunSystemOnce, window::WindowResolution};

    fn nodes(world: &mut World) -> usize {
        world.query_filtered::<(), With<Node>>().iter(world).count()
    }

    /// F8: the closed atlas is not in the tree, and it opens at the HUD scale and in the
    /// language in use.
    #[test]
    fn the_atlas_is_in_the_tree_only_while_the_map_is_open() {
        let mut world = World::new();
        world.insert_resource(TacticalMap::default());
        world.insert_resource(SettingsState {
            language: LanguagePreference::PtBr,
            ..default()
        });
        world.insert_resource(MapIcons::blank());
        world.insert_resource(TitleFont(default()));
        world.insert_resource(PinRegion::default());
        world.spawn((
            Window {
                resolution: WindowResolution::new(1920, 1080),
                ..default()
            },
            PrimaryWindow,
        ));
        world.spawn((MapRoot(MapScale::Mini), Node::default()));

        world.run_system_once(sync).unwrap();
        assert_eq!(nodes(&mut world), 1);

        world.resource_mut::<TacticalMap>().open = true;
        world.run_system_once(sync).unwrap();
        world.run_system_once(sync).unwrap();
        let roots = world
            .query::<&MapRoot>()
            .iter(&world)
            .filter(|root| root.0 == MapScale::Full)
            .count();
        assert_eq!(roots, 1);
        assert!(nodes(&mut world) > 90);
        let scale = world
            .query_filtered::<&UiTransform, With<HudDock>>()
            .single(&world)
            .unwrap()
            .scale;
        assert_eq!(scale, Vec2::splat(1920. / 1500.));
        let mut legend = world.query::<(&LegendText, &Text)>();
        assert!(
            legend
                .iter(&world)
                .any(|(_, text)| text.0 == "Zona Segura (Cidade / Santuário)")
        );

        // The sector line names every species of the sector: it must wrap, never run off the panel.
        let mut info = world.query::<(&Readout, &TextLayout, &Node)>();
        let (_, layout, node) = info
            .iter(&world)
            .find(|(readout, ..)| matches!(readout.0, Caption::SectorInfo))
            .expect("the sector line is in the atlas");
        assert_ne!(layout.linebreak, LineBreak::NoWrap);
        assert_eq!(node.width, percent(100));

        world.resource_mut::<TacticalMap>().open = false;
        world.run_system_once(sync).unwrap();
        assert_eq!(nodes(&mut world), 1);
    }
}
