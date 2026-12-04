//! Renders the graphics controls in the shared settings panel and routes their actions.

use bevy::{prelude::*, ui::RelativeCursorPosition};

use super::{SettingsState, graphics::Detail, hardware::HardwareGraphics};
use crate::{
    display::Vsync,
    game::{
        hud::{selector::Choice, theme},
        i18n::{Locale, UiFont, ui_text_font},
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) enum Action {
    Preset(Detail),
    WindowMode,
    Vsync,
    FrameLimit,
    BackgroundSaver,
    Defaults,
}

impl Action {
    pub(in crate::game) fn index(self) -> usize {
        match self {
            Self::Preset(preset) => preset as usize,
            Self::WindowMode => 4,
            Self::Vsync => 5,
            Self::FrameLimit => 6,
            Self::BackgroundSaver => 7,
            Self::Defaults => 8,
        }
    }

    pub(in crate::game) fn apply(self, settings: &mut SettingsState) {
        match self {
            Self::Preset(preset) => settings.detail = preset,
            // Entering fullscreen is a trial the player confirms (see `window_trial`).
            Self::WindowMode => settings.set_fullscreen(!settings.display.fullscreen),
            Self::Vsync => {
                let display = &mut settings.display;
                display.vsync = if display.vsync == Vsync::On {
                    Vsync::Off
                } else {
                    Vsync::On
                };
            }
            Self::FrameLimit => settings.display.frame_limit = settings.display.frame_limit.next(),
            Self::BackgroundSaver => {
                settings.display.background_saver = !settings.display.background_saver
            }
            Self::Defaults => {
                settings.detail = Detail::default();
                let fullscreen = settings.display.fullscreen;
                settings.display = default();
                // Restoring defaults leaves fullscreen through the same safe path.
                settings.display.fullscreen = fullscreen;
                settings.set_fullscreen(false);
            }
        }
    }
}

#[derive(Component)]
pub(in crate::game) struct GraphicsButton(Action);

#[derive(Component)]
pub(in crate::game) struct GraphicsCaption(Action);

#[derive(Component)]
pub(in crate::game) struct GraphicsHeading;

#[derive(Component)]
pub(in crate::game) struct RecommendationCaption;

pub(super) fn setup(
    commands: &mut Commands,
    root: Entity,
    font: &UiFont,
    settings: &SettingsState,
) {
    let locale = settings.active_locale();
    let section = commands
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(5),
                ..default()
            },
            ChildOf(root),
        ))
        .id();
    let header = row(commands, section);
    commands.spawn((
        GraphicsHeading,
        Text::new(heading(locale)),
        ui_text_font(font, 11.5),
        TextColor(theme::TEXT_GOLD),
        ChildOf(header),
    ));
    commands.spawn((
        RecommendationCaption,
        Text::default(),
        ui_text_font(font, 10.5),
        TextColor(theme::TEXT_MUTED),
        ChildOf(header),
    ));
    for actions in [
        &[
            Action::Preset(Detail::Low),
            Action::Preset(Detail::Medium),
            Action::Preset(Detail::High),
            Action::Preset(Detail::ExtraHigh),
        ][..],
        &[Action::WindowMode, Action::Vsync, Action::FrameLimit][..],
        &[Action::BackgroundSaver, Action::Defaults][..],
    ] {
        let parent = row(commands, section);
        for &action in actions {
            let button = commands
                .spawn((
                    GraphicsButton(action),
                    Choice::Graphics(action),
                    RelativeCursorPosition::default(),
                    BackgroundColor(theme::CARD_BG),
                    border(action, settings.detail),
                    ChildOf(parent),
                    Node {
                        flex_grow: 1.0,
                        justify_content: JustifyContent::Center,
                        padding: UiRect::axes(px(5), px(4)),
                        border: UiRect::all(px(1.0)),
                        border_radius: BorderRadius::all(px(5)),
                        ..default()
                    },
                ))
                .id();
            commands.spawn((
                GraphicsCaption(action),
                Text::new(caption(action, settings)),
                ui_text_font(font, 11.5),
                TextColor(theme::TEXT_IVORY),
                ChildOf(button),
            ));
        }
    }
}

