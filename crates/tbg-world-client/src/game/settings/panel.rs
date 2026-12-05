//! Input and active page state for the frontier Settings modal.

use bevy::{
    ecs::system::SystemParam,
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};

use super::{SettingsState, copy::Translated};
use crate::{
    frontier_ui as ui,
    game::{
        hud::selector::{Choice, KeyboardFocus},
        hunter_bag::HunterBagState,
        i18n::LanguagePreference,
        map::WorldInput,
        stable::StableUiState,
    },
};

pub(in crate::game) use super::view::setup;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::game) enum Section {
    General,
    Audio,
    #[default]
    Graphics,
    Controls,
}

impl Section {
    pub(super) const ALL: [Self; 4] = [Self::General, Self::Audio, Self::Graphics, Self::Controls];

    pub(in crate::game) fn accepts(self, choice: Choice) -> bool {
        match choice {
            Choice::SettingsTab(_) | Choice::SettingsClose => true,
            Choice::Language(_) => self == Self::General,
            Choice::Level(..) | Choice::Mute | Choice::Barks => self == Self::Audio,
            Choice::Detail(_) | Choice::DetailAuto | Choice::PassageEnergy => {
                self == Self::Graphics
            }
            Choice::CameraMode | Choice::CameraAdjust(_) => self == Self::Controls,
            _ => false,
        }
    }
}

#[derive(Component)]
pub(in crate::game) struct SettingsToggleButton;
#[derive(Component)]
pub(super) struct Modal;
#[derive(Component)]
pub(super) struct Page(pub Section);
#[derive(Component)]
pub(super) struct ScrollArea;
#[derive(Component)]
pub(in crate::game) struct PointerChoice;
#[derive(Component)]
pub(super) struct SelectedMark(pub Choice);

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct SettingsUi<'w, 's> {
    modal: Single<'w, 's, &'static mut Node, (With<Modal>, Without<Page>)>,
    pages:
        Query<'w, 's, (&'static Page, &'static mut Node), (Without<Modal>, Without<SelectedMark>)>,
    markers:
        Query<'w, 's, (&'static SelectedMark, &'static mut Node), (Without<Page>, Without<Modal>)>,
    scroll: Single<
        'w,
        's,
        (
            &'static RelativeCursorPosition,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static mut ScrollPosition,
        ),
        With<ScrollArea>,
    >,
    toggles: Query<
        'w,
        's,
        (
            &'static RelativeCursorPosition,
            &'static InheritedVisibility,
            &'static ComputedNode,
        ),
        With<SettingsToggleButton>,
    >,
    buttons: Query<
        'w,
        's,
        (
            &'static Choice,
            &'static RelativeCursorPosition,
            &'static InheritedVisibility,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static mut BackgroundColor,
            &'static mut BorderColor,
        ),
        With<PointerChoice>,
    >,
    labels: Query<'w, 's, (&'static Translated, &'static mut Text)>,
}

pub(in crate::game) fn activate(settings: &mut SettingsState, choice: Choice) {
    if !settings.section.accepts(choice) {
        return;
    }
    let previous = settings.active_locale();
    match choice {
        Choice::SettingsTab(tab) => {
            settings.section = tab;
            return;
        }
        Choice::SettingsClose => {
            settings.open = false;
            return;
        }
        Choice::Language(index) => {
            let Some(&language) = [
                LanguagePreference::Auto,
                LanguagePreference::PtBr,
                LanguagePreference::EnUs,
            ]
            .get(index) else {
                return;
            };
            settings.language = language;
        }
        Choice::Level(bus, direction) => bus.step(settings, direction),
        Choice::Mute => settings.muted = !settings.muted,
        Choice::Barks => settings.periodic_barks = !settings.periodic_barks,
        Choice::Detail(detail) => settings.choose_detail(detail),
        Choice::DetailAuto => settings.follow_hardware(),
        Choice::PassageEnergy => settings.passage_energy = !settings.passage_energy,
        Choice::CameraMode => settings.camera.toggle(),
        Choice::CameraAdjust(action) => crate::game::camera_mode::tuning::adjust(settings, action),
        _ => return,
    }
    settings.persist(previous);
}

pub(in crate::game) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut wheel: MessageReader<MouseWheel>,
    input: WorldInput,
    focus: Res<KeyboardFocus>,
    mut settings: ResMut<SettingsState>,
    mut bag: ResMut<HunterBagState>,
    mut stable: ResMut<StableUiState>,
    mut views: SettingsUi,
) {
    let accepts_input = input.enabled() && window.focused;
    if accepts_input {
        handle_input(&keys, &mouse, &mut settings, &views);
    }

    let display = visible(settings.open);
    views
        .modal
        .reborrow()
        .map_unchanged(|node| &mut node.display)
        .set_if_neq(display);
    if !settings.open {
        wheel.clear();
        return;
    }

    if bag.open {
        bag.open = false;
    }
    if stable.open {
        stable.open = false;
    }

    let mut switched = false;
    for (page, mut node) in &mut views.pages {
        switched |= node
            .reborrow()
            .map_unchanged(|node| &mut node.display)
            .set_if_neq(visible(page.0 == settings.section));
    }
    let (cursor, area, area_transform, mut position) = views.scroll.into_inner();
    if switched {
        position.0 = Vec2::ZERO;
        wheel.clear();
    } else if accepts_input {
        let delta = if cursor.cursor_over() {
            wheel.read().map(scroll_delta).sum()
        } else {
            wheel.clear();
            0.
        };
        let offset = focus_offset(&keys, &focus, area, area_transform, &views.buttons);
        let limit = (area.content_size.y - area.size.y).max(0.) * area.inverse_scale_factor();
        let position_y = (position.y + offset - delta).clamp(0., limit);
        if position_y != position.y {
            position.y = position_y;
        }
    } else {
        wheel.clear();
    }
    refresh(
        &settings,
        &mut views.buttons,
        &mut views.markers,
        &mut views.labels,
    );
}

