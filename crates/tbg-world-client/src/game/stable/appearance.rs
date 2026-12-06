//! Cosmetic body skin and saddle finish strip inside Casa da Montaria (ADR-0055).
//! Sends `MountCustomize` intents bound to the active individual (`MountInstanceId`) and drives
//! live world previews without touching ECO05 functional equipment.

use std::sync::Arc;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::content::MountSkinTarget;
use tbg_world_protocol::{
    INSTANCE_ACTIVE, MountAction, MountCustomizationView, MountIntent, MountResult, MountStyle,
    ResultCode,
};

use super::super::{
    GameCatalog, GameFrame, Link, Session, customization::mount_operation, i18n, send,
    settings::SettingsState,
};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, CARD_BG, StableAppearanceStrip, StableSkinButton, StableUiState,
    TEXT_GOLD, TEXT_IVORY, TEXT_MUTED,
};
use crate::frontier_ui as theme;

fn status_line(locale: i18n::Locale, status: MountResult) -> Option<&'static str> {
    let pt = locale == i18n::Locale::PtBr;
    match status {
        MountResult::Ready => None,
        MountResult::Applied => Some(if pt {
            "Aparência aplicada."
        } else {
            "Appearance updated."
        }),
        MountResult::AlreadyUnlocked => Some(if pt {
            "Pele já desbloqueada."
        } else {
            "Skin already unlocked."
        }),
        MountResult::SkinLocked => Some(if pt {
            "Pele bloqueada: obtenha o emblema primeiro."
        } else {
            "Skin locked: obtain its token first."
        }),
        MountResult::ItemUnavailable => Some(if pt {
            "Emblema ausente na mochila."
        } else {
            "Unlock token not found in your bag."
        }),
        MountResult::Restricted => Some(if pt {
            "Aproxime-se da Casa da Montaria fora de combate."
        } else {
            "Stand at the Mount Stable out of combat."
        }),
        MountResult::Incompatible => Some(if pt {
            "Incompatível com esta espécie."
        } else {
            "Incompatible with this species."
        }),
        MountResult::Stale | MountResult::Conflict => Some(if pt {
            "Atualizando estado da montaria..."
        } else {
            "Refreshing mount state..."
        }),
        MountResult::Invalid | MountResult::Unavailable => Some(if pt {
            "Operação indisponível."
        } else {
            "Action unavailable."
        }),
    }
}

