//! The HUD quest tracker (`ADR-0067` §7): the tracked quest's title, shown step and objective
//! counts beside the minimap (same `HudDock` pin, so both scale together), with the distance and
//! a direction arrow to the trail's next point. Text is rebuilt only when the journal, language
//! or preference change; the arrow and distance are quantized and written only on change.

use bevy::prelude::*;

use crate::{
    frontier_ui as theme,
    game::{
        GameFrame,
        chronicles::{
            catalog::{self, catalog},
            state::{Chronicles, QuestState, query},
            trail::TrailGoal,
        },
        hud::viewport::{HudDock, scale},
        hunter_bag::tr,
        i18n::{self, Locale},
        scene::WorldCamera,
        settings::SettingsState,
    },
};

/// Width the minimap takes at the shared pin, plus a gap.
const MINIMAP_SLOT_PX: f32 = 272.;
const WIDTH_PX: f32 = 270.;
/// Arrow directions quantized to this many steps.
const HEADINGS: f32 = 32.;

#[derive(Component)]
pub(in crate::game) struct TrackerCard;

#[derive(Component)]
pub(in crate::game) struct TrackerBody;

#[derive(Component)]
pub(in crate::game) struct TrackerArrow;

#[derive(Component)]
pub(in crate::game) struct TrackerDistance;

#[derive(Component)]
pub(in crate::game) struct TrackerNav;

#[derive(Resource, Default)]
pub(in crate::game) struct TrackerShown {
    painted: Option<(u32, Locale, bool, bool)>,
    nav: Option<(i32, u32)>,
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    windows: Query<&Window, With<bevy::window::PrimaryWindow>>,
    font: Res<i18n::UiFont>,
) {
    commands.init_resource::<TrackerShown>();
    let hud_scale = windows.iter().next().map_or(1., scale);
    let root = commands
        .spawn((
            HudDock::TopRight,
            HudDock::TopRight.transform(hud_scale),
            crate::game::map::GameplayHud,
            GlobalZIndex(24),
            bevy::ui::FocusPolicy::Pass,
            Node {
                position_type: PositionType::Absolute,
                top: vh(2.4),
                right: vw(1.2),
                flex_direction: FlexDirection::RowReverse,
                align_items: AlignItems::Start,
                ..default()
            },
        ))
        .id();
    commands.spawn((
        Node {
            width: px(MINIMAP_SLOT_PX),
            ..default()
        },
        ChildOf(root),
    ));
    let card = commands
        .spawn((
            TrackerCard,
            Node {
                width: px(WIDTH_PX),
                flex_direction: FlexDirection::Column,
                row_gap: px(4),
                padding: UiRect::axes(px(12), px(9)),
                border: UiRect::left(px(3)),
                border_radius: theme::small_radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::SURFACE.with_alpha(0.86)),
            BorderColor::all(theme::GOLD),
            ChildOf(root),
        ))
        .id();
    commands.spawn((
        TrackerBody,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: px(3),
            ..default()
        },
        ChildOf(card),
    ));
    let nav = commands
        .spawn((
            TrackerNav,
            Node {
                column_gap: px(8),
                align_items: AlignItems::Center,
                margin: UiRect::top(px(3)),
                display: Display::None,
                ..default()
            },
            ChildOf(card),
        ))
        .id();
    commands.spawn((
        TrackerArrow,
        Text::new("▲"),
        i18n::ui_text_font(&font, 16.),
        TextColor(Color::srgb(0.45, 0.76, 1.0)),
        UiTransform::IDENTITY,
        ChildOf(nav),
    ));
    commands.spawn((
        TrackerDistance,
        Text::new(""),
        i18n::ui_text_font(&font, 13.),
        TextColor(theme::IVORY),
        ChildOf(nav),
    ));
}

fn label(
    commands: &mut Commands,
    parent: Entity,
    font: &i18n::UiFont,
    text: String,
    size: f32,
    color: Color,
) {
    commands.spawn((
        Text::new(text),
        i18n::ui_text_font(font, size),
        TextColor(color),
        ChildOf(parent),
    ));
}

