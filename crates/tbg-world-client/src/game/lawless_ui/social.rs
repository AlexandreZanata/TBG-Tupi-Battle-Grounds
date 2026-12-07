//! Dirty-gated Expedition Party HUD/modal (`[P]`) and bottom-left Scoped Chat dock (`ADR-0057`).

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_protocol::{ChatChannel, ChatStatus, PartyResult, PartyView};

use super::{LawlessAction, LawlessModal, LawlessUiState, TextField, region_title, ui_kit};
use crate::{
    frontier_ui as theme,
    game::{
        ClientStatus, GameCatalog, GameFrame,
        counter_kit::{self, CARD, GOLD, MUTED, PAPER},
        hunter_bag::tr,
        i18n::{Locale, UiFont},
        map::GameplayHud,
        settings::SettingsState,
    },
};

#[derive(Component)]
pub(super) struct PartyHudRoot;

#[derive(Component)]
pub(super) struct PartyModalRoot;

#[derive(Component)]
pub(super) struct ChatDockRoot;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        PartyHudRoot,
        crate::game::hud::viewport::HudDock::TopLeft,
        bevy::ui::RelativeCursorPosition::default(),
        GameplayHud,
        GlobalZIndex(25),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            top: px(286),
            left: px(16),
            width: px(235),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
    ));
    commands.spawn((
        PartyModalRoot,
        GameplayHud,
        GlobalZIndex(43),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
    commands.spawn((
        ChatDockRoot,
        crate::game::hud::viewport::HudDock::BottomRight,
        bevy::ui::RelativeCursorPosition::default(),
        GameplayHud,
        GlobalZIndex(28),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            right: px(16),
            width: px(326),
            flex_direction: FlexDirection::Column,
            row_gap: px(4),
            ..default()
        },
    ));
}

