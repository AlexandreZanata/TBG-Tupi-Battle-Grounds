//! Dirty-gated Clan & Bilateral Alliances modal (`[U]` or Raul at Salão dos Clãs, `ADR-0057`).

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_protocol::{
    CLAN_ROLE_LEADER, CLAN_ROLE_MEMBER, CLAN_ROLE_OFFICER, ClanResult, ClanView,
};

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
pub(super) struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        Root,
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
}

#[derive(Clone, PartialEq)]
pub(super) struct Painted {
    open: bool,
    view: Option<Arc<ClanView>>,
    version: u64,
    locale: Locale,
}

fn role_label(role: u8, pt: bool) -> &'static str {
    match (role, pt) {
        (CLAN_ROLE_LEADER, true) => "Líder",
        (CLAN_ROLE_LEADER, false) => "Leader",
        (CLAN_ROLE_OFFICER, true) => "Oficial",
        (CLAN_ROLE_OFFICER, false) => "Officer",
        (CLAN_ROLE_MEMBER, true) => "Membro",
        (CLAN_ROLE_MEMBER, false) => "Member",
        (_, true) => "Recruta",
        (_, false) => "Recruit",
    }
}

fn result_line(res: ClanResult, pt: bool) -> Option<(&'static str, Color)> {
    match res {
        ClanResult::Ready => None,
        ClanResult::Applied => Some((
            if pt {
                "Alteração do clã aplicada."
            } else {
                "Clan update applied."
            },
            theme::SUCCESS,
        )),
        ClanResult::AlreadyInClan => Some((
            if pt {
                "Você já pertence a um clã."
            } else {
                "Already in a clan."
            },
            theme::DANGER,
        )),
        ClanResult::NotInClan => Some((
            if pt {
                "Você não pertence a um clã."
            } else {
                "Not in a clan."
            },
            MUTED,
        )),
        ClanResult::PermissionDenied => Some((
            if pt {
                "Permissão insuficiente para este cargo."
            } else {
                "Insufficient clan rank."
            },
            theme::DANGER,
        )),
        ClanResult::NameTaken => Some((
            if pt {
                "Nome de clã já está em uso."
            } else {
                "Clan name already taken."
            },
            theme::DANGER,
        )),
        ClanResult::TagTaken => Some((
            if pt {
                "TAG já está em uso."
            } else {
                "Clan tag already taken."
            },
            theme::DANGER,
        )),
        ClanResult::TargetNotFound => Some((
            if pt {
                "Alvo não encontrado."
            } else {
                "Target not found."
            },
            theme::DANGER,
        )),
        ClanResult::TargetAlreadyInClan => Some((
            if pt {
                "Este explorador já possui clã."
            } else {
                "Target is already in a clan."
            },
            theme::DANGER,
        )),
        ClanResult::ClanFull => Some((
            if pt { "Clã lotado." } else { "Clan is full." },
            theme::DANGER,
        )),
        ClanResult::InvalidInput | ClanResult::NotAtHall | ClanResult::Unavailable => Some((
            if pt {
                "Ação indisponível ou entrada inválida."
            } else {
                "Action unavailable or invalid input."
            },
            theme::DANGER,
        )),
    }
}