fn paint(
    commands: &mut Commands,
    body: Entity,
    font: &i18n::UiFont,
    l: Locale,
    journal: &Chronicles,
) {
    let Some(quest) = journal
        .tracked
        .as_deref()
        .and_then(|id| catalog().quest(id))
    else {
        return;
    };
    let state = journal.state(&quest.id);
    let row = journal.row(&quest.id);
    label(
        commands,
        body,
        font,
        catalog::tr(l, &quest.title).to_owned(),
        15.,
        theme::GOLD_BRIGHT,
    );
    if state == QuestState::Ready {
        label(
            commands,
            body,
            font,
            tr(
                l,
                "Pronta: volte para concluir",
                "Ready: return to complete",
            )
            .to_owned(),
            12.5,
            theme::SUCCESS,
        );
        return;
    }
    let step = query::shown_step(quest, row);
    if quest.steps.len() > 1
        && let Some(s) = quest.steps.get(step)
    {
        label(
            commands,
            body,
            font,
            catalog::tr(l, &s.title).to_owned(),
            12.,
            theme::SECONDARY,
        );
    }
    for (s, objective, count) in query::counts(quest, row) {
        if s != step {
            continue;
        }
        let met = count >= objective.count;
        let text = format!(
            "{} {}  {count}/{}",
            if met { "√" } else { "•" },
            catalog::tr(l, &objective.text),
            objective.count
        );
        label(
            commands,
            body,
            font,
            text,
            12.5,
            if met { theme::SUCCESS } else { theme::IVORY },
        );
    }
}

pub(in crate::game) fn needed(journal: Res<Chronicles>, shown: Res<TrackerShown>) -> bool {
    journal.tracked.is_some() || shown.painted.is_some_and(|p| p.2)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    journal: Res<Chronicles>,
    settings: Res<SettingsState>,
    goal: Res<TrailGoal>,
    font: Res<i18n::UiFont>,
    camera: Single<&GlobalTransform, With<WorldCamera>>,
    mut shown: ResMut<TrackerShown>,
    card: Single<(&mut Node, Entity), (With<TrackerCard>, Without<TrackerNav>)>,
    body: Single<Entity, With<TrackerBody>>,
    nav: Single<&mut Node, (With<TrackerNav>, Without<TrackerCard>)>,
    mut arrow: Single<&mut UiTransform, With<TrackerArrow>>,
    mut distance: Single<&mut Text, With<TrackerDistance>>,
) {
    let l = settings.active_locale();
    let visible = settings.chronicles.tracker && journal.tracked.is_some() && journal.known;
    let key = Some((journal.tracked_epoch, l, visible, journal.known));
    let (mut card_node, _) = card.into_inner();
    if shown.painted != key {
        shown.painted = key;
        commands.entity(*body).despawn_related::<Children>();
        if visible {
            paint(&mut commands, *body, &font, l, &journal);
        }
        let display = if visible {
            Display::Flex
        } else {
            Display::None
        };
        if card_node.display != display {
            card_node.display = display;
        }
    }
    // Distance and direction to the trail's next point.
    let here = frame
        .entities
        .iter()
        .find(|e| e.local)
        .map(|e| Vec2::new(e.draw_x_cm, e.draw_z_cm) * 0.01);
    let target = visible.then_some(goal.hop).flatten().zip(here);
    let mut nav = nav.into_inner();
    let display = if target.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if nav.display != display {
        nav.display = display;
    }
    let Some((hop, here)) = target else {
        shown.nav = None;
        return;
    };
    let to = hop - here;
    let metres = to.length().round() as u32;
    // Bearing relative to the camera's view on the ground plane; up is straight ahead.
    let forward = camera.forward();
    let view = Vec2::new(forward.x, forward.z).normalize_or_zero();
    let angle = if view == Vec2::ZERO || to.length() < 0.5 {
        0.
    } else {
        view.angle_to(to.normalize())
    };
    let step = (angle / std::f32::consts::TAU * HEADINGS).round() as i32;
    if shown.nav == Some((step, metres)) {
        return;
    }
    shown.nav = Some((step, metres));
    arrow.rotation = Rot2::radians(step as f32 / HEADINGS * std::f32::consts::TAU);
    let place = if goal.crossing {
        tr(l, "passagem", "passage")
    } else {
        tr(l, "objetivo", "objective")
    };
    distance.0 = format!("{metres} m  ·  {place}");
}
