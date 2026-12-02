//! A camera-projected caption keeps the inscription legible from the normal elevated camera.

use super::{Gateway, State};
use crate::game::{
    GameCatalog,
    i18n::{Locale, UiFont, region_name, ui_text_font},
    map::TacticalMap,
    scene::WorldCamera,
    settings::SettingsState,
};
use bevy::{prelude::*, ui::FocusPolicy};

#[derive(Component)]
pub(super) struct Caption;

pub(super) fn setup(mut commands: Commands, font: Res<UiFont>) {
    commands.spawn((
        Caption,
        Name::new("Passage destination caption"),
        GlobalZIndex(-12),
        FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            width: px(176),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            padding: UiRect::axes(px(5), px(3)),
            border: UiRect::vertical(px(1)),
            border_radius: BorderRadius::all(px(3)),
            ..default()
        },
        Text::new(""),
        ui_text_font(&font, 13.),
        TextColor(Color::srgb(0.94, 0.88, 0.69)),
        TextLayout::justify(Justify::Center),
        BackgroundColor(Color::srgba(0.075, 0.092, 0.071, 0.89)),
        BorderColor::all(Color::srgba(0.60, 0.53, 0.33, 0.79)),
    ));
}

pub(super) fn project(
    gates: Query<&Gateway>,
    map: Res<TacticalMap>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    cameras: Query<(&Camera, &GlobalTransform), With<WorldCamera>>,
    mut caption: Single<(&mut Node, &mut Text), With<Caption>>,
) {
    let (node, text) = &mut *caption;
    let Some((gate, dest, screen)) = cameras
        .single()
        .ok()
        .filter(|_| !map.open && !settings.open)
        .and_then(|(cam, tf)| {
            gates
                .iter()
                .filter(|g| g.state != State::Active)
                .filter_map(|g| {
                    let region = catalog.0.region_by_id(g.destination)?;
                    let at = cam.world_to_viewport(tf, g.sign_world).ok()?;
                    let viewport = cam.logical_viewport_rect()?;
                    viewport.contains(at).then_some((g, region, at))
                })
                .next()
        })
    else {
        if node.display != Display::None {
            node.display = Display::None;
        }
        return;
    };
    let locale = settings.active_locale();
    let name = region_name(locale, dest);
    let readout = match (gate.state, locale) {
        (State::Inactive, Locale::PtBr) => format!("{name}  ·  Indisponível"),
        (State::Inactive, Locale::EnUs) => format!("{name}  ·  Unavailable"),
        (State::InTransit, Locale::PtBr) => format!("{name}  ·  Em trânsito"),
        (State::InTransit, Locale::EnUs) => format!("{name}  ·  In transit"),
        _ => name.to_owned(),
    };
    if text.0 != readout {
        text.0 = readout;
    }
    node.display = Display::Flex;
    node.left = px(screen.x - 88.);
    node.top = px(screen.y - 25.);
}