fn text_box(
    ui: &mut counter_kit::Ui<'_, '_, '_>,
    parent: Entity,
    field: TextField,
    placeholder: &str,
    value: &str,
    focused: bool,
) {
    let caption = if value.is_empty() && !focused {
        placeholder.to_owned()
    } else if focused {
        format!("{value}_")
    } else {
        value.to_owned()
    };
    ui.button(
        parent,
        &caption,
        Some(LawlessAction::FocusField(field)),
        focused,
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    state: Res<LawlessUiState>,
    settings: Res<SettingsState>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    root: Single<Entity, With<Root>>,
    mut last: Local<Option<Painted>>,
) {
    let open = frame.status == ClientStatus::Active && state.modal == Some(LawlessModal::Clan);
    let next = Painted {
        open,
        view: open.then(|| frame.clan.clone()).flatten(),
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
    let pt = l == Locale::PtBr;
    let mut ui = ui_kit(&mut commands, &font, &assets, l);

    let panel = counter_kit::dialog(ui.cmd, *root, 760., 0.);
    let top = ui.header(panel);
    ui.title(
        top,
        tr(
            l,
            "Salão dos Clãs & Alianças [U]",
            "Clan Hall & Alliances [U]",
        ),
    );
    let right = ui.row(top, 8.);
    ui.button(
        right,
        tr(l, "Atualizar", "Refresh"),
        Some(LawlessAction::RefreshClan),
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
            tr(l, "Carregando registro do clã…", "Loading clan ledger…"),
            14.,
            MUTED,
        );
        return;
    };

    if let Some((msg, col)) = result_line(view.result, pt) {
        ui.label(body, msg, 13.5, col);
    }

    // Pending invites (shown regardless of clan membership).
    if !view.invites.is_empty() {
        ui.label(
            body,
            tr(l, "Convites pendentes", "Pending Invites"),
            13.,
            GOLD,
        );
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
                format!(
                    "[{}] {} ({} {})",
                    inv.guild_tag,
                    inv.guild_name,
                    tr(l, "por", "by"),
                    inv.inviter_name
                ),
                13.5,
                PAPER,
            );
            let btns = ui.row(row, 6.);
            ui.button(
                btns,
                tr(l, "Aceitar", "Accept"),
                Some(LawlessAction::RespondClanInvite(inv.guild_id, true)),
                true,
            );
            ui.button(
                btns,
                tr(l, "Recusar", "Decline"),
                Some(LawlessAction::RespondClanInvite(inv.guild_id, false)),
                false,
            );
        }
    }

    let Some(clan) = &view.clan else {
        ui.label(
            body,
            tr(l, "Fundar Novo Clã", "Found a New Clan"),
            14.,
            GOLD,
        );
        let form = ui.row(body, 8.);
        text_box(
            &mut ui,
            form,
            TextField::ClanName,
            tr(l, "Nome do Clã (3-32)", "Clan Name (3-32)"),
            &state.clan_name_draft,
            state.text_field == Some(TextField::ClanName),
        );
        text_box(
            &mut ui,
            form,
            TextField::ClanTag,
            tr(l, "TAG (2-5)", "TAG (2-5)"),
            &state.clan_tag_draft,
            state.text_field == Some(TextField::ClanTag),
        );
        ui.button(
            form,
            tr(l, "Fundar Clã", "Create Clan"),
            Some(LawlessAction::CreateClan),
            true,
        );
        return;
    };

    // Clan header card.
    let head = ui.node(
        body,
        Node {
            width: percent(100),
            padding: UiRect::all(px(9)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        theme::SELECTED,
    );
    ui.label(
        head,
        format!(
            "[{}] {}  ·  {}: {}  ·  {} {}",
            clan.tag,
            clan.name,
            tr(l, "Seu cargo", "Your rank"),
            role_label(clan.self_role, pt),
            clan.members.len(),
            tr(l, "membros", "members")
        ),
        14.5,
        theme::GOLD_BRIGHT,
    );
    ui.button(
        head,
        tr(l, "Sair do Clã", "Leave Clan"),
        Some(LawlessAction::LeaveClan),
        false,
    );

    let can_manage = clan.self_role <= CLAN_ROLE_OFFICER;
    if can_manage {
        let inv_row = ui.row(body, 8.);
        text_box(
            &mut ui,
            inv_row,
            TextField::ClanInvite,
            tr(l, "Nome do explorador…", "Explorer name…"),
            &state.clan_invite_draft,
            state.text_field == Some(TextField::ClanInvite),
        );
        ui.button(
            inv_row,
            tr(l, "Convidar", "Invite"),
            Some(LawlessAction::SendClanInvite),
            true,
        );
        text_box(
            &mut ui,
            inv_row,
            TextField::AllianceTag,
            tr(l, "TAG aliada…", "Ally TAG…"),
            &state.alliance_tag_draft,
            state.text_field == Some(TextField::AllianceTag),
        );
        ui.button(
            inv_row,
            tr(l, "Propor Aliança", "Propose Ally"),
            Some(LawlessAction::ProposeAlliance),
            false,
        );
    }

    // Member roster.
    ui.label(body, tr(l, "Membros do Clã", "Clan Roster"), 13., GOLD);
    for m in &clan.members {
        let row = ui.node(
            body,
            Node {
                width: percent(100),
                padding: UiRect::axes(px(8), px(4)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            CARD,
        );
        let dot = if m.online { "●" } else { "○" };
        let col = if m.online { theme::SUCCESS } else { MUTED };
        ui.label(
            row,
            format!(
                "{dot} {}  ·  {}  ·  {}",
                m.name,
                role_label(m.role, pt),
                region_title(&catalog.0, m.region_id, l)
            ),
            13.,
            col,
        );
        if can_manage && m.role > clan.self_role {
            let btns = ui.row(row, 5.);
            if clan.self_role == CLAN_ROLE_LEADER && m.role != CLAN_ROLE_OFFICER {
                ui.button(
                    btns,
                    tr(l, "Oficial", "Officer"),
                    Some(LawlessAction::SetClanRole(
                        m.character_id,
                        CLAN_ROLE_OFFICER,
                    )),
                    false,
                );
            }
            if clan.self_role == CLAN_ROLE_LEADER {
                ui.button(
                    btns,
                    tr(l, "Liderança", "Transfer"),
                    Some(LawlessAction::TransferClanLeader(m.character_id)),
                    false,
                );
            }
            ui.button(
                btns,
                tr(l, "Expulsar", "Kick"),
                Some(LawlessAction::KickClanMember(m.character_id)),
                false,
            );
        }
    }

    // Bilateral alliances.
    ui.label(
        body,
        tr(l, "Alianças Bilaterais", "Bilateral Alliances"),
        13.,
        GOLD,
    );
    if clan.alliances.is_empty() {
        ui.label(
            body,
            tr(l, "Nenhuma aliança ativa.", "No active alliances."),
            12.5,
            MUTED,
        );
    } else {
        for a in &clan.alliances {
            let row = ui.node(
                body,
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(8), px(4)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                },
                CARD,
            );
            let status_txt = match (a.status, pt) {
                (3, true) => "ATIVA",
                (3, false) => "ACTIVE",
                (1, true) => "Proposta recebida",
                (1, false) => "Incoming proposal",
                (_, true) => "Aguardando resposta",
                (_, false) => "Awaiting reply",
            };
            ui.label(
                row,
                format!("[{}] {}  ·  {status_txt}", a.other_tag, a.other_name),
                13.,
                if a.status == 3 { theme::SUCCESS } else { GOLD },
            );
            if can_manage {
                let btns = ui.row(row, 5.);
                if a.status == 1 {
                    ui.button(
                        btns,
                        tr(l, "Aceitar", "Accept"),
                        Some(LawlessAction::RespondAlliance(a.other_guild_id, true)),
                        true,
                    );
                    ui.button(
                        btns,
                        tr(l, "Recusar", "Decline"),
                        Some(LawlessAction::RespondAlliance(a.other_guild_id, false)),
                        false,
                    );
                } else if a.status == 3 {
                    ui.button(
                        btns,
                        tr(l, "Romper", "Break"),
                        Some(LawlessAction::BreakAlliance(a.other_guild_id)),
                        false,
                    );
                }
            }
        }
    }

    // Activity log (last 6 events).
    if !clan.log.is_empty() {
        ui.label(
            body,
            tr(l, "Registro de Atividade", "Activity Log"),
            13.,
            GOLD,
        );
        for entry in clan.log.iter().take(6) {
            ui.label(
                body,
                format!("· {} — {} ({}s)", entry.actor, entry.detail, entry.age_s),
                12.,
                MUTED,
            );
        }
    }
}
