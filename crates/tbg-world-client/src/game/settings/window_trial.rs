//! Confirmation window for entering fullscreen, with a return to the last working mode.
//!
//! A borderless fullscreen mode can fail on a particular compositor or display (black or
//! frozen surface). Entering it is therefore a trial: it is applied at once but never
//! persisted until the player keeps it, and it reverts to the windowed mode on its own when
//! nobody confirms before the deadline. Leaving fullscreen is always safe and immediate.

use std::borrow::Cow;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};

use super::SettingsState;
use crate::game::{
    hud::theme,
    i18n::{Locale, UiFont, ui_text_font},
};

pub const CONFIRM_SECONDS: f64 = 10.0;

/// An entered-but-unconfirmed fullscreen mode. Windowed is the last working mode.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindowTrial {
    /// Real-time second the countdown began; set by the first tick after the request.
    started: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Pending(f64),
    Keep,
    Revert,
}

/// Decide a trial from the clock and the player's answer. Keeping wins over reverting, so a
/// confirmation on the deadline frame is honoured.
pub fn verdict(trial: WindowTrial, now: f64, keep: bool, revert: bool) -> Verdict {
    let started = trial.started.unwrap_or(now);
    if keep {
        Verdict::Keep
    } else if revert || now - started >= CONFIRM_SECONDS {
        Verdict::Revert
    } else {
        Verdict::Pending(started)
    }
}

impl SettingsState {
    /// Request a window mode. Fullscreen starts a trial; windowed is applied for good.
    pub fn set_fullscreen(&mut self, wanted: bool) {
        if self.display.fullscreen == wanted {
            return;
        }
        self.display.fullscreen = wanted;
        self.window_trial = wanted.then(WindowTrial::default);
    }

    /// The preferences to write: an unconfirmed fullscreen mode is never persisted.
    pub(super) fn for_storage(&self) -> Cow<'_, Self> {
        if self.window_trial.is_none() {
            return Cow::Borrowed(self);
        }
        let mut stored = self.clone();
        stored.display.fullscreen = false;
        Cow::Owned(stored)
    }
}

#[derive(Component)]
pub(in crate::game) struct TrialBanner;

#[derive(Component)]
pub(in crate::game) struct TrialText;

#[derive(Component)]
pub(in crate::game) struct TrialButton {
    keep: bool,
}

pub(in crate::game) fn setup(mut commands: Commands, font: Res<UiFont>) {
    let banner = commands
        .spawn((
            TrialBanner,
            GlobalZIndex(70),
            BackgroundColor(theme::CARD_BG),
            BorderColor::all(theme::TEXT_GOLD),
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                left: percent(50),
                margin: UiRect::left(px(-215)),
                width: px(430),
                padding: UiRect::all(px(9)),
                column_gap: px(8),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(8)),
                display: Display::None,
                ..default()
            },
        ))
        .id();
    commands.spawn((
        TrialText,
        Text::default(),
        ui_text_font(&font, 11.5),
        TextColor(theme::TEXT_IVORY),
        Node {
            flex_grow: 1.0,
            ..default()
        },
        ChildOf(banner),
    ));
    for keep in [true, false] {
        let button = commands
            .spawn((
                TrialButton { keep },
                RelativeCursorPosition::default(),
                BackgroundColor(theme::CARD_BG),
                BorderColor::all(theme::PANEL_BORDER),
                Node {
                    padding: UiRect::axes(px(8), px(4)),
                    border: UiRect::all(px(1.0)),
                    border_radius: BorderRadius::all(px(5)),
                    ..default()
                },
                ChildOf(banner),
            ))
            .id();
        commands.spawn((
            Text::default(),
            ui_text_font(&font, 11.0),
            TextColor(theme::TEXT_GOLD),
            ChildOf(button),
        ));
    }
}