fn row(commands: &mut Commands, parent: Entity) -> Entity {
    commands
        .spawn((
            ChildOf(parent),
            Node {
                width: percent(100),
                column_gap: px(5),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
        ))
        .id()
}

pub(in crate::game) fn update(
    mouse: Res<ButtonInput<MouseButton>>,
    photo: Res<crate::photo::PhotoMode>,
    mut settings: ResMut<SettingsState>,
    hardware: Res<HardwareGraphics>,
    mut buttons: Query<(&GraphicsButton, &RelativeCursorPosition, &mut BorderColor)>,
    mut captions: Query<
        (&GraphicsCaption, &mut Text),
        (Without<GraphicsHeading>, Without<RecommendationCaption>),
    >,
    mut heading_text: Single<&mut Text, (With<GraphicsHeading>, Without<RecommendationCaption>)>,
    mut recommendation: Single<&mut Text, With<RecommendationCaption>>,
) {
    if !settings.open {
        return;
    }
    // A hidden panel (photo mode) still reports the cursor over its buttons.
    if !photo.active()
        && mouse.just_pressed(MouseButton::Left)
        && let Some(action) = buttons
            .iter_mut()
            .find_map(|(button, cursor, _)| cursor.cursor_over().then_some(button.0))
    {
        action.apply(&mut settings);
        super::storage::save(&settings);
    }
    if !settings.is_changed() && !hardware.is_changed() {
        return;
    }
    let locale = settings.active_locale();
    for (button, _, mut color) in &mut buttons {
        color.set_if_neq(border(button.0, settings.detail));
    }
    for (label, mut text) in &mut captions {
        text.set_if_neq(Text::new(caption(label.0, &settings)));
    }
    heading_text.set_if_neq(Text::new(heading(locale)));
    let selection = hardware
        .recommendation
        .as_ref()
        .map(|recommendation| preset_name(locale, recommendation.preset));
    let label = match (locale, selection) {
        (Locale::PtBr, Some(name)) => format!("Recomendado · {name}"),
        (Locale::EnUs, Some(name)) => format!("Recommended · {name}"),
        (Locale::PtBr, None) => "Recomendação indisponível".into(),
        (Locale::EnUs, None) => "Recommendation unavailable".into(),
    };
    recommendation.set_if_neq(Text::new(label));
}

fn border(action: Action, current: Detail) -> BorderColor {
    BorderColor::all(if action == Action::Preset(current) {
        theme::TEXT_GOLD
    } else {
        theme::PANEL_BORDER
    })
}

fn heading(locale: Locale) -> &'static str {
    if locale == Locale::PtBr {
        "GRÁFICOS"
    } else {
        "GRAPHICS"
    }
}

fn preset_name(locale: Locale, preset: Detail) -> &'static str {
    match (locale, preset) {
        (Locale::PtBr, Detail::Low) => "Baixo",
        (Locale::PtBr, Detail::Medium) => "Médio",
        (Locale::PtBr, Detail::High) => "Alto",
        (Locale::PtBr, Detail::ExtraHigh) => "Extra-alto",
        (Locale::EnUs, _) => preset.label(),
    }
}

fn caption(action: Action, settings: &SettingsState) -> String {
    let locale = settings.active_locale();
    let english = locale == Locale::EnUs;
    let prefs = settings.display;
    match action {
        Action::Preset(preset) => preset_name(locale, preset).into(),
        Action::WindowMode => match (english, prefs.fullscreen) {
            (true, true) => "Fullscreen",
            (true, false) => "Windowed",
            (false, true) => "Tela cheia",
            (false, false) => "Modo janela",
        }
        .into(),
        Action::Vsync => format!(
            "VSync · {}",
            if prefs.vsync == Vsync::On {
                if english { "On" } else { "Sim" }
            } else if english {
                "Off"
            } else {
                "Não"
            }
        ),
        Action::FrameLimit => match prefs.frame_limit.fps() {
            Some(fps) => format!("{fps} FPS"),
            None if english => "Unlimited FPS".into(),
            None => "FPS ilimitado".into(),
        },
        Action::BackgroundSaver => match (english, prefs.background_saver) {
            (true, true) => "Background cap · On",
            (true, false) => "Background cap · Off",
            (false, true) => "Economia em segundo plano · Sim",
            (false, false) => "Economia em segundo plano · Não",
        }
        .into(),
        Action::Defaults => if english {
            "Restore graphics defaults"
        } else {
            "Restaurar gráficos"
        }
        .into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{game::settings::storage::SAVE_REQUESTS, photo::PhotoMode};
    use bevy::ecs::system::RunSystemOnce;

    /// A bare world run on the test thread, so the thread-local save counter sees every save.
    fn panel_world(photo: PhotoMode) -> World {
        let mut world = World::new();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.init_resource::<HardwareGraphics>();
        world.insert_resource(photo);
        world.insert_resource(SettingsState {
            open: true,
            ..default()
        });
        world.spawn((GraphicsHeading, Text::default()));
        world.spawn((RecommendationCaption, Text::default()));
        world.spawn((
            GraphicsButton(Action::Preset(Detail::Low)),
            RelativeCursorPosition {
                cursor_over: true,
                normalized: None,
            },
            BorderColor::default(),
        ));
        world
    }

    fn click(world: &mut World) {
        let mut mouse = world.resource_mut::<ButtonInput<MouseButton>>();
        mouse.release(MouseButton::Left);
        mouse.clear();
        mouse.press(MouseButton::Left);
        world.run_system_once(update).unwrap();
    }

    fn saves() -> u32 {
        SAVE_REQUESTS.with(|count| count.get())
    }

    #[test]
    fn a_visible_panel_applies_and_saves_the_clicked_preset() {
        let mut world = panel_world(PhotoMode::default());
        let before = saves();
        click(&mut world);
        assert_eq!(world.resource::<SettingsState>().detail, Detail::Low);
        assert_eq!(saves(), before + 1);
    }

    #[test]
    fn photo_mode_ignores_clicks_on_the_hidden_panel_until_it_returns() {
        let mut world = panel_world(PhotoMode::hidden_for_test());
        let before = saves();
        click(&mut world);
        assert_eq!(
            world.resource::<SettingsState>().detail,
            Detail::High,
            "hidden Low button was activated"
        );
        assert_eq!(saves(), before, "photo mode persisted a hidden click");

        world.insert_resource(PhotoMode::default());
        click(&mut world);
        assert_eq!(world.resource::<SettingsState>().detail, Detail::Low);
        assert_eq!(saves(), before + 1);
    }
}
