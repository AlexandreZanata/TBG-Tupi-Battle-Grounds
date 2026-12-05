//! Reusable launcher controls, typography and interaction feedback.

use super::{Choice, account::wording as w, form::Form};
use crate::{
    frontier_ui::{self, CARD, ELEVATED, SELECTED},
    game::i18n::{self, UiFont},
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

pub(super) use crate::frontier_ui::{
    BORDER, BRONZE as EDGE, DANGER, DEEP as FIELD, GOLD, GOLD_BRIGHT, IVORY as INK,
    SECONDARY as MUTED, SUCCESS,
};

#[derive(Component)]
pub(super) struct Tooltip;

#[derive(Component)]
pub(super) struct ButtonTint {
    primary: bool,
    /// A text link: no surface or border until hovered.
    flat: bool,
    intensity: f32,
}

pub(super) fn label(
    c: &mut Commands,
    p: Entity,
    s: &str,
    size: f32,
    color: Color,
    f: &UiFont,
) -> Entity {
    c.spawn((
        Text::new(s),
        i18n::ui_text_font(f, size),
        TextColor(color),
        ChildOf(p),
    ))
    .id()
}

pub(super) fn row(c: &mut Commands, p: Entity) -> Entity {
    c.spawn((
        Node {
            width: percent(100),
            column_gap: px(10),
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(5),
            align_items: AlignItems::Center,
            ..default()
        },
        ChildOf(p),
    ))
    .id()
}

/// An interactive surface with button feedback and keyboard order; callers lay out its contents.
pub(super) fn control(
    c: &mut Commands,
    p: Entity,
    action: Choice,
    primary: bool,
    node: Node,
) -> Entity {
    c.spawn((
        action,
        RelativeCursorPosition::default(),
        ButtonTint {
            primary,
            flat: false,
            intensity: 0.,
        },
        node,
        BorderColor::all(if primary { GOLD } else { BORDER }),
        BackgroundColor(if primary { SELECTED } else { CARD }),
        ChildOf(p),
    ))
    .id()
}

pub(super) fn button(
    c: &mut Commands,
    p: Entity,
    action: Choice,
    s: &str,
    primary: bool,
    f: &UiFont,
) {
    let id = control(
        c,
        p,
        action,
        primary,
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
    label(c, id, s, 14., if primary { GOLD_BRIGHT } else { INK }, f);
}

/// The page's main action: full width, taller and louder than anything else on the panel.
pub(super) fn primary(c: &mut Commands, p: Entity, action: Choice, s: &str, f: &UiFont) {
    let id = control(
        c,
        p,
        action,
        true,
        Node {
            width: percent(100),
            min_height: px(48),
            margin: UiRect::top(px(6)),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            ..default()
        },
    );
    label(c, id, s, 17., GOLD_BRIGHT, f);
}

/// A secondary action drawn as text; it gains a surface only under the pointer.
pub(super) fn link(c: &mut Commands, p: Entity, action: Choice, s: &str, f: &UiFont) {
    let id = flat(
        c,
        p,
        action,
        Node {
            padding: UiRect::axes(px(5), px(3)),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
    );
    label(c, id, s, 14., GOLD, f);
}

/// A control without a resting surface or border: it shows only hover and keyboard focus.
pub(super) fn flat(c: &mut Commands, p: Entity, action: Choice, node: Node) -> Entity {
    let id = control(c, p, action, false, node);
    c.entity(id).insert((
        ButtonTint {
            primary: false,
            flat: true,
            intensity: 0.,
        },
        BackgroundColor(Color::NONE),
        BorderColor::all(Color::NONE),
    ));
    id
}

/// Mutually exclusive modes in one full-width strip; the chosen one is filled.
pub(super) fn segmented(c: &mut Commands, p: Entity, items: &[(Choice, &str, bool)], f: &UiFont) {
    let strip = c
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::all(px(3)),
                column_gap: px(3),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
                ..default()
            },
            BorderColor::all(BORDER),
            BackgroundColor(FIELD),
            ChildOf(p),
        ))
        .id();
    for (action, s, on) in items {
        let id = control(
            c,
            strip,
            *action,
            *on,
            Node {
                flex_grow: 1.,
                flex_basis: px(0),
                min_height: px(36),
                padding: UiRect::axes(px(4), px(3)),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
        );
        let caption = if *on {
            format!("● {s}")
        } else {
            (*s).to_owned()
        };
        label(c, id, &caption, 14., if *on { GOLD_BRIGHT } else { INK }, f);
    }
}

/// A thin rule between the form and its way out.
pub(super) fn divider(c: &mut Commands, p: Entity) {
    c.spawn((
        Node {
            width: percent(100),
            height: px(1),
            margin: UiRect::vertical(px(6)),
            flex_shrink: 0.,
            ..default()
        },
        BackgroundColor(EDGE.with_alpha(0.6)),
        ChildOf(p),
    ));
}

/// A message box with a coloured edge: failures, successes and next steps read apart.
pub(super) fn notice(c: &mut Commands, p: Entity, s: &str, color: Color, f: &UiFont) {
    let id = c
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::axes(px(12), px(8)),
                border: UiRect::left(px(3)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
                ..default()
            },
            BorderColor::all(color),
            BackgroundColor(color.with_alpha(0.09)),
            ChildOf(p),
        ))
        .id();
    label(c, id, s, 14., color, f);
}

