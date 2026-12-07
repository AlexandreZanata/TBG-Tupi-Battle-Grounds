//! Active world event HUD tracker, interruptible channel bar, wild `[G]` prompt, and Events modal.

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_protocol::{WorldEventKind, WorldEventResult, WorldEventsView};

use super::{
    LawlessAction, LawlessModal, LawlessUiState, NearbyTarget, nearest_interactable, region_title,
    risk_label, ui_kit,
};
use crate::{
    frontier_ui as theme,
    game::{
        ClientStatus, GameCatalog, GameFrame,
        counter_kit::{self, CARD, GOLD, INK, MUTED, PAPER},
        hunter_bag::tr,
        i18n::{Locale, UiFont},
        map::GameplayHud,
        settings::SettingsState,
    },
};

#[derive(Component)]
pub(super) struct TrackerRoot;

#[derive(Component)]
pub(super) struct PromptRoot;

#[derive(Component)]
pub(super) struct ModalRoot;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        TrackerRoot,
        crate::game::hud::viewport::HudDock::TopRight,
        bevy::ui::RelativeCursorPosition::default(),
        GameplayHud,
        GlobalZIndex(26),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            top: px(306),
            right: px(16),
            width: px(212),
            flex_direction: FlexDirection::Column,
            row_gap: px(5),
            ..default()
        },
    ));
    commands.spawn((
        PromptRoot,
        GameplayHud,
        GlobalZIndex(36),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            bottom: vh(22.),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
    commands.spawn((
        ModalRoot,
        GameplayHud,
        GlobalZIndex(42),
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
    modal_open: bool,
    view: Option<Arc<WorldEventsView>>,
    nearby: Option<NearbyTarget>,
    city_near: bool,
    locale: Locale,
    active: bool,
}

fn event_name(kind: WorldEventKind, pt: bool) -> &'static str {
    match (kind, pt) {
        (WorldEventKind::AncestralTreasure, true) => "Tesouro Ancestral",
        (WorldEventKind::AncestralTreasure, false) => "Ancestral Treasure",
        (WorldEventKind::AncestralVein, true) => "Veio Ancestral",
        (WorldEventKind::AncestralVein, false) => "Ancestral Vein",
    }
}

fn result_caption(res: WorldEventResult, pt: bool) -> Option<(&'static str, Color)> {
    match res {
        WorldEventResult::Ready => None,
        WorldEventResult::ChannelStarted => Some((
            if pt {
                "Canalizando objetivo… não sofra dano!"
            } else {
                "Channeling objective… avoid damage!"
            },
            theme::GOLD_BRIGHT,
        )),
        WorldEventResult::Collected => Some((
            if pt {
                "Recursos colhidos do Veio Ancestral!"
            } else {
                "Harvested resources from Ancestral Vein!"
            },
            theme::SUCCESS,
        )),
        WorldEventResult::Claimed => Some((
            if pt {
                "Tesouro Ancestral conquistado!"
            } else {
                "Ancestral Treasure claimed!"
            },
            theme::SUCCESS,
        )),
        WorldEventResult::Interrupted => Some((
            if pt {
                "Canalização interrompida!"
            } else {
                "Channeling interrupted!"
            },
            theme::DANGER,
        )),
        WorldEventResult::OutOfRange => Some((
            if pt {
                "Aproxime-se do objetivo para interagir."
            } else {
                "Move closer to interact."
            },
            theme::DANGER,
        )),
        WorldEventResult::AlreadyClaimed => Some((
            if pt {
                "Este tesouro já foi reivindicado."
            } else {
                "Already claimed by another explorer."
            },
            theme::DANGER,
        )),
        WorldEventResult::Depleted => Some((
            if pt {
                "Veio esgotado."
            } else {
                "Vein depleted."
            },
            MUTED,
        )),
        WorldEventResult::Expired => Some((
            if pt {
                "Evento encerrado."
            } else {
                "Event ended."
            },
            MUTED,
        )),
        WorldEventResult::Unavailable => Some((
            if pt {
                "Eventos mundiais indisponíveis."
            } else {
                "World events unavailable."
            },
            MUTED,
        )),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    mut commands: Commands,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    state: Res<LawlessUiState>,
    city: Res<crate::game::city::ServiceContext>,
    settings: Res<SettingsState>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    window: Single<&Window, With<bevy::window::PrimaryWindow>>,
    mut tracker_root: Single<(Entity, &mut Node), With<TrackerRoot>>,
    prompt_root: Single<Entity, With<PromptRoot>>,
    modal_root: Single<Entity, With<ModalRoot>>,
    mut last: Local<Option<Painted>>,
) {
    let radar_h = 282.0 * crate::game::hud::viewport::scale(&window);
    let desired_top = px(14.0 + radar_h + 8.0);
    if tracker_root.1.top != desired_top {
        tracker_root.1.top = desired_top;
    }
    let active = frame.status == ClientStatus::Active;
    let nearby = if active && state.modal.is_none() && city.near.is_none() {
        nearest_interactable(&frame)
    } else {
        None
    };
    let next = Painted {
        modal_open: state.modal == Some(LawlessModal::Events),
        view: frame.world_events.clone(),
        nearby,
        city_near: city.near.is_some(),
        locale: settings.active_locale(),
        active,
    };
    if last.as_ref() == Some(&next) {
        return;
    }
    *last = Some(next.clone());

    commands
        .entity(tracker_root.0)
        .despawn_related::<Children>();
    commands.entity(*prompt_root).despawn_related::<Children>();
    commands.entity(*modal_root).despawn_related::<Children>();
    if !active {
        return;
    }

    let l = next.locale;
    let pt = l == Locale::PtBr;
    let mut ui = ui_kit(&mut commands, &font, &assets, l);

    // 1. Compact top-right Active Event Tracker + channeling progress bar.
    if let Some(view) = next.view.as_deref() {
        let live: Vec<_> = view
            .events
            .iter()
            .filter(|e| matches!(e.state, 1 | 2))
            .take(2)
            .collect();
        if !live.is_empty() || view.channeling_occurrence != 0 {
            let box_id = ui.node(
                tracker_root.0,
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
            let head = ui.row(box_id, 4.);
            ui.label(head, format!("EVENTOS [{}]", live.len()), 11.0, GOLD);
            ui.button(
                head,
                "[N]",
                Some(LawlessAction::OpenModal(LawlessModal::Events)),
                false,
            );

            if view.channeling_occurrence != 0 {
                let sec = (view.channel_remaining_ms as f32) * 0.001;
                let ch = ui.node(
                    box_id,
                    Node {
                        width: percent(100),
                        padding: UiRect::axes(px(7), px(4)),
                        border: UiRect::all(px(1)),
                        justify_content: JustifyContent::SpaceBetween,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    theme::SELECTED,
                );
                ui.label(
                    ch,
                    format!("{} {:.1}s", tr(l, "Canalizando", "Channeling"), sec),
                    12.,
                    theme::GOLD_BRIGHT,
                );
                ui.button(ch, "X", Some(LawlessAction::CancelEvent), false);
            }

            for ev in live {
                let (r_lbl, r_col) = risk_label(ev.risk_tier, pt);
                let row = ui.node(
                    box_id,
                    Node {
                        width: percent(100),
                        padding: UiRect::axes(px(6), px(4)),
                        flex_direction: FlexDirection::Column,
                        row_gap: px(2),
                        ..default()
                    },
                    CARD,
                );
                ui.label(
                    row,
                    format!("{} · [{}]", event_name(ev.kind, pt), r_lbl),
                    12.,
                    r_col,
                );
                let reg = region_title(&catalog.0, ev.region_id, l);
                ui.label(
                    row,
                    format!(
                        "{reg} · {}/{} · {}s",
                        ev.remaining_stock, ev.max_stock, ev.ends_in_s
                    ),
                    11.,
                    MUTED,
                );
            }
        }
    }

    // 2. Wild `[G]` interaction prompt for nearest Physical PvP Loot Bag or Active World Event.
    if let Some(near) = next.nearby {
        let bar = ui.node(
            *prompt_root,
            Node {
                padding: UiRect::axes(px(14), px(7)),
                column_gap: px(12),
                border: UiRect::all(px(1)),
                align_items: AlignItems::Center,
                ..default()
            },
            INK,
        );
        match near {
            NearbyTarget::LootBag(loot_id, risk, count) => {
                let (r_lbl, r_col) = risk_label(risk, pt);
                ui.label(
                    bar,
                    format!(
                        "[G] {} [{r_lbl}] ({count} itens)",
                        tr(l, "Abrir Bolsa de Saque PvP", "Open PvP Loot Bag")
                    ),
                    13.5,
                    r_col,
                );
                ui.button(
                    bar,
                    tr(l, "Saquear", "Loot"),
                    Some(LawlessAction::InspectLootBag(loot_id)),
                    true,
                );
            }
            NearbyTarget::WorldEvent(occ, kind) => {
                ui.label(
                    bar,
                    format!("[G] {}", event_name(kind, pt)),
                    13.5,
                    theme::GOLD_BRIGHT,
                );
                ui.button(
                    bar,
                    tr(l, "Disputar", "Claim"),
                    Some(LawlessAction::InteractEvent(occ)),
                    true,
                );
            }
        }
    }

    // 3. Full World Events Modal (only built when open!).
    if !next.modal_open {
        return;
    }
    let panel = counter_kit::dialog(ui.cmd, *modal_root, 700., 0.);
    let top = ui.header(panel);
    ui.title(
        top,
        tr(l, "Eventos Mundiais Disputáveis", "Disputable World Events"),
    );
    let controls = ui.row(top, 8.);
    ui.button(
        controls,
        tr(l, "Atualizar", "Refresh"),
        Some(LawlessAction::RefreshEvents),
        false,
    );
    ui.button(
        controls,
        tr(l, "Fechar [Esc]", "Close [Esc]"),
        Some(LawlessAction::CloseModal),
        false,
    );

    let body = counter_kit::dialog_body(ui.cmd, *modal_root, panel);
    let Some(view) = next.view.as_deref() else {
        ui.label(
            body,
            tr(l, "Carregando eventos mundiais…", "Loading world events…"),
            14.,
            MUTED,
        );
        return;
    };

    if let Some((msg, col)) = result_caption(view.result, pt) {
        ui.label(body, msg, 13.5, col);
    }
    if !view.reward_summary.is_empty() {
        ui.label(body, &view.reward_summary, 13.5, theme::SUCCESS);
    }
    if view.events.is_empty() {
        ui.label(
            body,
            tr(
                l,
                "Nenhum evento ativo no momento. Novos eventos surgem periodicamente na Fronteira e nas Terras Sem Lei.",
                "No active events right now. New events appear periodically in the Frontier and Lawless Lands.",
            ),
            14.,
            MUTED,
        );
        return;
    }

    let local_rid = frame.region_id.map_or(0, |r| r.get() as u16);
    for ev in &view.events {
        let card = ui.node(
            body,
            Node {
                width: percent(100),
                padding: UiRect::all(px(10)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                column_gap: px(10),
                border: UiRect::all(px(1)),
                ..default()
            },
            CARD,
        );
        let info = ui.col(card, 3., Val::Auto);
        let (r_lbl, r_col) = risk_label(ev.risk_tier, pt);
        let state_lbl = match (ev.state, pt) {
            (1, true) => "Anunciado",
            (1, false) => "Announced",
            (2, true) => "ATIVO",
            (2, false) => "ACTIVE",
            (_, true) => "Encerrado",
            (_, false) => "Ended",
        };
        ui.label(
            info,
            format!(
                "{}  ·  [{}]  ·  {}",
                event_name(ev.kind, pt),
                r_lbl,
                state_lbl
            ),
            15.,
            r_col,
        );
        let reg = region_title(&catalog.0, ev.region_id, l);
        ui.label(
            info,
            format!(
                "{reg} ({:.0}m, {:.0}m)  ·  {}: {}/{}  ·  {}s  ·  {} {}",
                ev.x_cm as f32 * 0.01,
                ev.z_cm as f32 * 0.01,
                tr(l, "Estoque", "Stock"),
                ev.remaining_stock,
                ev.max_stock,
                ev.ends_in_s,
                ev.reward_coins,
                tr(l, "Moedas Tupi (orçamento)", "Tupi Coins (budget)")
            ),
            12.5,
            PAPER,
        );
        if ev.state == 2 && ev.region_id == local_rid {
            ui.button(
                card,
                tr(l, "Interagir", "Interact"),
                Some(LawlessAction::InteractEvent(ev.occurrence_id)),
                true,
            );
        }
    }
}