fn words(locale: Locale, seconds: u32) -> (String, &'static str, &'static str) {
    match locale {
        Locale::PtBr => (
            format!("Manter tela cheia? Voltando ao modo janela em {seconds} s"),
            "Manter · Enter",
            "Voltar · Esc",
        ),
        Locale::EnUs => (
            format!("Keep fullscreen? Returning to windowed in {seconds} s"),
            "Keep · Enter",
            "Revert · Esc",
        ),
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn update(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    photo: Res<crate::photo::PhotoMode>,
    mut settings: ResMut<SettingsState>,
    mut banner: Single<&mut Node, With<TrialBanner>>,
    mut text: Single<&mut Text, With<TrialText>>,
    buttons: Query<(&TrialButton, &RelativeCursorPosition, &Children)>,
    mut labels: Query<&mut Text, Without<TrialText>>,
) {
    let Some(trial) = settings.window_trial else {
        show(&mut banner, Display::None);
        return;
    };
    let now = time.elapsed_secs_f64();
    // A hidden banner (photo mode) must not answer for the player, but it may still expire.
    let answering = window.focused && !photo.active();
    let clicked = |keep: bool| {
        answering
            && mouse.just_pressed(MouseButton::Left)
            && buttons
                .iter()
                .any(|(button, cursor, _)| button.keep == keep && cursor.cursor_over())
    };
    let keep = answering && keys.just_pressed(KeyCode::Enter) || clicked(true);
    let revert = answering && keys.just_pressed(KeyCode::Escape) || clicked(false);
    match verdict(trial, now, keep, revert) {
        Verdict::Keep => {
            settings.window_trial = None;
            super::storage::save(&settings);
            show(&mut banner, Display::None);
        }
        Verdict::Revert => {
            settings.set_fullscreen(false);
            super::storage::save(&settings);
            show(&mut banner, Display::None);
        }
        Verdict::Pending(started) => {
            if trial.started.is_none() {
                settings.window_trial = Some(WindowTrial {
                    started: Some(started),
                });
            }
            let remaining = (CONFIRM_SECONDS - (now - started)).ceil().max(0.0) as u32;
            let (message, keep_label, revert_label) = words(settings.active_locale(), remaining);
            text.set_if_neq(Text::new(message));
            for (button, _, children) in &buttons {
                let label = if button.keep {
                    keep_label
                } else {
                    revert_label
                };
                for child in children.iter() {
                    if let Ok(mut node) = labels.get_mut(child) {
                        node.set_if_neq(Text::new(label));
                    }
                }
            }
            show(&mut banner, Display::Flex);
        }
    }
}

/// Writes only on a change: any write marks the banner changed, which costs a UI layout pass.
fn show(banner: &mut Mut<Node>, display: Display) {
    if banner.display != display {
        banner.display = display;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entering_fullscreen_is_a_trial_that_is_never_persisted_until_kept() {
        let mut settings = SettingsState::default();
        settings.set_fullscreen(true);
        assert!(settings.display.fullscreen, "applied at once");
        assert!(settings.window_trial.is_some());
        let stored = serde_json::to_value(&*settings.for_storage()).unwrap();
        assert_eq!(
            stored["display"]["fullscreen"], false,
            "the last working mode is stored"
        );

        settings.window_trial = None; // the player kept it
        let stored = serde_json::to_value(&*settings.for_storage()).unwrap();
        assert_eq!(stored["display"]["fullscreen"], true);
    }

    #[test]
    fn leaving_fullscreen_is_immediate_and_clears_the_trial() {
        let mut settings = SettingsState::default();
        settings.set_fullscreen(true);
        settings.set_fullscreen(false);
        assert!(!settings.display.fullscreen);
        assert!(settings.window_trial.is_none());
        // Asking for the current mode changes nothing.
        settings.set_fullscreen(false);
        assert!(settings.window_trial.is_none());
    }

    #[test]
    fn an_unanswered_trial_reverts_at_the_deadline_and_an_answer_wins() {
        let trial = WindowTrial::default();
        // The countdown starts at the first tick after the request.
        assert_eq!(verdict(trial, 100.0, false, false), Verdict::Pending(100.0));
        let started = WindowTrial {
            started: Some(100.0),
        };
        assert_eq!(
            verdict(started, 109.9, false, false),
            Verdict::Pending(100.0)
        );
        assert_eq!(verdict(started, 110.0, false, false), Verdict::Revert);
        assert_eq!(verdict(started, 101.0, true, false), Verdict::Keep);
        assert_eq!(verdict(started, 101.0, false, true), Verdict::Revert);
        assert_eq!(
            verdict(started, 120.0, true, false),
            Verdict::Keep,
            "keep wins at the deadline"
        );
    }

    #[test]
    fn settings_saved_during_a_trial_keep_the_last_working_window_mode() {
        let mut settings = SettingsState::default();
        settings.set_fullscreen(true);
        settings.master_volume = 0.4;
        let reread =
            SettingsState::from_json_str(&serde_json::to_string(&*settings.for_storage()).unwrap());
        assert!(!reread.display.fullscreen);
        assert!((reread.master_volume - 0.4).abs() < 1e-6);
    }
}
