//! Creator controls in the Ancestral Frontier style: section headings, chips, colour swatches
//! and sliders. Each control is a launcher [`Choice`], so hover, focus and sound match the rest.

use bevy::prelude::*;

use super::super::{
    action::Action,
    edit::Slider,
    refresh::{SliderFill, SliderReadout},
};
use crate::{
    frontier_ui::{self, BORDER, GOLD, GOLD_BRIGHT, IVORY as INK, SECONDARY as MUTED},
    game::i18n::{self, UiFont},
    launcher::{
        Choice,
        components::{control, flat, label},
    },
};

/// A gold section title with the current choice beside it.
pub(super) fn heading(c: &mut Commands, p: Entity, title: &str, value: &str, f: &UiFont) {
    let line = c
        .spawn((
            Node {
                width: percent(100),
                margin: UiRect::top(px(8)),
                column_gap: px(8),
                align_items: AlignItems::Center,
                flex_wrap: FlexWrap::Wrap,
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(p),
        ))
        .id();
    label(c, line, title, 14., GOLD, f);
    if !value.is_empty() {
        label(c, line, value, 13., MUTED, f);
    }
}

/// A wrapping row for chips and swatches.
pub(super) fn wrap(c: &mut Commands, p: Entity) -> Entity {
    c.spawn((
        Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(6),
            row_gap: px(6),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(p),
    ))
    .id()
}

/// A named choice. A paint chip carries its pigment as a dot.
pub(super) fn chip(
    c: &mut Commands,
    p: Entity,
    action: Choice,
    text: &str,
    dot: Option<Color>,
    on: bool,
    f: &UiFont,
) {
    let id = control(
        c,
        p,
        action,
        on,
        Node {
            min_height: px(30),
            padding: UiRect::axes(px(10), px(4)),
            column_gap: px(6),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
    );
    if let Some(color) = dot {
        c.spawn((
            Node {
                width: px(10),
                height: px(10),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(color),
            ChildOf(id),
        ));
    }
    label(c, id, text, 13., if on { GOLD_BRIGHT } else { INK }, f);
}

/// A colour choice: the hover frame belongs to the control, the colour to its inner tile.
pub(super) fn swatch(c: &mut Commands, p: Entity, action: Choice, color: Color, on: bool) {
    let id = control(
        c,
        p,
        action,
        on,
        Node {
            width: px(34),
            height: px(34),
            padding: UiRect::all(px(3)),
            border: UiRect::all(px(if on { 2. } else { 1. })),
            border_radius: frontier_ui::small_radius(),
            flex_shrink: 0.,
            ..default()
        },
    );
    c.spawn((
        Node {
            width: percent(100),
            height: percent(100),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(color),
        ChildOf(id),
    ));
}

/// Name, −, a track that follows clicks and drags, +, and the readout. The fill and readout
/// carry markers so [`super::super::refresh`] can move them without a redraw.
pub(super) fn slider(
    c: &mut Commands,
    p: Entity,
    slider: Slider,
    (name, value, readout): (&str, u8, &str),
    f: &UiFont,
) {
    let line = c
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(6),
                align_items: AlignItems::Center,
                flex_shrink: 0.,
                ..default()
            },
            ChildOf(p),
        ))
        .id();
    let caption = label(c, line, name, 13., INK, f);
    c.entity(caption).insert(Node {
        width: percent(36),
        flex_shrink: 0.,
        ..default()
    });
    step(c, line, Choice::Creator(Action::Step(slider, -1)), "−", f);
    // No horizontal padding: the pointer's position on the control is the value.
    let track = flat(
        c,
        line,
        Choice::Creator(Action::Track(slider)),
        Node {
            flex_grow: 1.,
            min_width: px(40),
            padding: UiRect::axes(px(0), px(8)),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            ..default()
        },
    );
    let rail = c
        .spawn((
            Node {
                width: percent(100),
                height: px(8),
                border_radius: frontier_ui::small_radius(),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(BORDER),
            ChildOf(track),
        ))
        .id();
    c.spawn((
        SliderFill(slider),
        Node {
            width: percent(value),
            height: percent(100),
            border_radius: frontier_ui::small_radius(),
            ..default()
        },
        BackgroundColor(GOLD),
        ChildOf(rail),
    ));
    step(c, line, Choice::Creator(Action::Step(slider, 1)), "+", f);
    c.spawn((
        SliderReadout(slider),
        Text::new(readout),
        i18n::ui_text_font(f, 13.),
        TextColor(GOLD_BRIGHT),
        TextLayout::justify(Justify::Right),
        Node {
            width: px(56),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(line),
    ));
}

fn step(c: &mut Commands, p: Entity, action: Choice, symbol: &str, f: &UiFont) {
    let id = control(
        c,
        p,
        action,
        false,
        Node {
            width: px(26),
            height: px(24),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            ..default()
        },
    );
    label(c, id, symbol, 16., GOLD_BRIGHT, f);
}
