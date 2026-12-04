//! Brass-framed frontier Settings modal (`[O]` / gear button) with live locale & volume controls.

use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};

use super::SettingsState;
use crate::game::{
    hunter_bag::HunterBagState,
    i18n::{LanguagePreference, TextKey, UiFont, tr, ui_text_font},
    stable::StableUiState,
};

const CARD_BG: Color = crate::game::hud::theme::CARD_BG;
const BORDER_BRASS: Color = crate::game::hud::theme::PANEL_BORDER;
const BORDER_ACTIVE: Color = crate::game::hud::theme::TEXT_GOLD;
const FILL_GOLD: Color = Color::srgb(0.94, 0.68, 0.22);
const TRACK_BG: Color = Color::srgba(1.0, 1.0, 1.0, 0.12);
const TEXT_IVORY: Color = crate::game::hud::theme::TEXT_IVORY;
const TEXT_MUTED: Color = crate::game::hud::theme::TEXT_MUTED;
const TEXT_GOLD: Color = crate::game::hud::theme::TEXT_GOLD;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum VolumeBus {
    Master,
    Ambient,
    Sfx,
    Voice,
}

#[derive(Component)]
pub(in crate::game) struct SettingsToggleButton;

#[derive(Component)]
pub(in crate::game) struct SettingsModal;

#[derive(Component)]
pub(in crate::game) struct SettingsTextLabel(pub TextKey);

#[derive(Component)]
pub(in crate::game) struct SettingsCloseButton;

#[derive(Component)]
pub(in crate::game) struct SettingsLangButton(pub LanguagePreference);

#[derive(Component)]
pub(in crate::game) struct SettingsVolumeStep(pub VolumeBus, pub f32);

#[derive(Component)]
pub(in crate::game) struct SettingsVolumeFill(pub VolumeBus);

#[derive(Component)]
pub(in crate::game) struct SettingsVolumePct(pub VolumeBus);

#[derive(Component)]
pub(in crate::game) struct SettingsMuteButton;

#[derive(Component)]
pub(in crate::game) struct SettingsMuteValue;

#[derive(Component)]
pub(in crate::game) struct SettingsBarksButton;

#[derive(Component)]
pub(in crate::game) struct SettingsBarksValue;

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct SettingsUi<'w, 's> {
    modal: Single<'w, 's, &'static mut Node, (With<SettingsModal>, Without<SettingsVolumeFill>)>,
    toggle_btns: Query<'w, 's, &'static RelativeCursorPosition, With<SettingsToggleButton>>,
    close_btns: Query<'w, 's, &'static RelativeCursorPosition, With<SettingsCloseButton>>,
    lang_btns: Query<
        'w,
        's,
        (
            &'static SettingsLangButton,
            &'static RelativeCursorPosition,
            &'static mut BorderColor,
        ),
        (
            Without<SettingsMuteButton>,
            Without<SettingsBarksButton>,
            Without<SettingsVolumeStep>,
        ),
    >,
    vol_steps: Query<
        'w,
        's,
        (&'static SettingsVolumeStep, &'static RelativeCursorPosition),
        (Without<SettingsLangButton>, Without<SettingsCloseButton>),
    >,
    vol_fills:
        Query<'w, 's, (&'static SettingsVolumeFill, &'static mut Node), Without<SettingsModal>>,
    vol_pcts: Query<
        'w,
        's,
        (&'static SettingsVolumePct, &'static mut Text),
        (
            Without<SettingsTextLabel>,
            Without<SettingsMuteValue>,
            Without<SettingsBarksValue>,
        ),
    >,
    mute_btn: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut BorderColor),
        (
            With<SettingsMuteButton>,
            Without<SettingsLangButton>,
            Without<SettingsBarksButton>,
        ),
    >,
    barks_btn: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut BorderColor),
        (
            With<SettingsBarksButton>,
            Without<SettingsLangButton>,
            Without<SettingsMuteButton>,
        ),
    >,
    mute_val: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<SettingsMuteValue>,
            Without<SettingsTextLabel>,
            Without<SettingsVolumePct>,
            Without<SettingsBarksValue>,
        ),
    >,
    barks_val: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<SettingsBarksValue>,
            Without<SettingsTextLabel>,
            Without<SettingsVolumePct>,
            Without<SettingsMuteValue>,
        ),
    >,
    labels: Query<
        'w,
        's,
        (&'static SettingsTextLabel, &'static mut Text),
        (
            Without<SettingsMuteValue>,
            Without<SettingsBarksValue>,
            Without<SettingsVolumePct>,
        ),
    >,
}

