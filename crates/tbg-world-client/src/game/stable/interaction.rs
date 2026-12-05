//! Zone detection, keyboard/click handling, and `SelectMount` dispatch for the stable modal.

use crate::frontier_ui as theme;
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::content::{ContentId, DefinitionKind};

use super::super::{
    GameCatalog, GameFrame, Link, Session, hunter_bag, i18n, send, settings::SettingsState,
};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, StableCloseButton, StableLabel, StableModal, StableMountButton,
    StableUiState,
};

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
    mut mount_btns: Query<(
        &RelativeCursorPosition,
        &StableMountButton,
        &mut BorderColor,
        &mut BackgroundColor,
        &mut Node,
    )>,
    mut labels: Query<(&StableLabel, &mut Text)>,
    mut modal_node: Single<&mut Node, (With<StableModal>, Without<StableMountButton>)>,
) {
    let in_zone = city.near_stable(&catalog);
    state.in_zone = in_zone;
    state.open = city.handler(&catalog) == super::super::city::Handler::Stable;
    let focused = window.single().is_ok_and(|w| w.focused);
    if focused && mouse.just_pressed(MouseButton::Left) {
        if state.open {
            for cursor in &close_btn {
                if cursor.cursor_over() {
                    state.open = false;
                    city.close();
                }
            }
            for (cursor, btn, _, _, node) in &mount_btns {
                if node.display != Display::None && cursor.cursor_over() && in_zone {
                    state.requested_mount = Some(btn.0);
                }
            }
        }
    }

    if state.open && bag.open {
        bag.open = false;
    }

    // 2. Dispatch authoritative `SelectMount` to server!
    if let Some(mount_key) = state.requested_mount.take()
        && in_zone
        && let Some(ordinal) = catalog.0.content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: mount_key,
        })
        && frame
            .mount_experience
            .iter()
            .any(|row| row.mount_ref == ordinal)
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_select_mount(ordinal, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
            state.open = false;
            city.close();
        }
    }

    let show_modal = if state.open {
        Display::Flex
    } else {
        Display::None
    };
    if modal_node.display != show_modal {
        modal_node.display = show_modal;
    }

    let active_mount_key = frame
        .entities
        .iter()
        .find(|e| e.local)
        .and_then(|e| catalog.0.definition_id(e.content_ref))
        .map(|id| id.key);

    let locale = settings.active_locale();
    for (label, mut text) in &mut labels {
        let translated = match *label {
            StableLabel::Fixed(key) => i18n::tr(locale, key).to_owned(),
            StableLabel::MountName(key) => i18n::display_name(locale, key),
            StableLabel::MountRole(fam) => i18n::stable_role(locale, fam).to_owned(),
            StableLabel::MountSpeed(spd) => {
                spd.replace("Vel.", i18n::tr(locale, i18n::TextKey::StableSpeedPrefix))
            }
            StableLabel::MountExperience(key) => {
                super::ledger::caption(&frame, &catalog, locale, key)
            }
        };
        if text.0 != translated {
            text.0 = translated;
        }
    }

    for (cursor, btn, mut border, mut background, mut node) in &mut mount_btns {
        let owned = frame.mount_experience.iter().any(|row| {
            catalog
                .0
                .definition_id(row.mount_ref)
                .is_some_and(|id| id.key == btn.0)
        });
        let display = if owned { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
        let is_current = active_mount_key.is_some_and(|key| {
            key == btn.0
                || crate::game::catalog::line_forms(&catalog.0, btn.0)
                    .iter()
                    .any(|s| s.key() == key)
        });
        border.set_if_neq(BorderColor::all(if is_current || cursor.cursor_over() {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        }));
        background.set_if_neq(BackgroundColor(if is_current {
            theme::SELECTED
        } else if cursor.cursor_over() {
            theme::ELEVATED
        } else {
            theme::CARD
        }));
    }
}
