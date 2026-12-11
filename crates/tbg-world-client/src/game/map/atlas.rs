//! The full-screen atlas, in the UI tree only while the tactical map is open (`docs/perf/RULES.md`, F8).
//!
//! The engine lays out a hidden node on every frame like a shown one. The closed atlas is
//! despawned with its marker pool, pins and route legs, and built again on the frame it opens.

use super::{
    MapScale, MapSketch, TacticalMap,
    fog::FogView,
    icons::MapIcons,
    landmarks::PinRegion,
    layout::{self, AtlasAction, Caption, MapRoot, Readout, Sheet, label},
    legend, viewport,
};
use crate::{
    frontier_ui::{self, BORDER, BRONZE, CARD, GOLD_BRIGHT, SCRIM, SECONDARY, SURFACE},
    game::{
        GameCatalog, GameFrame,
        hud::viewport::{self as hud_viewport, HudDock},
        settings::SettingsState,
        world_dressing::Dressing,
    },
};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition},
    window::PrimaryWindow,
};
use tbg_world_core::RegionId;

#[derive(Component)]
pub(in crate::game) struct AtlasTile(RegionId);

/// The title font, held from startup so the atlas opens complete on its first frame.
#[derive(Resource)]
pub(in crate::game) struct TitleFont(pub Handle<Font>);

/// Runs after the systems that open or close the map and before those that fill it; the
/// schedule applies the spawn or despawn between them.
pub(in crate::game) fn sync(
    mut commands: Commands,
    state: Res<TacticalMap>,
    settings: Res<SettingsState>,
    catalog: Option<Res<GameCatalog>>,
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
        pins.forget_atlas();
        // The viewport system writes dock transforms when the HUD scale changes, not on spawn.
        let dock = HudDock::ModalCentre.transform(hud_viewport::scale(&window));
        spawn(
            &mut commands,
            &icons,
            &title.0,
            dock,
            &settings,
            catalog.as_deref(),
        );
    }
}

fn spawn(
    commands: &mut Commands,
    icons: &MapIcons,
    title: &Handle<Font>,
    dock: UiTransform,
    settings: &SettingsState,
    catalog: Option<&GameCatalog>,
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
    let sheet = layout::chart(commands, row, MapScale::Full, icons);
    if let Some(catalog) = catalog {
        for region in catalog.0.regions() {
            if let Some(id) = catalog.0.region_id(region.key()) {
                commands.spawn((
                    AtlasTile(id),
                    FocusPolicy::Pass,
                    ImageNode::default(),
                    Node {
                        position_type: PositionType::Absolute,
                        display: Display::None,
                        ..default()
                    },
                    ChildOf(sheet),
                ));
            }
        }
    }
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
    atlas_controls(commands, side);
    legend::setup(commands, side, icons, settings.active_locale());
    let hint = label(commands, panel, "", 13., GOLD_BRIGHT);
    commands.entity(hint).insert((
        Readout(Caption::Hint),
        TextLayout::default(),
        Node {
            width: px(650.),
            ..default()
        },
    ));
}

