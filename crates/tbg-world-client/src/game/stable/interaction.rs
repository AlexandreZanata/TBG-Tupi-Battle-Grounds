//! Zone detection, keyboard/click handling, and `SelectMount` dispatch for the stable modal.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::{
    Position,
    content::{ContentId, DefinitionKind},
    preview_region_key,
};

use super::super::{
    GameCatalog, GameFrame, Link, Session, hunter_bag, i18n, send, settings::SettingsState,
};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, StableCloseButton, StableLabel, StableModal, StableMountButton,
    StablePromptButton, StableUiState,
};

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn update(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    mut state: ResMut<StableUiState>,
    mut bag: ResMut<hunter_bag::HunterBagState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    prompt_btn: Query<&RelativeCursorPosition, With<StablePromptButton>>,
    close_btn: Query<&RelativeCursorPosition, With<StableCloseButton>>,
    mut mount_btns: Query<(
        &RelativeCursorPosition,
        &StableMountButton,
        &mut BorderColor,
    )>,
    mut labels: Query<(&StableLabel, &mut Text)>,
    mut prompt_node: Single<&mut Node, (With<StablePromptButton>, Without<StableModal>)>,
    mut modal_node: Single<&mut Node, (With<StableModal>, Without<StablePromptButton>)>,
) {
    // 1. Check whether local player stands inside the region's Casa da Montaria yard!
    let in_zone = frame
        .entities
        .iter()
        .find(|e| e.local)
        .zip(
            frame
                .region_id
                .and_then(preview_region_key)
                .and_then(|key| catalog.0.region(key))
                .and_then(|region| region.stable()),
        )
        .is_some_and(|(player, stable)| {
            stable.contains(Position::new(
                player.x_cm.round() as i32,
                player.z_cm.round() as i32,
            ))
        });

    state.in_zone = in_zone;
    if !in_zone {
        state.open = false;
    }

    let focused = window.single().is_ok_and(|w| w.focused);
    let clicked = focused && mouse.just_pressed(MouseButton::Left);
    if focused {
        if keys.just_pressed(KeyCode::KeyG) && in_zone {
            state.open = !state.open;
        }
        if keys.just_pressed(KeyCode::Escape) && state.open {
            state.open = false;
        }
    }
    if clicked {
        if in_zone && !state.open {
            for cursor in &prompt_btn {
                if cursor.cursor_over() {
                    state.open = true;
                }
            }
        } else if state.open {
            for cursor in &close_btn {
                if cursor.cursor_over() {
                    state.open = false;
                }
            }
            for (cursor, btn, _) in &mount_btns {
                if cursor.cursor_over() && in_zone {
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
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(msg) = session.sync.prepare_select_mount(ordinal, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
            state.open = false;
        }
    }

    // 3. Update prompt & modal visibility + active mount card highlight!
    let show_prompt = if in_zone && !state.open {
        Display::Flex
    } else {
        Display::None
    };
    if prompt_node.display != show_prompt {
        prompt_node.display = show_prompt;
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
            StableLabel::MountName("starter-mount") => match locale {
                i18n::Locale::PtBr => "Raptor da Floresta".to_owned(),
                i18n::Locale::EnUs => "Forest Raptor".to_owned(),
            },
            StableLabel::MountName(key) => i18n::display_name(locale, key),
            StableLabel::MountRole(fam) => i18n::stable_role(locale, fam).to_owned(),
            StableLabel::MountSpeed(spd) => {
                spd.replace("Vel.", i18n::tr(locale, i18n::TextKey::StableSpeedPrefix))
            }
        };
        if text.0 != translated {
            text.0 = translated;
        }
    }

    for (cursor, btn, mut border) in &mut mount_btns {
        let is_current = active_mount_key.is_some_and(|key| {
            key == btn.0
                || (btn.0 == catalog.0.mount().key()
                    && catalog.0.mount().evolution().iter().any(|s| s.key() == key))
        });
        *border = BorderColor::all(if is_current || cursor.cursor_over() {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        });
    }
}
