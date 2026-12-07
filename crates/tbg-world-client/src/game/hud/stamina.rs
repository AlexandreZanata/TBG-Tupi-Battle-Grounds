//! Dynamic stamina gauge in the top-left unit frame (ADR-0062, rules F2, F3, F6, F8).
//!
//! The track spawns inside the crest's vitals column only while the carrying body's stamina is
//! below full, winded, or while the run key is held, and despawns once rested so the UI tree
//! carries zero extra nodes at rest (F8).

use bevy::{prelude::*, window::PrimaryWindow};

use super::crest::CrestVitals;
use crate::frontier_ui::DEEP;
use crate::game::{ClientStatus, GameFrame, StaminaGauge, i18n, input, settings::SettingsState};

const TRACK_BG: Color = Color::srgb(0.08, 0.14, 0.13);
const TRACK_BORDER: Color = Color::srgba(0.32, 0.62, 0.58, 0.65);
const FILL_READY: Color = Color::srgb(0.24, 0.68, 0.62);
const FILL_WINDED: Color = Color::srgb(0.76, 0.36, 0.22);

#[derive(Component)]
pub(in crate::game) struct StaminaTrack;

#[derive(Component)]
pub(in crate::game) struct StaminaFill;

#[derive(Component)]
pub(in crate::game) struct StaminaLabel;

fn wants_gauge(frame: &GameFrame, run_held: bool) -> Option<StaminaGauge> {
    if frame.status != ClientStatus::Active {
        return None;
    }
    let gauge = frame.stamina?;
    if gauge.max == 0 {
        return None;
    }
    (gauge.left < gauge.max || gauge.winded || run_held).then_some(gauge)
}

fn fill_ratio(gauge: StaminaGauge) -> f32 {
    if gauge.max == 0 {
        0.0
    } else {
        (f32::from(gauge.left) / f32::from(gauge.max)).clamp(0.0, 1.0)
    }
}

fn fill_color(winded: bool) -> Color {
    if winded { FILL_WINDED } else { FILL_READY }
}

fn caption(locale: i18n::Locale, gauge: StaminaGauge) -> String {
    let pct = (u32::from(gauge.left) * 100) / u32::from(gauge.max.max(1));
    let key = if gauge.winded {
        i18n::TextKey::StaminaWinded
    } else {
        i18n::TextKey::StaminaLabel
    };
    format!("{} {pct}%", i18n::tr(locale, key))
}

/// Rule F2: skip the gauge system completely when resting with full stamina and no gauge spawned.
pub(in crate::game) fn active(
    frame: Res<GameFrame>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Query<&Window, With<PrimaryWindow>>,
    existing: Query<(), With<StaminaTrack>>,
) -> bool {
    if !existing.is_empty() {
        return true;
    }
    let focused = window.single().is_ok_and(|w| w.focused);
    wants_gauge(&frame, input::running(&keys, focused)).is_some()
}

/// Spawn, update on change (F3, F6), or despawn (F8) the carrying body's stamina gauge.
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    keys: Res<ButtonInput<KeyCode>>,
    settings: Res<SettingsState>,
    ui_font: Res<i18n::UiFont>,
    window: Query<&Window, With<PrimaryWindow>>,
    vitals: Query<Entity, With<CrestVitals>>,
    existing: Query<Entity, With<StaminaTrack>>,
    mut fill: Query<(&mut Node, &mut BackgroundColor), With<StaminaFill>>,
    mut label: Query<&mut Text, With<StaminaLabel>>,
    mut last: Local<Option<(StaminaGauge, i18n::Locale)>>,
) {
    let focused = window.single().is_ok_and(|w| w.focused);
    let wanted = wants_gauge(&frame, input::running(&keys, focused));
    let Some(gauge) = wanted else {
        for entity in &existing {
            commands.entity(entity).despawn();
        }
        *last = None;
        return;
    };

    let locale = settings.active_locale();
    let state = (gauge, locale);

    if existing.is_empty() {
        let Ok(parent) = vitals.single() else {
            return;
        };
        let track = commands
            .spawn((
                StaminaTrack,
                Node {
                    width: percent(100),
                    height: px(16),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border: UiRect::all(px(1.0)),
                    border_radius: BorderRadius::all(px(3)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(TRACK_BG),
                BorderColor::all(TRACK_BORDER),
                ChildOf(parent),
            ))
            .id();
        commands.spawn((
            StaminaFill,
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                top: px(0),
                bottom: px(0),
                width: percent(fill_ratio(gauge) * 100.0),
                ..default()
            },
            BackgroundColor(fill_color(gauge.winded)),
            ChildOf(track),
        ));
        commands.spawn((
            StaminaLabel,
            Text::new(caption(locale, gauge)),
            Node {
                padding: UiRect::horizontal(px(4)),
                border_radius: BorderRadius::all(px(3)),
                ..default()
            },
            BackgroundColor(DEEP.with_alpha(0.75)),
            i18n::ui_text_font(&ui_font, 11.5),
            TextColor(Color::WHITE),
            TextLayout::default().with_no_wrap(),
            TextShadow {
                offset: Vec2::splat(1.),
                color: Color::srgba(0., 0., 0., 0.8),
            },
            ChildOf(track),
        ));
        *last = Some(state);
        return;
    }

    if *last == Some(state) {
        return;
    }
    *last = Some(state);

    let width = percent(fill_ratio(gauge) * 100.0);
    let color = BackgroundColor(fill_color(gauge.winded));
    for (mut node, mut bg) in &mut fill {
        if node.width != width {
            node.width = width;
        }
        bg.set_if_neq(color);
    }
    let text = caption(locale, gauge);
    for mut caption_text in &mut label {
        if caption_text.0 != text {
            caption_text.0 = text.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C011-I09, F8: gauge hides when full and idle, shows when spent, winded, or holding run.
    #[test]
    fn adr0062_stamina_gauge_visibility_follows_pool_and_run_key() {
        let mut frame = GameFrame {
            status: ClientStatus::Active,
            stamina: Some(StaminaGauge {
                left: 1000,
                max: 1000,
                winded: false,
            }),
            ..default()
        };
        assert!(wants_gauge(&frame, false).is_none());
        assert!(wants_gauge(&frame, true).is_some());

        frame.stamina = Some(StaminaGauge {
            left: 995,
            max: 1000,
            winded: false,
        });
        assert!(wants_gauge(&frame, false).is_some());

        frame.stamina = Some(StaminaGauge {
            left: 200,
            max: 1000,
            winded: true,
        });
        assert_eq!(
            caption(i18n::Locale::PtBr, frame.stamina.unwrap()),
            "Sem fôlego 20%"
        );
        assert_eq!(
            caption(i18n::Locale::EnUs, frame.stamina.unwrap()),
            "Winded 20%"
        );

        frame.status = ClientStatus::Connecting;
        assert!(wants_gauge(&frame, true).is_none());
    }
}