fn scroll_delta(event: &MouseWheel) -> f32 {
    match event.unit {
        MouseScrollUnit::Line => event.y * 32.,
        MouseScrollUnit::Pixel => event.y,
    }
}

#[allow(clippy::type_complexity)]
fn focus_offset(
    keys: &ButtonInput<KeyCode>,
    focus: &KeyboardFocus,
    area: &ComputedNode,
    area_transform: &UiGlobalTransform,
    buttons: &Query<
        (
            &Choice,
            &RelativeCursorPosition,
            &InheritedVisibility,
            &ComputedNode,
            &UiGlobalTransform,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<PointerChoice>,
    >,
) -> f32 {
    if !keys.any_just_pressed([KeyCode::Tab, KeyCode::F6]) {
        return 0.;
    }
    let Some((_, _, _, node, transform, ..)) =
        buttons.iter().find(|(choice, _, visibility, node, ..)| {
            visibility.get() && !node.is_empty() && focus.settings_content(**choice)
        })
    else {
        return 0.;
    };
    let y = transform.translation.y - area_transform.translation.y;
    let min = y - node.size.y * 0.5 - 4.;
    let max = y + node.size.y * 0.5 + 4.;
    let half = area.size.y * 0.5;
    let overshoot = if min < -half {
        min + half
    } else {
        (max - half).max(0.)
    };
    overshoot * area.inverse_scale_factor()
}

fn handle_input(
    keys: &ButtonInput<KeyCode>,
    mouse: &ButtonInput<MouseButton>,
    settings: &mut SettingsState,
    views: &SettingsUi,
) {
    if keys.just_pressed(KeyCode::KeyO) {
        settings.open = !settings.open;
    }
    if keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyB, KeyCode::KeyG]) && settings.open {
        settings.open = false;
    }
    if !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    if views
        .toggles
        .iter()
        .any(|(cursor, visibility, node)| over(cursor, visibility, node))
    {
        settings.open = !settings.open;
    } else if settings.open
        && let Some((choice, ..)) =
            views
                .buttons
                .iter()
                .find(|(choice, cursor, visibility, node, ..)| {
                    settings.section.accepts(**choice) && over(cursor, visibility, node)
                })
    {
        activate(settings, *choice);
    }
}

fn over(
    cursor: &RelativeCursorPosition,
    visibility: &InheritedVisibility,
    node: &ComputedNode,
) -> bool {
    visibility.get() && !node.is_empty() && cursor.cursor_over()
}

#[allow(clippy::type_complexity)]
fn refresh(
    settings: &SettingsState,
    buttons: &mut Query<
        (
            &Choice,
            &RelativeCursorPosition,
            &InheritedVisibility,
            &ComputedNode,
            &UiGlobalTransform,
            &mut BackgroundColor,
            &mut BorderColor,
        ),
        With<PointerChoice>,
    >,
    markers: &mut Query<(&SelectedMark, &mut Node), (Without<Page>, Without<Modal>)>,
    labels: &mut Query<(&Translated, &mut Text)>,
) {
    let locale = settings.active_locale();
    for (label, mut text) in labels {
        label.apply(locale, &mut text);
    }
    for (mark, mut node) in markers {
        node.reborrow()
            .map_unchanged(|node| &mut node.display)
            .set_if_neq(visible(selected(settings, mark.0)));
    }
    for (choice, cursor, visibility, node, _, mut background, mut border) in buttons {
        let active = selected(settings, *choice);
        let hovered = over(cursor, visibility, node);
        let (fill, stroke) = if active {
            (ui::SELECTED, ui::GOLD_BRIGHT)
        } else if hovered {
            (ui::ELEVATED, ui::BRONZE)
        } else {
            (ui::CARD, ui::BORDER)
        };
        background.set_if_neq(BackgroundColor(fill));
        border.set_if_neq(BorderColor::all(stroke));
    }
}

pub(super) fn visible(open: bool) -> Display {
    if open { Display::Flex } else { Display::None }
}

fn selected(settings: &SettingsState, choice: Choice) -> bool {
    match choice {
        Choice::SettingsTab(tab) => tab == settings.section,
        Choice::Language(0) => settings.language == LanguagePreference::Auto,
        Choice::Language(1) => settings.language == LanguagePreference::PtBr,
        Choice::Language(2) => settings.language == LanguagePreference::EnUs,
        Choice::Detail(detail) => !settings.follows_hardware() && detail == settings.detail,
        Choice::DetailAuto => settings.follows_hardware(),
        Choice::Mute => settings.muted,
        Choice::Barks => settings.periodic_barks,
        Choice::PassageEnergy => settings.passage_energy,
        _ => false,
    }
}