fn atlas_controls(commands: &mut Commands, parent: Entity) {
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
        (AtlasAction::ZoomOut, "−"),
        (AtlasAction::Recenter, ""),
        (AtlasAction::ZoomIn, "+"),
    ] {
        let recenter = matches!(action, AtlasAction::Recenter);
        let button = commands
            .spawn((
                action,
                RelativeCursorPosition::default(),
                Node {
                    min_width: px(26),
                    height: px(32),
                    flex_grow: if recenter { 1. } else { 0. },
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
            if recenter { 14. } else { 19. },
            GOLD_BRIGHT,
        );
        if recenter {
            commands.entity(caption).insert(Readout(Caption::Recenter));
        }
    }
    let preference = commands
        .spawn((
            AtlasAction::Button,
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
    // The fauna list of a region is long: it wraps inside the side panel instead of running past it.
    let info = label(commands, parent, "", 13., SECONDARY);
    commands.entity(info).insert((
        Readout(Caption::RegionInfo),
        TextLayout::default(),
        Node {
            width: percent(100),
            ..default()
        },
    ));
}

pub(super) fn paint_tiles(
    tiles: &mut Query<(&AtlasTile, &mut Node, &mut ImageNode), (Without<MapRoot>, Without<Sheet>)>,
    state: &mut TacticalMap,
    dressing: &mut Dressing,
    local: &MapSketch,
    frame: &GameFrame,
    catalog: &GameCatalog,
    images: &mut Assets<Image>,
) {
    let Some(window) = state
        .viewport
        .retained_bounds(super::atlas_focus(frame, &catalog.0))
    else {
        return;
    };
    let scale = MapScale::Full.extent() / window.width();
    let mut built_remote = false;
    for (tile, mut node, mut image) in tiles {
        let Some(region) = catalog.0.region_by_id(tile.0) else {
            continue;
        };
        let bounds = viewport::world_bounds(region);
        let clip = window.intersect(bounds);
        let fog = FogView::from_frame(
            tile.0,
            crate::game::world_layout::rect(region.bounds()),
            frame.discovery.as_deref(),
        );
        if clip.width() <= 0. || clip.height() <= 0. || !fog.has_survey() {
            hide_tile(node, image);
            continue;
        }
        let chart = if region.key() == local.region {
            local
        } else {
            let Some(chart) = remote_chart(
                dressing.sector_chart(tile.0),
                state,
                tile.0,
                &mut built_remote,
                || {
                    let layout = crate::game::world_layout::build(region, &catalog.0);
                    MapSketch::new(&layout, region)
                },
            ) else {
                hide_tile(node, image);
                continue;
            };
            chart.upload(images);
            chart.apply_fog(images, &fog);
            chart
        };
        let corner = (clip.min - window.min) * scale;
        let size = clip.size() * scale;
        let rect = Some(Rect::from_corners(
            (clip.min - bounds.min) * super::chart::PIXELS_PER_M,
            (clip.max - bounds.min) * super::chart::PIXELS_PER_M,
        ));
        if image.rect != rect || image.image != chart.handle {
            image.image = chart.handle.clone();
            image.rect = rect;
        }
        if (node.display, node.left, node.top, node.width, node.height)
            != (
                Display::Flex,
                px(corner.x),
                px(corner.y),
                px(size.x),
                px(size.y),
            )
        {
            node.display = Display::Flex;
            node.left = px(corner.x);
            node.top = px(corner.y);
            node.width = px(size.x);
            node.height = px(size.y);
        }
    }
}

/// Hidden tiles should not extend the lifetime of a discarded sector's fog image.
fn hide_tile(mut node: Mut<Node>, mut image: Mut<ImageNode>) {
    if node.display != Display::None {
        node.display = Display::None;
    }
    if image.image != Handle::default() {
        image.image = Handle::default();
    }
}

fn remote_chart<'a>(
    sector: Option<&'a mut MapSketch>,
    state: &'a mut TacticalMap,
    region: RegionId,
    built_remote: &mut bool,
    build: impl FnOnce() -> MapSketch,
) -> Option<&'a mut MapSketch> {
    use std::collections::btree_map::Entry;

    let chart = if let Some(chart) = sector {
        chart
    } else {
        match state.charts.entry(region) {
            Entry::Occupied(chart) => chart.into_mut(),
            Entry::Vacant(_) if *built_remote => return None,
            Entry::Vacant(slot) => {
                // A wide zoom may uncover many purchased maps at once. Build at most one per frame.
                *built_remote = true;
                slot.insert(build())
            }
        }
    };
    chart.used_as_remote_chart = true;
    Some(chart)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{i18n::LanguagePreference, map::legend::LegendText};
    use bevy::{ecs::system::RunSystemOnce, window::WindowResolution};

    fn nodes(world: &mut World) -> usize {
        world.query_filtered::<(), With<Node>>().iter(world).count()
    }

    /// ADR-0064 F3: sector adoption and retirement keep the texture and use current discovery.
    #[test]
    fn prepared_sector_reuses_the_chart_bytes_and_image() {
        use tbg_world_core::{DISCOVERY_CELL_CM, DISCOVERY_RADIUS_CM, DiscoveryGrid, Position};
        use tbg_world_protocol::{DiscoveryResult, DiscoveryView, RegionDiscovery};

        let catalog = crate::game::catalog::load().unwrap();
        let id = catalog.region_id("outer-forest").unwrap();
        let region = catalog.region_by_id(id).unwrap();
        let layout = crate::game::world_layout::build(region, &catalog);
        let mut survey = DiscoveryGrid::for_bounds(region.bounds());
        survey.reveal_circle(Position::new(0, 0), DISCOVERY_RADIUS_CM);
        let mut view = DiscoveryView {
            epoch: 1,
            revision: 1,
            result: DiscoveryResult::Ready,
            reveal_radius_cm: DISCOVERY_RADIUS_CM as u16,
            cell_size_cm: DISCOVERY_CELL_CM as u16,
            wallet_balance: None,
            regions: vec![RegionDiscovery {
                region_id: id.get() as u16,
                cols: survey.cols(),
                rows: survey.rows(),
                charted: true,
                visited_bits: survey.bits().to_vec(),
            }],
            offers: Vec::new(),
        };
        let fog = FogView::from_frame(id, layout.bounds, Some(&view));
        let mut images = Assets::<Image>::default();
        let mut atlas = TacticalMap::default();
        let mut built_remote = false;
        let remote = remote_chart(None, &mut atlas, id, &mut built_remote, || {
            MapSketch::new(&layout, region)
        })
        .unwrap();
        remote.upload(&mut images);
        remote.apply_fog(&mut images, &fog);
        let image_id = remote.handle.id();

        let mut prepared = atlas.take_remote_chart(id).unwrap();
        assert!(built_remote);
        let reused = remote_chart(
            Some(&mut prepared),
            &mut atlas,
            id,
            &mut built_remote,
            || panic!("a prepared sector must avoid rerasterizing its chart"),
        )
        .unwrap();
        reused.upload(&mut images);
        reused.apply_fog(&mut images, &fog);
        assert_eq!(reused.handle.id(), image_id);

        let mut reference = MapSketch::new(&layout, region);
        reference.upload(&mut images);
        reference.apply_fog(&mut images, &fog);
        assert_eq!(reused.base_pixels, reference.base_pixels);
        assert_eq!(
            images.get(image_id).unwrap().data,
            images.get(&reference.handle).unwrap().data,
        );
        assert!(atlas.take_remote_chart(id).is_none());

        let prior_fog = prepared.fog_sig;
        atlas.retain_remote_chart(&catalog, &mut prepared);
        assert_eq!(prepared.handle, Handle::default());

        // No survey purchase in the next authoritative view. Already visited cells still show.
        view.regions[0].charted = false;
        let fog = FogView::from_frame(id, layout.bounds, Some(&view));
        let restored = remote_chart(None, &mut atlas, id, &mut built_remote, || {
            panic!("atlas must retain the chart after its dressed sector is retired")
        })
        .unwrap();
        restored.upload(&mut images);
        restored.apply_fog(&mut images, &fog);
        assert_eq!(restored.handle.id(), image_id);
        assert_ne!(restored.fog_sig, prior_fog);
        assert_ne!(
            images.get(image_id).unwrap().data,
            images.get(&reference.handle).unwrap().data,
        );
        reference.apply_fog(&mut images, &fog);
        assert_eq!(
            images.get(image_id).unwrap().data,
            images.get(&reference.handle).unwrap().data,
        );
    }

    #[test]
    fn sector_retirement_keeps_only_charts_requested_by_the_remote_atlas() {
        let catalog = crate::game::catalog::load().unwrap();
        let id = catalog.region_id("outer-forest").unwrap();
        let region = catalog.region_by_id(id).unwrap();
        let layout = crate::game::world_layout::build(region, &catalog);
        let mut atlas = TacticalMap::default();
        let mut prepared = MapSketch::new(&layout, region);
        atlas.retain_remote_chart(&catalog, &mut prepared);
        assert!(atlas.take_remote_chart(id).is_none());
        assert!(prepared.art.is_some());

        let mut images = Assets::<Image>::default();
        prepared.upload(&mut images);
        let radar_image_id = prepared.handle.id();
        atlas.retain_remote_chart(&catalog, &mut prepared);
        assert!(atlas.take_remote_chart(id).is_none());
        assert_eq!(prepared.handle.id(), radar_image_id);

        let mut built_remote = false;
        remote_chart(
            Some(&mut prepared),
            &mut atlas,
            id,
            &mut built_remote,
            || panic!("the atlas should use the prepared chart"),
        )
        .unwrap();
        assert!(!built_remote);
        atlas.retain_remote_chart(&catalog, &mut prepared);
        assert_eq!(
            atlas.take_remote_chart(id).unwrap().handle.id(),
            radar_image_id
        );
        assert!(atlas.take_remote_chart(id).is_none());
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

        // The region line names every species of the region: it must wrap, never run off the panel.
        let mut info = world.query::<(&Readout, &TextLayout, &Node)>();
        let (_, layout, node) = info
            .iter(&world)
            .find(|(readout, ..)| matches!(readout.0, Caption::RegionInfo))
            .expect("the region line is in the atlas");
        assert_ne!(layout.linebreak, LineBreak::NoWrap);
        assert_eq!(node.width, percent(100));

        world.resource_mut::<TacticalMap>().open = false;
        world.run_system_once(sync).unwrap();
        assert_eq!(nodes(&mut world), 1);
    }
}
