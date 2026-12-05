//! The creator's panel: the tab strip, the open tab's controls and the toolbar over the portrait.

mod pages;
mod summary;
mod widgets;

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::{
    action::Action,
    names,
    refresh::HistoryArrow,
    stage::{StageControls, View},
    state::{Creator, Tab},
};
use crate::{
    frontier_ui::{self, SURFACE},
    game::i18n::{Locale, UiFont},
    launcher::{
        Choice,
        account::wording as w,
        api::IdentitySetup,
        components::{
            BORDER, EDGE, FIELD, GOLD_BRIGHT, INK, MUTED, button, card, control, label, link, row,
        },
        form::Form,
    },
    menu_scene::Framing,
};

/// The tab strip, drawn above the scrolling body so it stays in reach on long tabs.
pub(in crate::launcher) fn tabs(
    c: &mut Commands,
    panel: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
) {
    let strip = c
        .spawn((
            Node {
                width: percent(100),
                margin: UiRect::bottom(px(4)),
                padding: UiRect::all(px(3)),
                column_gap: px(3),
                row_gap: px(3),
                flex_wrap: FlexWrap::Wrap,
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
                ..default()
            },
            BorderColor::all(BORDER),
            BackgroundColor(FIELD),
            ChildOf(panel),
        ))
        .id();
    let open = form.onboarding.creator.tab;
    for tab in Tab::ALL {
        let on = tab == open;
        let id = control(
            c,
            strip,
            Choice::Creator(Action::Tab(tab)),
            on,
            Node {
                flex_grow: 1.,
                min_height: px(32),
                padding: UiRect::axes(px(6), px(3)),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
        );
        label(
            c,
            id,
            names::tab(tab, l),
            13.,
            if on { GOLD_BRIGHT } else { INK },
            f,
        );
    }
}

/// Draws the open tab; returns the caption of the page's primary button.
pub(in crate::launcher) fn draw(
    c: &mut Commands,
    body: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
) -> &'static str {
    let creator = &form.onboarding.creator;
    let x = pages::Ctx { creator, l, f };
    match creator.tab {
        Tab::Body => pages::body(c, body, &x),
        Tab::Face => pages::face(c, body, &x),
        Tab::Hair => pages::hair(c, body, &x),
        Tab::Skin => pages::skin(c, body, &x),
        Tab::Identity => pages::identity(c, body, &x),
        Tab::Confirm => summary::draw(c, body, &x),
    }
    names::primary(creator, l)
}

/// The account page's one-time customization entry, shown while the server reports that this
/// onboarded explorer has no recorded look yet.
pub(in crate::launcher) fn customize_entry(
    c: &mut Commands,
    body: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
) {
    let setup = form.onboarding.identity.map(|identity| identity.setup);
    if setup != Some(IdentitySetup::Available) {
        return;
    }
    let entry = card(c, body, Choice::Creator(Action::Customize), false);
    let copy = c
        .spawn((
            Node {
                min_width: px(0),
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                row_gap: px(3),
                ..default()
            },
            ChildOf(entry),
        ))
        .id();
    label(
        c,
        copy,
        w(l, "Customize explorer ›", "Personalizar explorador ›"),
        17.,
        GOLD_BRIGHT,
        f,
    );
    label(
        c,
        copy,
        w(
            l,
            "Once only: shape body, face and features. Gear, dinosaurs and progress stay as they are.",
            "Uma única vez: molde corpo, rosto e traços. Equipamento, dinossauros e progresso não mudam.",
        ),
        13.,
        MUTED,
        f,
    );
}

/// History, view, framing and comparison buttons over the portrait, with the turn and zoom hint.
pub(in crate::launcher) fn toolbar(
    c: &mut Commands,
    root: Entity,
    form: &Form,
    l: Locale,
    f: &UiFont,
) {
    let creator = &form.onboarding.creator;
    let bar = c
        .spawn((
            StageControls,
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                left: percent(5),
                bottom: px(62),
                max_width: percent(44),
                padding: UiRect::all(px(8)),
                row_gap: px(6),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::radius(),
                ..default()
            },
            BackgroundColor(SURFACE.with_alpha(0.78)),
            BorderColor::all(EDGE.with_alpha(0.5)),
            ChildOf(root),
        ))
        .id();
    history(c, bar, creator, l, f);
    views(c, bar, creator, l, f);
    let compare = row(c, bar);
    let comparing = creator.comparing();
    button(
        c,
        compare,
        Choice::Creator(Action::Compare),
        names::compare(comparing, l),
        comparing == Some(true),
        f,
    );
    if comparing.is_some() {
        link(
            c,
            compare,
            Choice::Creator(Action::ClearCompare),
            w(l, "Clear", "Limpar"),
            f,
        );
    }
    label(
        c,
        bar,
        w(
            l,
            "Drag the portrait to turn it · mouse wheel to zoom",
            "Arraste o retrato para girar · roda do mouse para aproximar",
        ),
        12.,
        MUTED,
        f,
    );
}

/// The back and forward arrows through every look built so far. An arrow with nowhere to go is
/// dimmed; [`super::refresh`] keeps that in step while sliders move.
fn history(c: &mut Commands, bar: Entity, creator: &Creator, l: Locale, f: &UiFont) {
    let line = row(c, bar);
    for (action, caption, available) in [
        (
            Action::Undo,
            w(l, "← Undo", "← Desfazer"),
            creator.can_undo(),
        ),
        (
            Action::Redo,
            w(l, "Redo →", "Refazer →"),
            creator.can_redo(),
        ),
    ] {
        let id = control(
            c,
            line,
            Choice::Creator(action),
            false,
            Node {
                min_height: px(34),
                padding: UiRect::axes(px(12), px(5)),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.,
                ..default()
            },
        );
        let text = label(c, id, caption, 14., HistoryArrow::color(available), f);
        c.entity(text).insert(HistoryArrow(action));
    }
    label(c, line, "Ctrl+Z · Ctrl+Y", 12., MUTED, f);
}

fn views(c: &mut Commands, bar: Entity, creator: &Creator, l: Locale, f: &UiFont) {
    let line = row(c, bar);
    let framing = creator.stage.framing;
    for view in [
        View::Front,
        View::Side,
        View::Back,
        View::Face,
        View::FullBody,
    ] {
        let on = match view {
            View::Face => framing == Framing::Face,
            View::FullBody => framing == Framing::FullBody,
            _ => false,
        };
        button(
            c,
            line,
            Choice::Creator(Action::View(view)),
            names::view(view, l),
            on,
            f,
        );
    }
}