#[derive(Clone, PartialEq)]
pub(super) struct PartyHudPainted {
    active: bool,
    view: Option<Arc<PartyView>>,
    locale: Locale,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_party_hud(
    mut commands: Commands,
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    look: Res<crate::game::camera_mode::Look>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    mut root: Single<(Entity, &mut Node), With<PartyHudRoot>>,
    mut last: Local<Option<PartyHudPainted>>,
) {
    let scale = crate::game::hud::viewport::scale(&window);
    let crest_h = if look.first { 154.0 } else { 222.0 };
    let desired_top = px(14.0 + crest_h * scale + 8.0);
    if root.1.top != desired_top {
        root.1.top = desired_top;
    }
    let active = frame.status == ClientStatus::Active;
    let next = PartyHudPainted {
        active,
        view: active.then(|| frame.party.clone()).flatten(),
        locale: settings.active_locale(),
    };
    if last.as_ref() == Some(&next) {
        return;
    }
    *last = Some(next.clone());

    commands.entity(root.0).despawn_related::<Children>();
    let Some(view) = next.view.as_deref() else {
        return;
    };
    if view.members.is_empty() && view.invites.is_empty() {
        return;
    }
    let l = next.locale;
    let mut ui = ui_kit(&mut commands, &font, &assets, l);
    let box_id = ui.node(
        root.0,
        Node {
            width: percent(100),
            padding: UiRect::all(px(7)),
            row_gap: px(4),
            border: UiRect::all(px(1.2)),
            border_radius: theme::small_radius(),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        theme::SURFACE,
    );
    let head = ui.row(box_id, 6.);
    ui.label(head, tr(l, "GRUPO [P]", "PARTY [P]"), 11.5, GOLD);
    ui.button(
        head,
        tr(l, "Gerir", "Manage"),
        Some(LawlessAction::OpenModal(LawlessModal::Party)),
        false,
    );
    for m in &view.members {
        let crown = if m.leader {
            tr(l, "[Líder] ", "[Leader] ")
        } else {
            ""
        };
        ui.label(
            box_id,
            format!("{crown}{} ({}%)", m.name, m.hp_pct),
            12.,
            if m.online { theme::SUCCESS } else { MUTED },
        );
    }
    if !view.invites.is_empty() {
        ui.label(
            box_id,
            format!(
                "{} {}",
                view.invites.len(),
                tr(l, "convite(s) pendente(s)", "pending invite(s)")
            ),
            11.5,
            theme::GOLD_BRIGHT,
        );
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct PartyModalPainted {
    open: bool,
    view: Option<Arc<PartyView>>,
    version: u64,
    locale: Locale,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_party_modal(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    state: Res<LawlessUiState>,
    settings: Res<SettingsState>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    root: Single<Entity, With<PartyModalRoot>>,
    mut last: Local<Option<PartyModalPainted>>,
) {
    let open = frame.status == ClientStatus::Active && state.modal == Some(LawlessModal::Party);
    let next = PartyModalPainted {
        open,
        view: open.then(|| frame.party.clone()).flatten(),
        version: if open { state.version } else { 0 },
        locale: settings.active_locale(),
    };
    if last.as_ref() == Some(&next) {
        return;
    }
    *last = Some(next.clone());

    commands.entity(*root).despawn_related::<Children>();
    if !next.open {
        return;
    }

    let l = next.locale;
    let mut ui = ui_kit(&mut commands, &font, &assets, l);
    let panel = counter_kit::dialog(ui.cmd, *root, 600., 0.);
    let top = ui.header(panel);
    ui.title(top, tr(l, "Grupo de Expedição [P]", "Expedition Party [P]"));
    let right = ui.row(top, 8.);
    ui.button(
        right,
        tr(l, "Atualizar", "Refresh"),
        Some(LawlessAction::RefreshParty),
        false,
    );
    ui.button(
        right,
        tr(l, "Fechar [Esc]", "Close [Esc]"),
        Some(LawlessAction::CloseModal),
        false,
    );

    let body = counter_kit::dialog_body(ui.cmd, *root, panel);
    let Some(view) = next.view.as_deref() else {
        ui.label(
            body,
            tr(l, "Carregando grupo…", "Loading party…"),
            14.,
            MUTED,
        );
        return;
    };

    if view.result != PartyResult::Ready && view.result != PartyResult::Applied {
        ui.label(body, format!("{:?}", view.result), 13., theme::DANGER);
    }

    if !view.invites.is_empty() {
        ui.label(body, tr(l, "Convites de Grupo", "Party Invites"), 13., GOLD);
        for inv in &view.invites {
            let row = ui.node(
                body,
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(8), px(5)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                CARD,
            );
            ui.label(
                row,
                format!("{} ({}s)", inv.inviter_name, inv.expires_in_s),
                13.5,
                PAPER,
            );
            let btns = ui.row(row, 6.);
            ui.button(
                btns,
                tr(l, "Aceitar", "Accept"),
                Some(LawlessAction::RespondPartyInvite(inv.party_id, true)),
                true,
            );
            ui.button(
                btns,
                tr(l, "Recusar", "Decline"),
                Some(LawlessAction::RespondPartyInvite(inv.party_id, false)),
                false,
            );
        }
    }

    let inv_row = ui.row(body, 8.);
    if view.party_id == 0 {
        ui.button(
            inv_row,
            tr(l, "Criar Grupo", "Create Party"),
            Some(LawlessAction::CreateParty),
            true,
        );
    } else {
        ui.button(
            inv_row,
            tr(l, "Sair do Grupo", "Leave Party"),
            Some(LawlessAction::LeaveParty),
            false,
        );
    }
    let focused = state.text_field == Some(TextField::PartyInvite);
    let caption = if state.party_invite_draft.is_empty() && !focused {
        tr(l, "Convidar explorador…", "Invite explorer…").to_owned()
    } else if focused {
        format!("{}_", state.party_invite_draft)
    } else {
        state.party_invite_draft.clone()
    };
    ui.button(
        inv_row,
        &caption,
        Some(LawlessAction::FocusField(TextField::PartyInvite)),
        focused,
    );
    ui.button(
        inv_row,
        tr(l, "Convidar", "Invite"),
        Some(LawlessAction::SendPartyInvite),
        true,
    );

    for m in &view.members {
        let row = ui.node(
            body,
            Node {
                width: percent(100),
                padding: UiRect::axes(px(8), px(5)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            CARD,
        );
        let crown = if m.leader {
            tr(l, "[Líder] ", "[Leader] ")
        } else {
            ""
        };
        ui.label(
            row,
            format!(
                "{crown}{}  ·  {}% HP  ·  {}",
                m.name,
                m.hp_pct,
                region_title(&catalog.0, m.region_id, l)
            ),
            13.5,
            if m.online { theme::SUCCESS } else { MUTED },
        );
        if view.self_leader && !m.leader {
            ui.button(
                row,
                tr(l, "Remover", "Kick"),
                Some(LawlessAction::KickPartyMember(m.character_id)),
                false,
            );
        }
    }
}

#[derive(Clone, PartialEq)]
pub(super) struct ChatPainted {
    active: bool,
    chat_seq: u64,
    version: u64,
    locale: Locale,
    first_person: bool,
}

fn channel_meta(ch: ChatChannel, pt: bool) -> (&'static str, Color) {
    match (ch, pt) {
        (ChatChannel::Local, _) => ("Local", PAPER),
        (ChatChannel::Clan, true) => ("Clã", theme::GOLD_BRIGHT),
        (ChatChannel::Clan, false) => ("Clan", theme::GOLD_BRIGHT),
        (ChatChannel::Party, true) => ("Grupo", theme::SUCCESS),
        (ChatChannel::Party, false) => ("Party", theme::SUCCESS),
        (ChatChannel::System, true) => ("Sistema", theme::DANGER),
        (ChatChannel::System, false) => ("System", theme::DANGER),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint_chat_dock(
    mut commands: Commands,
    frame: Res<GameFrame>,
    state: Res<LawlessUiState>,
    settings: Res<SettingsState>,
    look: Res<crate::game::camera_mode::Look>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    mut root: Single<(Entity, &mut Node), With<ChatDockRoot>>,
    mut last: Local<Option<ChatPainted>>,
) {
    let scale = crate::game::hud::viewport::scale(&window);
    let desired_bottom = if look.first {
        px(12. + 84. * scale + 6.)
    } else {
        px(12.)
    };
    let desired_w = px(if look.first { 236. } else { 376. });
    if root.1.bottom != desired_bottom {
        root.1.bottom = desired_bottom;
    }
    if root.1.width != desired_w {
        root.1.width = desired_w;
    }

    let active = frame.status == ClientStatus::Active;
    let next = ChatPainted {
        active,
        chat_seq: frame.chat_seq,
        version: state.version,
        locale: settings.active_locale(),
        first_person: look.first,
    };
    if last.as_ref() == Some(&next) {
        return;
    }
    *last = Some(next.clone());

    commands.entity(root.0).despawn_related::<Children>();
    if !active {
        return;
    }

    let l = next.locale;
    let pt = l == Locale::PtBr;
    let mut ui = ui_kit(&mut commands, &font, &assets, l);

    let dock = ui.node(
        root.0,
        Node {
            width: percent(100),
            padding: UiRect::axes(px(8), px(6)),
            row_gap: px(4),
            border: UiRect::all(px(1.3)),
            border_radius: BorderRadius::all(px(9)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        theme::SURFACE,
    );

    // Channel tabs + quick Lawless modal pills.
    let tabs = ui.node(
        dock,
        Node {
            width: percent(100),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            column_gap: px(4),
            row_gap: px(3),
            ..default()
        },
        Color::NONE,
    );
    for ch in [ChatChannel::Local, ChatChannel::Clan, ChatChannel::Party] {
        let (lbl, _) = channel_meta(ch, pt);
        ui.button(
            tabs,
            lbl,
            Some(LawlessAction::SelectChatChannel(ch)),
            state.chat_channel == ch,
        );
    }
    if !next.first_person {
        ui.button(
            tabs,
            "[L]",
            Some(LawlessAction::OpenModal(LawlessModal::Caravan)),
            state.modal == Some(LawlessModal::Caravan),
        );
        ui.button(
            tabs,
            "[U]",
            Some(LawlessAction::OpenModal(LawlessModal::Clan)),
            state.modal == Some(LawlessModal::Clan),
        );
        ui.button(
            tabs,
            "[N]",
            Some(LawlessAction::OpenModal(LawlessModal::Events)),
            state.modal == Some(LawlessModal::Events),
        );
    }

    // Last 4 messages (only shown when messages exist so dock stays compact at rest).
    let start = frame.chat_log.len().saturating_sub(4);
    let mut last_peer: Option<(u64, ChatChannel, String)> = None;
    for msg in &frame.chat_log[start..] {
        let (ch_lbl, col) = channel_meta(msg.channel, pt);
        let line = match msg.status {
            ChatStatus::Delivered => {
                if msg.sender_character_id != 0 {
                    last_peer = Some((msg.sender_character_id, msg.channel, msg.text.clone()));
                }
                let tag = if msg.clan_tag.is_empty() {
                    String::new()
                } else {
                    format!("[{}] ", msg.clan_tag)
                };
                format!("[{ch_lbl}] {tag}{}: {}", msg.sender_name, msg.text)
            }
            ChatStatus::RateLimited => tr(
                l,
                "Chat limitado — aguarde alguns segundos.",
                "Chat rate-limited — wait a moment.",
            )
            .to_owned(),
            ChatStatus::Muted => tr(
                l,
                "Sua conta está silenciada no chat.",
                "Your account is muted.",
            )
            .to_owned(),
            ChatStatus::NoChannel => tr(
                l,
                "Você não está neste canal.",
                "You are not in that channel.",
            )
            .to_owned(),
            ChatStatus::BlockedUpdated => {
                tr(l, "Lista de bloqueio atualizada.", "Block list updated.").to_owned()
            }
            ChatStatus::Reported => tr(l, "Denúncia registrada.", "Report recorded.").to_owned(),
            ChatStatus::InvalidText => tr(l, "Mensagem inválida.", "Invalid message.").to_owned(),
        };
        ui.label(dock, line, 12., col);
    }

    // Input line + optional quick Block/Report for the latest peer speaker.
    let bar = ui.row(dock, 5.);
    let focused = state.text_field == Some(TextField::Chat);
    let (ch_lbl, _) = channel_meta(state.chat_channel, pt);
    let prompt = if state.chat_draft.is_empty() && !focused {
        format!("[Enter] {ch_lbl}…")
    } else if focused {
        format!("[{ch_lbl}] {}_", state.chat_draft)
    } else {
        format!("[{ch_lbl}] {}", state.chat_draft)
    };
    ui.button(
        bar,
        &prompt,
        Some(LawlessAction::FocusField(TextField::Chat)),
        focused,
    );
    if focused {
        ui.button(
            bar,
            tr(l, "Enviar", "Send"),
            Some(LawlessAction::SendChat),
            true,
        );
    } else if let Some((peer_id, ch, excerpt)) = last_peer {
        ui.button(
            bar,
            tr(l, "Bloquear", "Block"),
            Some(LawlessAction::BlockPeer(peer_id)),
            false,
        );
        ui.button(
            bar,
            tr(l, "Denunciar", "Report"),
            Some(LawlessAction::ReportPeer(peer_id, ch, excerpt)),
            false,
        );
    }
    if next.first_person {
        let pills = ui.row(dock, 4.);
        for (lbl, m) in [
            ("[L]", LawlessModal::Caravan),
            ("[U]", LawlessModal::Clan),
            ("[N]", LawlessModal::Events),
        ] {
            ui.button(
                pills,
                lbl,
                Some(LawlessAction::OpenModal(m)),
                state.modal == Some(m),
            );
        }
    }
}