fn spawn_button(
    row: &mut ChildSpawnerCommands,
    button: StableSkinButton,
    caption: String,
    active: bool,
    muted: bool,
    font: &i18n::UiFont,
) {
    row.spawn((
        button,
        RelativeCursorPosition::default(),
        Node {
            padding: UiRect::axes(px(10), px(5)),
            border: UiRect::all(px(1.)),
            border_radius: theme::small_radius(),
            ..default()
        },
        BackgroundColor(if active { theme::SELECTED } else { CARD_BG }),
        BorderColor::all(if active { BORDER_ACTIVE } else { BORDER_BRASS }),
    ))
    .with_child((
        Text::new(caption),
        i18n::ui_text_font(font, 12.),
        TextColor(if active {
            TEXT_GOLD
        } else if muted {
            TEXT_MUTED
        } else {
            TEXT_IVORY
        }),
        TextLayout::default().with_no_wrap(),
    ));
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(in crate::game) fn update(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Query<&Window, With<PrimaryWindow>>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    font: Res<i18n::UiFont>,
    mut state: ResMut<StableUiState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    strip: Single<(Entity, &mut Node), With<StableAppearanceStrip>>,
    mut buttons: Query<(
        &RelativeCursorPosition,
        &StableSkinButton,
        &mut BorderColor,
        &mut BackgroundColor,
    )>,
    mut painted: Local<
        Option<(
            u64,
            Option<Arc<MountCustomizationView>>,
            Option<ResultCode>,
            i18n::Locale,
        )>,
    >,
) {
    let (strip_entity, mut strip_node) = strip.into_inner();
    if !state.open {
        state.preview_style = None;
        state.browsed_mount = None;
        return;
    }

    let active = frame
        .mount_individuals
        .iter()
        .find(|row| row.flags & INSTANCE_ACTIVE != 0)
        .or_else(|| frame.mount_individuals.first());
    let Some(active) = active else {
        state.preview_style = None;
        strip_node.display = Display::None;
        return;
    };
    let mount_id = active.instance_id;
    let view = frame
        .mount_customization
        .as_ref()
        .filter(|view| view.mount_instance_id == mount_id)
        .cloned();

    // Fetch current cosmetic state whenever the stable opens or switches individuals.
    if state.browsed_mount != Some(mount_id)
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        let intent = MountIntent {
            mount_instance_id: mount_id,
            action: MountAction::Browse,
            revision: 0,
            operation: [0; 16],
        };
        if let Some(msg) = session.sync.prepare_mount_customization(intent, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
            state.browsed_mount = Some(mount_id);
        }
    }

    let locale = settings.active_locale();
    let pt = locale == i18n::Locale::PtBr;

    // Update hover preview and dispatch clicks against the currently rendered buttons.
    let mut hovered_preview = None;
    let mut clicked_action = None;
    let focused = window.single().is_ok_and(|w| w.focused);
    let clicked = focused && mouse.just_pressed(MouseButton::Left) && state.in_zone;
    let current_style = view.as_deref().map_or(MountStyle::default(), |v| v.style);

    for (cursor, button, mut border, mut bg) in &mut buttons {
        let over = cursor.cursor_over();
        if over {
            hovered_preview = Some(match *button {
                StableSkinButton::Body { ordinal, .. } => (ordinal, current_style.saddle_skin),
                StableSkinButton::Saddle { ordinal, .. } => (current_style.skin, ordinal),
                StableSkinButton::Restore => (0, 0),
            });
            if clicked {
                clicked_action = match *button {
                    StableSkinButton::Body {
                        ordinal,
                        unlocked,
                        has_token,
                    } => {
                        if ordinal == 0 || unlocked {
                            Some(MountAction::ApplySkin(ordinal))
                        } else if has_token {
                            Some(MountAction::UnlockSkin(ordinal))
                        } else {
                            None
                        }
                    }
                    StableSkinButton::Saddle {
                        ordinal,
                        unlocked,
                        has_token,
                    } => {
                        if ordinal == 0 || unlocked {
                            Some(MountAction::ApplySaddleSkin(ordinal))
                        } else if has_token {
                            Some(MountAction::UnlockSkin(ordinal))
                        } else {
                            None
                        }
                    }
                    StableSkinButton::Restore => Some(MountAction::RestoreDefaults),
                };
            }
        }
        let selected = match *button {
            StableSkinButton::Body { ordinal, .. } => current_style.skin == ordinal,
            StableSkinButton::Saddle { ordinal, .. } => current_style.saddle_skin == ordinal,
            StableSkinButton::Restore => false,
        };
        border.set_if_neq(BorderColor::all(if selected || over {
            BORDER_ACTIVE
        } else {
            BORDER_BRASS
        }));
        bg.set_if_neq(BackgroundColor(if selected {
            theme::SELECTED
        } else if over {
            theme::ELEVATED
        } else {
            CARD_BG
        }));
    }
    state.preview_style = hovered_preview;

    if let Some(action) = clicked_action
        && let Some(view) = &view
        && let Some(operation) = mount_operation()
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        let intent = MountIntent {
            mount_instance_id: mount_id,
            action,
            revision: view.style.revision,
            operation,
        };
        if let Some(msg) = session.sync.prepare_mount_customization(intent, now) {
            send(&mut session.sync, &catalog.0, connection, &msg, now);
        }
    }

    let refusal = frame
        .customization_result
        .filter(|code| *code != ResultCode::Accepted);
    let same_paint = painted
        .as_ref()
        .is_some_and(|(id, prev, prev_refusal, loc)| {
            *id == mount_id
                && *prev_refusal == refusal
                && *loc == locale
                && match (prev, &view) {
                    (Some(a), Some(b)) => Arc::ptr_eq(a, b) || a == b,
                    (None, None) => true,
                    _ => false,
                }
        });
    if same_paint {
        return;
    }
    *painted = Some((mount_id, view.clone(), refusal, locale));

    let Some(view) = view else {
        strip_node.display = Display::None;
        return;
    };
    if view.skins.is_empty() && !view.style.customized() {
        strip_node.display = Display::None;
        commands.entity(strip_entity).despawn_related::<Children>();
        return;
    }

    strip_node.display = Display::Flex;
    let customization = catalog.0.mount().customization();
    let body_skins: Vec<_> = view
        .skins
        .iter()
        .filter_map(|opt| {
            let def = customization.skin(opt.definition)?;
            (def.target == MountSkinTarget::Body).then_some((def, *opt))
        })
        .collect();
    let saddle_skins: Vec<_> = view
        .skins
        .iter()
        .filter_map(|opt| {
            let def = customization.skin(opt.definition)?;
            (def.target == MountSkinTarget::Saddle).then_some((def, *opt))
        })
        .collect();

    commands.entity(strip_entity).despawn_related::<Children>();
    commands.entity(strip_entity).with_children(|strip| {
        strip
            .spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|header| {
                let heading = if pt {
                    format!("Aparência · Nº {mount_id}")
                } else {
                    format!("Appearance · #{mount_id}")
                };
                header.spawn((
                    Text::new(heading),
                    i18n::ui_text_font(&font, 13.),
                    TextColor(TEXT_GOLD),
                ));
                let message = match refusal {
                    Some(ResultCode::Busy) => Some(if pt {
                        "Servidor ocupado, tente novamente."
                    } else {
                        "Server busy, please try again."
                    }),
                    Some(_) => Some(if pt {
                        "Operação recusada pelo servidor."
                    } else {
                        "Action refused by the server."
                    }),
                    None => status_line(locale, view.status),
                };
                if let Some(msg) = message {
                    header.spawn((
                        Text::new(msg),
                        i18n::ui_text_font(&font, 12.),
                        TextColor(TEXT_MUTED),
                    ));
                }
                if view.style.customized() {
                    spawn_button(
                        header,
                        StableSkinButton::Restore,
                        if pt {
                            "Restaurar padrão"
                        } else {
                            "Restore defaults"
                        }
                        .to_owned(),
                        false,
                        false,
                        &font,
                    );
                }
            });

        if !body_skins.is_empty() {
            strip
                .spawn(Node {
                    width: percent(100),
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new(if pt { "Pele:" } else { "Coat:" }),
                        i18n::ui_text_font(&font, 12.),
                        TextColor(TEXT_MUTED),
                    ));
                    spawn_button(
                        row,
                        StableSkinButton::Body {
                            ordinal: 0,
                            unlocked: true,
                            has_token: false,
                        },
                        if pt { "Padrão" } else { "Default" }.to_owned(),
                        view.style.skin == 0,
                        false,
                        &font,
                    );
                    for (def, opt) in &body_skins {
                        let name = def.name(pt);
                        let caption = if opt.unlocked {
                            name.to_owned()
                        } else if opt.has_token {
                            if pt {
                                format!("Desbloquear: {name}")
                            } else {
                                format!("Unlock: {name}")
                            }
                        } else if pt {
                            format!("{name} (bloqueada)")
                        } else {
                            format!("{name} (locked)")
                        };
                        spawn_button(
                            row,
                            StableSkinButton::Body {
                                ordinal: opt.definition,
                                unlocked: opt.unlocked,
                                has_token: opt.has_token,
                            },
                            caption,
                            view.style.skin == opt.definition,
                            !opt.unlocked && !opt.has_token,
                            &font,
                        );
                    }
                });
        }

        if !saddle_skins.is_empty() {
            strip
                .spawn(Node {
                    width: percent(100),
                    flex_wrap: FlexWrap::Wrap,
                    align_items: AlignItems::Center,
                    column_gap: px(6),
                    row_gap: px(6),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        Text::new(if pt { "Sela:" } else { "Saddle:" }),
                        i18n::ui_text_font(&font, 12.),
                        TextColor(TEXT_MUTED),
                    ));
                    spawn_button(
                        row,
                        StableSkinButton::Saddle {
                            ordinal: 0,
                            unlocked: true,
                            has_token: false,
                        },
                        if pt { "Padrão" } else { "Default" }.to_owned(),
                        view.style.saddle_skin == 0,
                        false,
                        &font,
                    );
                    for (def, opt) in &saddle_skins {
                        let name = def.name(pt);
                        let caption = if opt.unlocked {
                            name.to_owned()
                        } else if opt.has_token {
                            if pt {
                                format!("Desbloquear: {name}")
                            } else {
                                format!("Unlock: {name}")
                            }
                        } else if pt {
                            format!("{name} (bloqueada)")
                        } else {
                            format!("{name} (locked)")
                        };
                        spawn_button(
                            row,
                            StableSkinButton::Saddle {
                                ordinal: opt.definition,
                                unlocked: opt.unlocked,
                                has_token: opt.has_token,
                            },
                            caption,
                            view.style.saddle_skin == opt.definition,
                            !opt.unlocked && !opt.has_token,
                            &font,
                        );
                    }
                });
        }
    });
}
