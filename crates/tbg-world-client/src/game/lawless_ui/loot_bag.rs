//! Dirty-gated Physical PvP Loot Bag inspection & atomic looting modal (`ADR-0057`).

use std::sync::Arc;

use bevy::prelude::*;
use tbg_world_protocol::{LootBagDetail, LootBagResult};

use super::{LawlessAction, LawlessModal, LawlessUiState, risk_label, ui_kit};
use crate::{
    frontier_ui as theme,
    game::{
        ClientStatus, GameFrame,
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
        GlobalZIndex(44),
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
    loot_id: Option<u64>,
    detail: Option<Arc<LootBagDetail>>,
    locale: Locale,
}

fn status_line(res: LootBagResult, pt: bool) -> Option<(&'static str, Color)> {
    match res {
        LootBagResult::Ready => None,
        LootBagResult::Taken => Some((
            if pt {
                "Itens saqueados com sucesso!"
            } else {
                "Loot taken successfully!"
            },
            theme::SUCCESS,
        )),
        LootBagResult::Empty => Some((
            if pt {
                "Bolsa esvaziada."
            } else {
                "Loot bag is now empty."
            },
            MUTED,
        )),
        LootBagResult::ProtectedPriority => Some((
            if pt {
                "Bloqueado: prioridade temporária do vencedor."
            } else {
                "Locked: winner priority active."
            },
            theme::GOLD_BRIGHT,
        )),
        LootBagResult::OutOfRange => Some((
            if pt {
                "Aproxime-se da bolsa para saquear."
            } else {
                "Move closer to loot."
            },
            theme::DANGER,
        )),
        LootBagResult::InventoryFull => Some((
            if pt {
                "Mochila cheia."
            } else {
                "Inventory full."
            },
            theme::DANGER,
        )),
        LootBagResult::Expired => Some((
            if pt {
                "Esta bolsa expirou."
            } else {
                "This loot bag expired."
            },
            MUTED,
        )),
        LootBagResult::NotFound | LootBagResult::Unavailable => Some((
            if pt {
                "Bolsa não encontrada."
            } else {
                "Loot bag unavailable."
            },
            MUTED,
        )),
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn paint(
    mut commands: Commands,
    frame: Res<GameFrame>,
    state: Res<LawlessUiState>,
    settings: Res<SettingsState>,
    font: Res<UiFont>,
    assets: Res<AssetServer>,
    root: Single<Entity, With<Root>>,
    mut last: Local<Option<Painted>>,
) {
    let loot_id = if frame.status == ClientStatus::Active
        && let Some(LawlessModal::LootBag(id)) = state.modal
    {
        Some(id)
    } else {
        None
    };
    let next = Painted {
        loot_id,
        detail: loot_id.and_then(|_| frame.loot_bag_detail.clone()),
        locale: settings.active_locale(),
    };
    if last.as_ref() == Some(&next) {
        return;
    }
    *last = Some(next.clone());

    commands.entity(*root).despawn_related::<Children>();
    let Some(bag_id) = next.loot_id else {
        return;
    };

    let l = next.locale;
    let pt = l == Locale::PtBr;
    let mut ui = ui_kit(&mut commands, &font, &assets, l);

    let panel = counter_kit::dialog(ui.cmd, *root, 620., 0.);
    let top = ui.header(panel);
    ui.title(top, tr(l, "Bolsa de Saque PvP", "PvP Loot Bag"));
    let right = ui.row(top, 8.);
    ui.button(
        right,
        tr(l, "Atualizar", "Refresh"),
        Some(LawlessAction::InspectLootBag(bag_id)),
        false,
    );
    ui.button(
        right,
        tr(l, "Fechar [Esc]", "Close [Esc]"),
        Some(LawlessAction::CloseModal),
        false,
    );

    let body = counter_kit::dialog_body(ui.cmd, *root, panel);
    let Some(detail) = next.detail.as_deref().filter(|d| d.loot_id == bag_id) else {
        ui.label(
            body,
            tr(
                l,
                "Inspecionando bolsa no mundo…",
                "Inspecting world loot bag…",
            ),
            14.,
            MUTED,
        );
        return;
    };

    let (r_lbl, r_col) = risk_label(detail.risk_tier, pt);
    let access = if detail.open_to_all {
        tr(
            l,
            "Saque livre (aberto a todos)",
            "Open free-for-all looting",
        )
    } else if detail.can_take {
        tr(l, "Sua prioridade de vencedor", "Your winner priority")
    } else {
        tr(l, "Prioridade do vencedor ativa", "Winner priority locked")
    };
    ui.label(
        body,
        format!(
            "{}: {}  ·  [{}]  ·  {} ({}s)  ·  Expira: {}s",
            tr(l, "Espólio de", "Spoils of"),
            detail.victim_name,
            r_lbl,
            access,
            detail.priority_s,
            detail.expires_in_s
        ),
        13.5,
        r_col,
    );

    if let Some((msg, col)) = status_line(detail.result, pt) {
        ui.label(body, msg, 13.5, col);
    }

    if detail.goods.is_empty() && detail.instances.is_empty() {
        ui.label(
            body,
            tr(
                l,
                "Nenhum item restante nesta bolsa.",
                "No items left in this bag.",
            ),
            14.,
            MUTED,
        );
        return;
    }

    if detail.can_take {
        let actions = ui.row(body, 8.);
        ui.button(
            actions,
            tr(l, "Pegar Tudo", "Take All"),
            Some(LawlessAction::TakeAllLoot(bag_id)),
            true,
        );
    }

    if !detail.goods.is_empty() {
        ui.label(
            body,
            tr(l, "Recursos saqueáveis", "Lootable resources"),
            13.,
            GOLD,
        );
        for g in &detail.goods {
            let row = ui.node(
                body,
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(8), px(5)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                CARD,
            );
            let left = ui.row(row, 8.);
            ui.trade_image(left, item_icon(&g.item_id), 32., 2.);
            ui.label(
                left,
                format!("{}× {}", g.qty, item_title(l, &g.item_id)),
                14.,
                PAPER,
            );
            ui.button(
                row,
                tr(l, "Pegar", "Take"),
                detail
                    .can_take
                    .then(|| LawlessAction::TakeLootGood(bag_id, g.item_id.clone())),
                false,
            );
        }
    }

    if !detail.instances.is_empty() {
        ui.label(
            body,
            tr(
                l,
                "Equipamento comum (Zona Vermelha)",
                "Common equipment (Red Zone)",
            ),
            13.,
            theme::DANGER,
        );
        for inst in &detail.instances {
            let row = ui.node(
                body,
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(8), px(5)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                CARD,
            );
            let left = ui.row(row, 8.);
            ui.trade_image(left, item_icon(&inst.item_id), 32., 2.);
            ui.label(
                left,
                format!(
                    "{} (+{}) · {}/{}",
                    inst.name, inst.upgrade_level, inst.durability, inst.max_durability
                ),
                14.,
                PAPER,
            );
            ui.button(
                row,
                tr(l, "Pegar", "Take"),
                detail
                    .can_take
                    .then(|| LawlessAction::TakeLootInstance(bag_id, inst.instance_id)),
                false,
            );
        }
    }
}