/// A selectable panel the caller fills with its own lines; it shares button feedback and
/// keyboard order, and a selected card is drawn like a primary button.
pub(super) fn card(c: &mut Commands, p: Entity, action: Choice, selected: bool) -> Entity {
    control(
        c,
        p,
        action,
        selected,
        Node {
            width: percent(100),
            padding: UiRect::axes(px(12), px(7)),
            column_gap: px(12),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
    )
}

pub(super) fn navigation(
    c: &mut Commands,
    p: Entity,
    action: Choice,
    s: &str,
    icon: Handle<Image>,
    f: &UiFont,
) -> Entity {
    let primary = action == Choice::Play;
    let id = control(
        c,
        p,
        action,
        primary,
        Node {
            width: percent(100),
            min_height: px(if primary { 56 } else { 44 }),
            padding: UiRect::axes(px(14), px(6)),
            column_gap: px(13),
            border: UiRect::all(px(1)),
            border_radius: frontier_ui::small_radius(),
            align_items: AlignItems::Center,
            flex_shrink: 0.,
            ..default()
        },
    );
    c.spawn((
        ImageNode {
            color: if primary { GOLD_BRIGHT } else { GOLD },
            ..ImageNode::new(icon)
        },
        Node {
            width: px(20),
            height: px(20),
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(id),
    ));
    label(
        c,
        id,
        s,
        if primary { 20. } else { 16. },
        if primary { GOLD_BRIGHT } else { INK },
        f,
    )
}

pub(super) fn hover(
    time: Res<Time>,
    form: Res<Form>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut items: Query<(
        &Choice,
        &mut ButtonTint,
        &RelativeCursorPosition,
        &mut BackgroundColor,
        &mut BorderColor,
    )>,
) {
    let step = 1. - (-18. * time.delta_secs()).exp();
    for (choice, mut tint, cursor, mut surface, mut border) in &mut items {
        let focused = form.keyboard == Some(*choice);
        let active = cursor.cursor_over() || focused;
        let target = if cursor.cursor_over() && mouse.pressed(MouseButton::Left) {
            1.
        } else if active {
            0.72
        } else {
            0.
        };
        let delta = target - tint.intensity;
        if delta.abs() < 0.001 {
            tint.intensity = target;
        } else {
            tint.intensity += delta * step;
        }
        if tint.flat {
            surface.set_if_neq(BackgroundColor(ELEVATED.with_alpha(tint.intensity)));
            border.set_if_neq(BorderColor::all(if focused {
                GOLD_BRIGHT
            } else {
                Color::NONE
            }));
            continue;
        }
        let (base, hover) = if tint.primary {
            (SELECTED, ELEVATED.mix(&SELECTED, 0.5))
        } else {
            (CARD, ELEVATED)
        };
        surface.set_if_neq(BackgroundColor(base.mix(&hover, tint.intensity)));
        let stroke = if focused {
            GOLD_BRIGHT
        } else if active || tint.primary {
            GOLD
        } else {
            BORDER
        };
        border.set_if_neq(BorderColor::all(stroke));
    }
}

/// Keep a hint in the footer so the pointer never covers the action it explains.
pub(super) fn tooltip(
    time: Res<Time>,
    settings: Res<crate::game::settings::SettingsState>,
    form: Res<Form>,
    buttons: Query<(&Choice, &RelativeCursorPosition), With<ButtonTint>>,
    text: Query<&mut Text, With<Tooltip>>,
    mut last: Local<Option<Choice>>,
    mut since: Local<f32>,
) {
    let Ok(mut text) = text.single_inner() else {
        return;
    };
    let active = buttons
        .iter()
        .find(|(_, cursor)| cursor.cursor_over())
        .map(|(choice, _)| *choice)
        .or(form.keyboard);
    if *last != active {
        *since = time.elapsed_secs();
        *last = active;
    }
    let locale = settings.active_locale();
    let hint = if time.elapsed_secs() - *since < 0.45 {
        ""
    } else {
        match active {
            Some(Choice::Account) => w(
                locale,
                "Sign in, register or recover access.  [A]",
                "Entre, crie sua conta ou recupere o acesso.  [A]",
            ),
            Some(Choice::Updates) => w(
                locale,
                "Check the official client release before downloading.",
                "Consulte a versão oficial do cliente antes de baixar.",
            ),
            Some(Choice::Play) => w(
                locale,
                "Enter the world with your explorer.  [Enter]",
                "Entre no mundo com seu explorador.  [Enter]",
            ),
            Some(Choice::Quit) => w(locale, "Close the game.  [Esc]", "Feche o jogo.  [Esc]"),
            _ => "",
        }
    };
    if text.0 != hint {
        text.0 = hint.to_owned();
    }
}