pub(in crate::game) fn setup(
    mut commands: Commands,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    settings: Res<SettingsState>,
) {
    let locale = settings.active_locale();
    let modal = commands
        .spawn((
            SettingsModal,
            crate::game::hud::viewport::HudDock::ModalTop,
            crate::game::map::GameplayHud,
            GlobalZIndex(30),
            RelativeCursorPosition::default(),
            Node {
                position_type: PositionType::Absolute,
                top: px(84),
                left: percent(50),
                margin: UiRect::left(px(-230)),
                width: px(460),
                flex_direction: FlexDirection::Column,
                row_gap: px(10),
                padding: UiRect::all(px(16)),
                border: UiRect::all(px(2.0)),
                border_radius: BorderRadius::all(px(10)),
                display: Display::None,
                ..default()
            },
        ))
        .id();
    crate::game::hud::viewport::metal_frame(
        &mut commands,
        modal,
        &assets,
        "ui/field-kit/satchel.png",
    );

    let header = commands
        .spawn((
            Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            ChildOf(modal),
        ))
        .id();
    commands.spawn((
        SettingsTextLabel(TextKey::SettingsTitle),
        Text::new(tr(locale, TextKey::SettingsTitle)),
        ui_text_font(&font, 14.5),
        TextColor(TEXT_GOLD),
        ChildOf(header),
    ));

    let close = commands
        .spawn((
            SettingsCloseButton,
            RelativeCursorPosition::default(),
            Node {
                padding: UiRect::axes(px(9), px(4)),
                border: UiRect::all(px(1.2)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(header),
        ))
        .id();
    commands.spawn((
        SettingsTextLabel(TextKey::SettingsClose),
        Text::new(tr(locale, TextKey::SettingsClose)),
        ui_text_font(&font, 11.0),
        TextColor(TEXT_IVORY),
        ChildOf(close),
    ));

    commands.spawn((
        SettingsTextLabel(TextKey::SettingsLanguage),
        Text::new(tr(locale, TextKey::SettingsLanguage)),
        ui_text_font(&font, 11.5),
        TextColor(TEXT_MUTED),
        ChildOf(modal),
    ));
    let lang_row = commands
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(8),
                ..default()
            },
            ChildOf(modal),
        ))
        .id();
    for (pref, key) in [
        (LanguagePreference::Auto, TextKey::SettingsLangAuto),
        (LanguagePreference::PtBr, TextKey::SettingsLangPt),
        (LanguagePreference::EnUs, TextKey::SettingsLangEn),
    ] {
        let btn = commands
            .spawn((
                SettingsLangButton(pref),
                crate::game::hud::selector::Choice::Language(match pref {
                    LanguagePreference::Auto => 0,
                    LanguagePreference::PtBr => 1,
                    LanguagePreference::EnUs => 2,
                }),
                RelativeCursorPosition::default(),
                Node {
                    flex_grow: 1.0,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(px(8), px(6)),
                    border: UiRect::all(px(1.5)),
                    border_radius: BorderRadius::all(px(6)),
                    ..default()
                },
                BackgroundColor(CARD_BG),
                BorderColor::all(BORDER_BRASS),
                ChildOf(lang_row),
            ))
            .id();
        commands.spawn((
            SettingsTextLabel(key),
            Text::new(tr(locale, key)),
            ui_text_font(&font, 11.5),
            TextColor(TEXT_IVORY),
            ChildOf(btn),
        ));
    }

    for (bus, key) in [
        (VolumeBus::Master, TextKey::SettingsMasterVolume),
        (VolumeBus::Ambient, TextKey::SettingsAmbientVolume),
        (VolumeBus::Sfx, TextKey::SettingsSfxVolume),
        (VolumeBus::Voice, TextKey::SettingsVoiceVolume),
    ] {
        spawn_volume_row(&mut commands, modal, &font, tr(locale, key), key, bus);
    }

    super::graphics_panel::setup(&mut commands, modal, &font, &settings);
    let camera_controls = commands
        .spawn((
            Node {
                column_gap: px(8),
                ..default()
            },
            ChildOf(modal),
        ))
        .id();
    crate::game::camera_mode::button(&mut commands, camera_controls, &font, &settings);
    crate::game::gateway::preference::button(&mut commands, camera_controls, &font, &settings);
    crate::game::camera_mode::tuning::row(&mut commands, modal, &font, &settings);
    let toggles = commands
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(8),
                margin: UiRect::top(px(4)),
                ..default()
            },
            ChildOf(modal),
        ))
        .id();
    let mute_btn = commands
        .spawn((
            SettingsMuteButton,
            crate::game::hud::selector::Choice::Mute,
            RelativeCursorPosition::default(),
            Node {
                flex_grow: 1.0,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(toggles),
        ))
        .id();
    commands.spawn((
        SettingsTextLabel(TextKey::SettingsMuted),
        Text::new(tr(locale, TextKey::SettingsMuted)),
        ui_text_font(&font, 11.0),
        TextColor(TEXT_IVORY),
        ChildOf(mute_btn),
    ));
    commands.spawn((
        SettingsMuteValue,
        Text::new(tr(locale, TextKey::SettingsOff)),
        ui_text_font(&font, 11.0),
        TextColor(TEXT_GOLD),
        ChildOf(mute_btn),
    ));

    let barks_btn = commands
        .spawn((
            SettingsBarksButton,
            crate::game::hud::selector::Choice::Barks,
            RelativeCursorPosition::default(),
            Node {
                flex_grow: 1.0,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1.5)),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(toggles),
        ))
        .id();
    commands.spawn((
        SettingsTextLabel(TextKey::SettingsPeriodicBarks),
        Text::new(tr(locale, TextKey::SettingsPeriodicBarks)),
        ui_text_font(&font, 11.0),
        TextColor(TEXT_IVORY),
        ChildOf(barks_btn),
    ));
    commands.spawn((
        SettingsBarksValue,
        Text::new(tr(locale, TextKey::SettingsOn)),
        ui_text_font(&font, 11.0),
        TextColor(TEXT_GOLD),
        ChildOf(barks_btn),
    ));

    #[cfg(not(target_arch = "wasm32"))]
    crate::desktop_update::widget(&mut commands, modal, &font, true);
    commands.spawn((
        SettingsTextLabel(TextKey::SettingsSavedHint),
        Text::new(tr(locale, TextKey::SettingsSavedHint)),
        ui_text_font(&font, 10.0),
        TextColor(TEXT_MUTED),
        ChildOf(modal),
    ));
}

