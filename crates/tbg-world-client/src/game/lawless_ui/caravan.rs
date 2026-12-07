//! Dirty-gated Caravan, Per-Mount Cargo & Regional Transport Contracts modal (`ADR-0057`).

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_protocol::{CaravanResult, CaravanView};

use super::{
    LawlessAction, LawlessModal, LawlessUiState, merchant_title, region_title, risk_label, ui_kit,
};
use crate::{
    frontier_ui as theme,
    game::{
        ClientStatus, GameCatalog, GameFrame,
        counter_kit::{self, CARD, GOLD, MUTED, PAPER},
        hunter_bag::{item_icon, item_title, tr},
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
    view: Option<Arc<CaravanView>>,
    inv_len: usize,
    locale: Locale,
}

fn result_line(res: CaravanResult, pt: bool) -> Option<(&'static str, Color)> {
    match res {
        CaravanResult::Ready => None,
        CaravanResult::Applied => Some((
            if pt {
                "Operação de caravana confirmada."
            } else {
                "Caravan action confirmed."
            },
            theme::SUCCESS,
        )),
        CaravanResult::InCombat => Some((
            if pt {
                "Bloqueado em combate! Aguarde sair da marca de combate."
            } else {
                "Blocked during combat tag!"
            },
            theme::DANGER,
        )),
        CaravanResult::OverCapacity => Some((
            if pt {
                "Capacidade de carga da montaria excedida."
            } else {
                "Mount cargo capacity exceeded."
            },
            theme::DANGER,
        )),
        CaravanResult::InsufficientItems => Some((
            if pt {
                "Recursos insuficientes na mochila."
            } else {
                "Insufficient resources in bag."
            },
            theme::DANGER,
        )),
        CaravanResult::AlreadyHasContract => Some((
            if pt {
                "Você já possui um contrato de transporte ativo."
            } else {
                "You already have an active transport contract."
            },
            theme::GOLD_BRIGHT,
        )),
        CaravanResult::OutOfRange => Some((
            if pt {
                "Vá até o comerciante de destino na região correta."
            } else {
                "Travel to the destination merchant in the target region."
            },
            theme::DANGER,
        )),
        CaravanResult::NotEnoughTreasury => Some((
            if pt {
                "Tesouraria do comerciante sem saldo suficiente."
            } else {
                "Merchant treasury lacks sufficient coins."
            },
            theme::DANGER,
        )),
        CaravanResult::NoActiveMount => Some((
            if pt {
                "Nenhuma montaria ativa selecionada."
            } else {
                "No active mount selected."
            },
            MUTED,
        )),
        CaravanResult::Expired => Some((
            if pt {
                "Contrato expirado."
            } else {
                "Contract expired."
            },
            MUTED,
        )),
        CaravanResult::Stale => Some((
            if pt {
                "Visão desatualizada — atualize."
            } else {
                "Stale view — refresh."
            },
            MUTED,
        )),
        CaravanResult::Unavailable => Some((
            if pt {
                "Caravanas indisponíveis no momento."
            } else {
                "Caravans unavailable."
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
    settings: Res<SettingsState>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    root: Single<Entity, With<Root>>,
    mut last: Local<Option<Painted>>,
) {
    let open = frame.status == ClientStatus::Active && state.modal == Some(LawlessModal::Caravan);
    let inv_len = if open {
        frame.inventory.as_ref().map_or(0, |i| i.stacks.len())
    } else {
        0
    };
    let next = Painted {
        open,
        view: open.then(|| frame.caravan.clone()).flatten(),
        inv_len,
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

    let panel = counter_kit::dialog(ui.cmd, *root, 740., 0.);
    let top = ui.header(panel);
    ui.title(
        top,
        tr(
            l,
            "Caravanas & Carga da Montaria [L]",
            "Caravans & Mount Cargo [L]",
        ),
    );
    let right = ui.row(top, 8.);
    ui.button(
        right,
        tr(l, "Atualizar", "Refresh"),
        Some(LawlessAction::RefreshCaravan),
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
            tr(
                l,
                "Consultando montaria e rotas regionais…",
                "Loading mount cargo and regional routes…",
            ),
            14.,
            MUTED,
        );
        return;
    };

    let tier_name = match (view.cargo_tier, pt) {
        (0, true) => "Vazia",
        (0, false) => "Empty",
        (1, true) => "Carga Leve",
        (1, false) => "Light Cargo",
        (2, true) => "Carga Média",
        (2, false) => "Medium Cargo",
        (_, true) => "Carga Pesada (visível)",
        (_, false) => "Heavy Cargo (visible)",
    };
    let summary = ui.node(
        body,
        Node {
            width: percent(100),
            padding: UiRect::all(px(9)),
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            ..default()
        },
        CARD,
    );
    ui.label(
        summary,
        format!(
            "{}: {}  ·  {}/{}  ·  {}",
            tr(l, "Montaria", "Mount"),
            view.mount_family,
            view.cargo_used,
            view.cargo_capacity,
            tier_name
        ),
        14.,
        GOLD,
    );
    if view.in_combat {
        ui.label(
            summary,
            tr(l, "EM COMBATE · Carga travada", "IN COMBAT · Cargo locked"),
            12.5,
            theme::DANGER,
        );
    }

    if let Some((msg, col)) = result_line(view.result, pt) {
        ui.label(body, msg, 13.5, col);
    }

    // Active transport contract.
    if let Some(c) = &view.active_contract {
        let card = ui.node(
            body,
            Node {
                width: percent(100),
                padding: UiRect::all(px(9)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            theme::SELECTED,
        );
        let info = ui.col(card, 3., Val::Auto);
        ui.label(
            info,
            format!(
                "{}: {} -> {}",
                tr(l, "Contrato Ativo", "Active Contract"),
                merchant_title(&c.origin_merchant, pt),
                merchant_title(&c.destination_merchant, pt)
            ),
            14.,
            theme::GOLD_BRIGHT,
        );
        ui.label(
            info,
            format!(
                "{}× {}  ·  {}: {} ({}s)  ·  +{} {}",
                c.qty,
                item_title(l, &c.item_id),
                tr(l, "Destino", "Destination"),
                region_title(&catalog.0, c.destination_region, l),
                c.expires_in_s,
                c.reward_coins,
                tr(l, "Moedas Tupi (tesouraria)", "Tupi Coins (treasury)")
            ),
            12.5,
            PAPER,
        );
        let btns = ui.row(card, 6.);
        ui.button(
            btns,
            tr(l, "Entregar", "Deliver"),
            (!view.in_combat).then_some(LawlessAction::DeliverContract(c.contract_id)),
            true,
        );
        ui.button(
            btns,
            tr(l, "Cancelar", "Cancel"),
            Some(LawlessAction::CancelContract(c.contract_id)),
            false,
        );
    }

    // Loaded mount cargo stacks.
    ui.label(
        body,
        tr(
            l,
            "Carga na Montaria (saqueável em PvP fora da Cidade)",
            "Mount Cargo (lootable in frontier PvP)",
        ),
        13.,
        GOLD,
    );
    if view.cargo.is_empty() {
        ui.label(
            body,
            tr(l, "Nenhuma carga carregada.", "No cargo loaded."),
            13.,
            MUTED,
        );
    } else {
        for s in &view.cargo {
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
            let left = ui.row(row, 8.);
            ui.trade_image(left, item_icon(&s.item_id), 28., 2.);
            let suffix = if s.contract_locked {
                tr(l, " [Contrato]", " [Contract]")
            } else {
                ""
            };
            ui.label(
                left,
                format!("{}× {}{}", s.qty, item_title(l, &s.item_id), suffix),
                13.5,
                PAPER,
            );
            let can_unload = !view.in_combat && !s.contract_locked;
            ui.button(
                row,
                tr(l, "Descarregar", "Unload"),
                can_unload.then(|| LawlessAction::UnloadCargo(s.item_id.clone(), s.qty)),
                false,
            );
        }
    }

    // Eligible bag resources to load onto the mount (never weapons, attire, or saddles).
    if let Some(inv) = frame.inventory.as_ref() {
        let loadable: Vec<_> = inv
            .stacks
            .iter()
            .filter(|item| {
                item.quantity > 0
                    && !item.item_id.starts_with("weapon_")
                    && !item.item_id.starts_with("arco_")
                    && !item.item_id.starts_with("besta_")
                    && !item.item_id.starts_with("bacamarte_")
                    && !item.item_id.starts_with("mosquete_")
                    && !item.item_id.starts_with("carabina_")
                    && !item.item_id.starts_with("pistola_")
                    && !item.item_id.starts_with("wear_")
                    && !item.item_id.contains("saddle")
                    && !item.item_id.contains("barding")
            })
            .take(6)
            .collect();
        if !loadable.is_empty() {
            ui.label(
                body,
                tr(l, "Carregar da Mochila", "Load from Bag"),
                13.,
                GOLD,
            );
            for item in loadable {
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
                let left = ui.row(row, 8.);
                ui.trade_image(left, item_icon(&item.item_id), 28., 2.);
                ui.label(
                    left,
                    format!("{}× {}", item.quantity, item_title(l, &item.item_id)),
                    13.,
                    PAPER,
                );
                let qty = item.quantity.min(5);
                let free = view.cargo_capacity.saturating_sub(view.cargo_used);
                ui.button(
                    row,
                    &format!("+{} {}", qty, tr(l, "Carregar", "Load")),
                    (!view.in_combat && free > 0 && qty > 0)
                        .then(|| LawlessAction::LoadCargo(item.item_id.clone(), qty.min(free))),
                    false,
                );
            }
        }
    }

    // Regional transport contract offers.
    if view.active_contract.is_none() && !view.offers.is_empty() {
        ui.label(
            body,
            tr(
                l,
                "Contratos Regionais de Transporte (pagos pela tesouraria do comerciante)",
                "Regional Transport Contracts (merchant treasury funded)",
            ),
            13.,
            GOLD,
        );
        for offer in &view.offers {
            let row = ui.node(
                body,
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(8), px(6)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                CARD,
            );
            let info = ui.col(row, 2., Val::Auto);
            let (r_lbl, r_col) = risk_label(offer.risk_tier, pt);
            ui.label(
                info,
                format!(
                    "[{}] {} -> {}",
                    r_lbl,
                    merchant_title(&offer.origin_merchant, pt),
                    merchant_title(&offer.destination_merchant, pt)
                ),
                13.5,
                r_col,
            );
            ui.label(
                info,
                format!(
                    "{}× {}  ·  {} -> {}  ·  +{} {}  ·  {}s",
                    offer.qty,
                    item_title(l, &offer.item_id),
                    region_title(&catalog.0, offer.origin_region, l),
                    region_title(&catalog.0, offer.destination_region, l),
                    offer.reward_coins,
                    tr(l, "MT", "TC"),
                    offer.duration_s
                ),
                12.,
                PAPER,
            );
            ui.button(
                row,
                tr(l, "Aceitar", "Accept"),
                (!view.in_combat).then_some(LawlessAction::AcceptContract(offer.offer_index)),
                true,
            );
        }
    }
}
