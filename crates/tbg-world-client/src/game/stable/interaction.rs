//! Zone detection, click handling and selection dispatch for the stable modal: a card sends
//! `SelectIndividual` with its MountInstanceId (ADR-0052); a scripted tour may still name a
//! coat, which the authority resolves to that coat's first individual.

use crate::frontier_ui as theme;
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::content::{ContentId, DefinitionKind};
use tbg_world_protocol::INSTANCE_ACTIVE;

use super::super::{
    GameCatalog, GameFrame, Link, Session, hunter_bag, i18n, send, settings::SettingsState,
};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, StableCloseButton, StableLabel, StableModal, StableMountButton,
    StablePageButton, StableUiState,
};

/// The message for the pending choice, if one is pending and may be sent now.
fn selection(
    state: &mut StableUiState,
    frame: &GameFrame,
    catalog: &GameCatalog,
    session: &Session,
) -> Option<tbg_world_protocol::ClientMsg> {
    let now = session.clock.elapsed();
    if let Some(instance) = state.requested_instance.take() {
        let owned = frame
            .mount_individuals
            .iter()
            .any(|row| row.instance_id == instance);
        return owned
            .then(|| session.sync.prepare_select_individual(instance, now))
            .flatten();
    }
    let key = state.requested_mount.take()?;
    let ordinal = catalog.0.content_ref(ContentId {
        kind: DefinitionKind::Mount,
        key,
    })?;
    frame
        .mount_experience
        .iter()
        .any(|row| row.mount_ref == ordinal)
        .then(|| session.sync.prepare_select_mount(ordinal, now))
        .flatten()
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn update(
    mut city: ResMut<super::super::city::ServiceContext>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut state: ResMut<StableUiState>,
    mut bag: ResMut<hunter_bag::HunterBagState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    close_btn: Query<&RelativeCursorPosition, With<StableCloseButton>>,
    pages: Query<(&RelativeCursorPosition, &StablePageButton)>,
    mut mount_btns: Query<(
        &RelativeCursorPosition,
        &StableMountButton,
        &mut BorderColor,
        &mut BackgroundColor,
    )>,
    mut labels: Query<(&StableLabel, &mut Text)>,
    mut modal_node: Single<&mut Node, With<StableModal>>,
) {
    let in_zone = city.near_stable(&catalog);
    state.in_zone = in_zone;
    state.open = city.handler(&catalog) == super::super::city::Handler::Stable;
    let focused = window.single().is_ok_and(|w| w.focused);
    if focused && mouse.just_pressed(MouseButton::Left) && state.open {
        if close_btn.iter().any(RelativeCursorPosition::cursor_over) {
            state.open = false;
            city.close();
        }
        for (cursor, step) in &pages {
            if cursor.cursor_over() {
                state.page = (state.page as i32 + step.0).max(0) as usize;
            }
        }
        for (cursor, btn, ..) in &mount_btns {
            if cursor.cursor_over() && in_zone {
                state.requested_instance = Some(btn.0);
            }
        }
    }

    if state.open && bag.open {
        bag.open = false;
    }

    if in_zone
        && let Some(msg) = selection(&mut state, &frame, &catalog, &session)
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        send(&mut session.sync, &catalog.0, connection, &msg, now);
        state.open = false;
        city.close();
    }

    let show_modal = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    if modal_node.display != show_modal {
        modal_node.display = show_modal;
    }
    if !state.open {
        return;
    }

    let locale = settings.active_locale();
    for (label, mut text) in &mut labels {
        let StableLabel::Fixed(key) = *label;
        let translated = i18n::tr(locale, key);
        if text.0 != translated {
            text.0 = translated.to_owned();
        }
    }

    let active = frame
        .mount_individuals
        .iter()
        .find(|row| row.flags & INSTANCE_ACTIVE != 0)
        .map(|row| row.instance_id);
    for (cursor, btn, mut border, mut background) in &mut mount_btns {
        let current = active == Some(btn.0);
        border.set_if_neq(BorderColor::all(if current || cursor.cursor_over() {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        }));
        background.set_if_neq(BackgroundColor(if current {
            theme::SELECTED
        } else if cursor.cursor_over() {
            theme::ELEVATED
        } else {
            theme::CARD
        }));
    }
}