fn spawn_volume_row(
    commands: &mut Commands,
    parent: Entity,
    font: &UiFont,
    title: &str,
    key: TextKey,
    bus: VolumeBus,
) {
    let row = commands
        .spawn((
            Node {
                width: percent(100),
                align_items: AlignItems::Center,
                column_gap: px(8),
                ..default()
            },
            ChildOf(parent),
        ))
        .id();
    commands.spawn((
        SettingsTextLabel(key),
        Text::new(title),
        ui_text_font(font, 11.5),
        TextColor(TEXT_IVORY),
        Node {
            width: px(155),
            ..default()
        },
        ChildOf(row),
    ));
    let minus = commands
        .spawn((
            SettingsVolumeStep(bus, -0.10),
            crate::game::hud::selector::Choice::Level(bus, -1),
            RelativeCursorPosition::default(),
            Node {
                width: px(24),
                height: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(row),
        ))
        .id();
    commands.spawn((
        Text::new("-"),
        ui_text_font(font, 13.0),
        TextColor(TEXT_GOLD),
        ChildOf(minus),
    ));
    let track = commands
        .spawn((
            Node {
                flex_grow: 1.0,
                height: px(10),
                border_radius: BorderRadius::all(px(4)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(TRACK_BG),
            ChildOf(row),
        ))
        .id();
    commands.spawn((
        SettingsVolumeFill(bus),
        Node {
            width: percent(85),
            height: percent(100),
            ..default()
        },
        BackgroundColor(FILL_GOLD),
        ChildOf(track),
    ));
    let plus = commands
        .spawn((
            SettingsVolumeStep(bus, 0.10),
            crate::game::hud::selector::Choice::Level(bus, 1),
            RelativeCursorPosition::default(),
            Node {
                width: px(24),
                height: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                border: UiRect::all(px(1.0)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
            BackgroundColor(CARD_BG),
            BorderColor::all(BORDER_BRASS),
            ChildOf(row),
        ))
        .id();
    commands.spawn((
        Text::new("+"),
        ui_text_font(font, 13.0),
        TextColor(TEXT_GOLD),
        ChildOf(plus),
    ));
    commands.spawn((
        SettingsVolumePct(bus),
        Text::new("85%"),
        ui_text_font(font, 11.0),
        TextColor(TEXT_MUTED),
        Node {
            width: px(36),
            ..default()
        },
        ChildOf(row),
    ));
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    photo: Res<crate::photo::PhotoMode>,
    mut settings: ResMut<SettingsState>,
    mut bag: ResMut<HunterBagState>,
    mut stable: ResMut<StableUiState>,
    mut ui: SettingsUi,
) {
    // Photo mode hides the panel without closing it; it must not react to input meanwhile.
    let focused = window.single().is_ok_and(|w| w.focused) && !photo.active();
    let clicked = focused && mouse.just_pressed(MouseButton::Left);
    let prev_locale = settings.active_locale();
    let mut dirty = false;

    if focused {
        if keys.just_pressed(KeyCode::KeyO) {
            settings.open = !settings.open;
        }
        if (keys.just_pressed(KeyCode::Escape)
            || keys.just_pressed(KeyCode::KeyB)
            || keys.just_pressed(KeyCode::KeyG))
            && settings.open
        {
            settings.open = false;
        }
    }
    if clicked {
        if ui.toggle_btns.iter().any(|c| c.cursor_over()) {
            settings.open = !settings.open;
        } else if settings.open {
            if ui.close_btns.iter().any(|c| c.cursor_over()) {
                settings.open = false;
            }
            for (lang_btn, cursor, _) in &ui.lang_btns {
                if cursor.cursor_over() && settings.language != lang_btn.0 {
                    settings.language = lang_btn.0;
                    dirty = true;
                }
            }
            for (step, cursor) in &ui.vol_steps {
                if cursor.cursor_over() {
                    let target = volume_field_mut(&mut settings, step.0);
                    *target = ((*target + step.1) * 100.0).round() / 100.0;
                    dirty = true;
                }
            }
            if ui.mute_btn.0.cursor_over() {
                settings.muted = !settings.muted;
                dirty = true;
            }
            if ui.barks_btn.0.cursor_over() {
                settings.periodic_barks = !settings.periodic_barks;
                dirty = true;
            }
        }
    }

    if settings.open {
        if bag.open {
            bag.open = false;
        }
        if stable.open {
            stable.open = false;
        }
    }
    if dirty {
        settings.persist(prev_locale);
    }

    let desired = if settings.open {
        Display::Flex
    } else {
        Display::None
    };
    if ui.modal.display != desired {
        ui.modal.display = desired;
    }

    let locale = settings.active_locale();
    for (label, mut text) in &mut ui.labels {
        let translated = tr(locale, label.0);
        if text.0 != translated {
            text.0 = translated.to_owned();
        }
    }
    for (btn, cursor, mut border) in &mut ui.lang_btns {
        let active = settings.language == btn.0 || cursor.cursor_over();
        *border = BorderColor::all(if active { BORDER_ACTIVE } else { BORDER_BRASS });
    }
    for (fill, mut node) in &mut ui.vol_fills {
        let val = volume_field(&settings, fill.0);
        node.width = percent(val * 100.0);
    }
    for (pct, mut text) in &mut ui.vol_pcts {
        let s = format!("{:.0}%", volume_field(&settings, pct.0) * 100.0);
        if text.0 != s {
            text.0 = s;
        }
    }
    let mute_txt = tr(
        locale,
        if settings.muted {
            TextKey::SettingsOn
        } else {
            TextKey::SettingsOff
        },
    );
    if ui.mute_val.0 != mute_txt {
        ui.mute_val.0 = mute_txt.to_owned();
    }
    *ui.mute_btn.1 = BorderColor::all(if settings.muted {
        BORDER_ACTIVE
    } else {
        BORDER_BRASS
    });

    let barks_txt = tr(
        locale,
        if settings.periodic_barks {
            TextKey::SettingsOn
        } else {
            TextKey::SettingsOff
        },
    );
    if ui.barks_val.0 != barks_txt {
        ui.barks_val.0 = barks_txt.to_owned();
    }
    *ui.barks_btn.1 = BorderColor::all(if settings.periodic_barks {
        BORDER_ACTIVE
    } else {
        BORDER_BRASS
    });
}

fn volume_field(settings: &SettingsState, bus: VolumeBus) -> f32 {
    match bus {
        VolumeBus::Master => settings.master_volume,
        VolumeBus::Ambient => settings.ambient_volume,
        VolumeBus::Sfx => settings.sfx_volume,
        VolumeBus::Voice => settings.voice_volume,
    }
}

pub(in crate::game) fn volume_field_mut(settings: &mut SettingsState, bus: VolumeBus) -> &mut f32 {
    match bus {
        VolumeBus::Master => &mut settings.master_volume,
        VolumeBus::Ambient => &mut settings.ambient_volume,
        VolumeBus::Sfx => &mut settings.sfx_volume,
        VolumeBus::Voice => &mut settings.voice_volume,
    }
}
