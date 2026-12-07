//! Builds the update notice: the frontier at dusk behind one card with the game's mark, what is
//! wrong, and the controls that fix it.

use super::{Notice, Overlay, Secondary, text};
use crate::{
    frontier_ui as ui,
    game::i18n::{Locale, UiFont, ui_text_font},
};
use bevy::{
    prelude::*,
    ui::{FocusPolicy, RelativeCursorPosition, widget::NodeImageMode},
};

/// Above every HUD panel and the settings modal.
const LAYER: i32 = 500;

/// Images held from startup so the panel opens complete on its first frame.
#[derive(Resource, Default)]
pub(super) struct Art {
    backdrop: Handle<Image>,
    logo: Handle<Image>,
    icon: Handle<Image>,
    title: Handle<Font>,
}

pub(super) fn preload(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(Art {
        backdrop: assets.load("ui/main_menu/frontier_1280.png"),
        logo: assets.load("branding/logo_menu.png"),
        icon: assets.load("ui/main_menu/icons/updates.png"),
        title: ui::title_font(&assets),
    });
}

/// The text that follows the updater's phase.
#[derive(Component)]
pub(super) struct Body;
/// The download bar's fill.
#[derive(Component)]
pub(super) struct Fill;
/// The turning arrows.
#[derive(Component)]
pub(super) struct Spinner;

pub(super) fn spawn(c: &mut Commands, art: &Art, font: &UiFont, locale: Locale, notice: Notice) {
    let root = c
        .spawn((
            Overlay(notice),
            FocusPolicy::Block,
            GlobalZIndex(LAYER),
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                row_gap: px(18),
                ..default()
            },
            BackgroundColor(ui::DEEP),
        ))
        .id();
    backdrop(c, root, art);
    c.spawn((
        ImageNode::new(art.logo.clone()),
        Node {
            width: percent(30),
            max_width: px(260),
            aspect_ratio: Some(896. / 417.),
            ..default()
        },
        ChildOf(root),
    ));
    card(c, root, art, font, locale, notice);
}

/// The frontier art, warmed and darkened to dusk, under a scrim that deepens toward the bottom.
fn backdrop(c: &mut Commands, root: Entity, art: &Art) {
    let cover = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    let mut image = ImageNode::new(art.backdrop.clone()).with_mode(NodeImageMode::Stretch);
    image.color = Color::srgb(0.46, 0.36, 0.28);
    c.spawn((image, cover.clone(), ChildOf(root)));
    c.spawn((
        cover,
        BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::auto(ui::DEEP.with_alpha(0.50)),
            ColorStop::auto(ui::DEEP.with_alpha(0.94)),
        ])),
        ChildOf(root),
    ));
}

fn card(c: &mut Commands, root: Entity, art: &Art, font: &UiFont, locale: Locale, notice: Notice) {
    let card = c
        .spawn((
            Node {
                width: percent(92),
                max_width: px(540),
                padding: UiRect::all(px(28)),
                border: UiRect::all(px(1)),
                border_radius: ui::radius(),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(14),
                ..default()
            },
            BackgroundColor(ui::SURFACE),
            BorderColor::all(ui::BRONZE),
            ChildOf(root),
        ))
        .id();
    c.spawn((
        Spinner,
        ImageNode::new(art.icon.clone()),
        UiTransform::IDENTITY,
        Node {
            width: px(56),
            height: px(56),
            ..default()
        },
        ChildOf(card),
    ));
    c.spawn((
        Text::new(text::title(locale, notice)),
        TextFont::from_font_size(ui::TITLE_SIZE).with_font(art.title.clone()),
        TextColor(ui::GOLD_BRIGHT),
        TextLayout::justify(Justify::Center),
        ChildOf(card),
    ));
    c.spawn((
        Body,
        Text::new(text::body(locale, notice, false)),
        ui_text_font(font, 16.),
        TextColor(ui::IVORY),
        TextLayout::justify(Justify::Center),
        ChildOf(card),
    ));
    progress(c, card);
    super::super::gate_widget(c, card, font);
    secondary_button(c, card, font, locale, notice);
    for (words, size) in [
        (text::hint(locale, notice), 13.),
        (text::footnote(locale), 12.),
    ] {
        c.spawn((
            Text::new(words),
            ui_text_font(font, size),
            TextColor(ui::MUTED),
            TextLayout::justify(Justify::Center),
            ChildOf(card),
        ));
    }
}

fn progress(c: &mut Commands, card: Entity) {
    let track = c
        .spawn((
            Node {
                width: percent(100),
                height: px(6),
                border_radius: BorderRadius::all(px(3)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(ui::DEEP),
            ChildOf(card),
        ))
        .id();
    c.spawn((
        Fill,
        Node {
            width: percent(0),
            height: percent(100),
            ..default()
        },
        BackgroundColor(ui::GOLD),
        ChildOf(track),
    ));
}

fn secondary_button(c: &mut Commands, card: Entity, font: &UiFont, locale: Locale, notice: Notice) {
    let button = c
        .spawn((
            Secondary,
            RelativeCursorPosition::default(),
            Node {
                width: percent(100),
                min_height: px(40),
                padding: UiRect::axes(px(10), px(3)),
                border: UiRect::all(px(1)),
                border_radius: ui::small_radius(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BorderColor::all(ui::BORDER),
            BackgroundColor(ui::CARD),
            ChildOf(card),
        ))
        .id();
    c.spawn((
        Text::new(text::secondary(locale, notice)),
        ui_text_font(font, ui::TEXT_SIZE),
        TextColor(ui::SECONDARY),
        ChildOf(button),
    ));
}
