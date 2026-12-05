//! Paint the private vault ledger with localized captions and full-profile equipment renders.

use super::{Page, VaultButton, VaultUi};
use crate::frontier_ui as theme;
use crate::game::{
    GameFrame,
    counter_kit::{dialog, dialog_body, header_node, trade_image, trade_image_rect},
    hud::selector::Choice,
    hunter_bag::{item_icon, item_title, tr},
    i18n::{self, Locale, UiFont},
    mount_profile::WEAPONS,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_protocol::{VaultAction, VaultResult, VaultView};

const GOLD: Color = theme::GOLD;
const FG: Color = theme::IVORY;
const INK: Color = theme::CARD;
const PAGE_ROWS: usize = 4;

struct Ui<'a, 'w, 's> {
    cmd: &'a mut Commands<'w, 's>,
    font: &'a UiFont,
    assets: &'a AssetServer,
    lang: Locale,
    order: usize,
}
impl Ui<'_, '_, '_> {
    fn label(&mut self, parent: Entity, text: impl Into<String>, size: f32, color: Color) {
        self.cmd.spawn((
            Text::new(text),
            i18n::ui_text_font(self.font, size),
            TextColor(color),
            ChildOf(parent),
        ));
    }
    fn line(&mut self, parent: Entity) -> Entity {
        self.cmd
            .spawn((
                Node {
                    width: percent(100),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id()
    }
    fn button(&mut self, parent: Entity, text: &str, action: VaultButton, selected: bool) {
        let entity = self
            .cmd
            .spawn((
                Node {
                    padding: UiRect::axes(px(12), px(6)),
                    border_radius: theme::small_radius(),
                    border: UiRect::all(px(1)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BorderColor::all(if selected { GOLD } else { theme::BORDER }),
                BackgroundColor(if selected { theme::SELECTED } else { INK }),
                action,
                Choice::Vault(self.order, action),
                RelativeCursorPosition::default(),
                ChildOf(parent),
            ))
            .id();
        self.order += 1;
        self.label(entity, text, 13., FG);
    }
    fn trade_image(&mut self, parent: Entity, path: &'static str, size: f32, inset: f32) {
        trade_image(self.cmd, parent, self.assets, path, size, inset);
    }
    fn item_copy(&mut self, parent: Entity) -> Entity {
        self.cmd
            .spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.,
                    min_width: px(0.),
                    row_gap: px(3.),
                    ..default()
                },
                ChildOf(parent),
            ))
            .id()
    }
    fn column(&mut self, parent: Entity) -> Entity {
        self.cmd
            .spawn((
                Node {
                    width: percent(49),
                    align_self: AlignSelf::Stretch,
                    flex_direction: FlexDirection::Column,
                    row_gap: px(6),
                    padding: UiRect::all(px(9)),
                    ..default()
                },
                BackgroundColor(INK),
                ChildOf(parent),
            ))
            .id()
    }
    fn weapons(&mut self, parent: Entity, v: &VaultView, withdraw: bool, enabled: bool) {
        if !v.weapons.is_empty() {
            return self.instances(parent, v, withdraw, enabled);
        }
        let mask = if withdraw {
            v.stored_weapons
        } else {
            v.carried_weapons
        };
        for w in WEAPONS.iter().filter(|w| mask & (1 << w.id) != 0) {
            let line = self.line(parent);
            trade_image_rect(
                self.cmd,
                line,
                self.assets,
                w.profile_path,
                Vec2::new(122., 50.),
                4.,
            );
            let copy = self.item_copy(line);
            self.label(copy, i18n::short_weapon_name(self.lang, w.id), 13., FG);
            if enabled && (!withdraw || v.carried_count < 2) {
                let (caption, action) = if withdraw {
                    (
                        tr(self.lang, "Retirar", "Take"),
                        VaultAction::WithdrawWeapon(w.id),
                    )
                } else {
                    (
                        tr(self.lang, "Guardar", "Store"),
                        VaultAction::DepositWeapon(w.id),
                    )
                };
                self.button(line, caption, VaultButton::Transfer(action), false);
            }
        }
        if mask == 0 {
            self.label(parent, tr(self.lang, "Nenhuma arma", "No weapons"), 13., FG);
        }
    }
    /// ECO04: each owned weapon is its own row, moved by its slot so the instance, its level
    /// and its wear travel with it; two weapons of one model stay two rows.
    fn instances(&mut self, parent: Entity, v: &VaultView, withdraw: bool, enabled: bool) {
        let place = if withdraw {
            tbg_world_protocol::WEAPON_IN_VAULT
        } else {
            tbg_world_protocol::WEAPON_IN_BAG
        };
        let mut shown = 0;
        for card in v.weapons.iter().filter(|c| c.place == place) {
            shown += 1;
            let line = self.line(parent);
            if let Some(w) = WEAPONS.get(usize::from(card.weapon_id)) {
                trade_image_rect(
                    self.cmd,
                    line,
                    self.assets,
                    w.profile_path,
                    Vec2::new(122., 50.),
                    4.,
                );
            }
            let name = i18n::short_weapon_name(self.lang, card.weapon_id);
            let title = if card.upgrade > 0 {
                format!("{name} +{}", card.upgrade)
            } else {
                name.to_owned()
            };
            let copy = self.item_copy(line);
            self.label(copy, title, 13., FG);
            let wear = if card.durability == 0 {
                tr(self.lang, "Quebrada", "Broken").to_owned()
            } else {
                format!("{}/{}", card.durability, card.max_durability)
            };
            self.label(copy, wear, 12., theme::SECONDARY);
            if enabled && (!withdraw || v.carried_count < 2) {
                let (caption, action) = if withdraw {
                    (
                        tr(self.lang, "Retirar", "Take"),
                        VaultAction::WithdrawItem(card.slot),
                    )
                } else {
                    (
                        tr(self.lang, "Guardar", "Store"),
                        VaultAction::DepositItem(card.slot),
                    )
                };
                self.button(line, caption, VaultButton::Transfer(action), false);
            }
        }
        if shown == 0 {
            self.label(parent, tr(self.lang, "Nenhuma arma", "No weapons"), 13., FG);
        }
    }
    fn items(&mut self, parent: Entity, v: &VaultView, withdraw: bool, page: usize, enabled: bool) {
        let rows = if withdraw { &v.storage } else { &v.bag };
        for row in rows.iter().skip(page * PAGE_ROWS).take(PAGE_ROWS) {
            let line = self.line(parent);
            self.trade_image(line, item_icon(&row.item_id), 44., 3.);
            let copy = self.item_copy(line);
            self.label(
                copy,
                format!("{} ×{}", item_title(self.lang, &row.item_id), row.quantity),
                12.,
                FG,
            );
            if enabled {
                let (caption, action) = if withdraw {
                    (
                        tr(self.lang, "Retirar", "Take"),
                        VaultAction::WithdrawItem(row.slot),
                    )
                } else {
                    (
                        tr(self.lang, "Guardar", "Store"),
                        VaultAction::DepositItem(row.slot),
                    )
                };
                self.button(line, caption, VaultButton::Transfer(action), false);
            }
        }
        if rows.is_empty() {
            self.label(parent, tr(self.lang, "Nenhum item", "No items"), 13., FG);
        }
    }
    fn coins(&mut self, parent: Entity, v: &VaultView, withdraw: bool, state: &VaultUi) {
        let balance = if withdraw { v.stored_coins } else { v.wallet };
        // ADR-0036: Tupi Coins in the Explorer Bank (withdraw) or the wallet (deposit).
        self.label(parent, format!("{balance} TC"), 22., GOLD);
        self.label(
            parent,
            if withdraw {
                tr(self.lang, "Tupi Coins no banco", "Tupi Coins in the bank")
            } else {
                tr(
                    self.lang,
                    "Tupi Coins na carteira",
                    "Tupi Coins in your wallet",
                )
            },
            12.,
            FG,
        );
        let line = self.line(parent);
        self.button(
            line,
            tr(self.lang, "Usar saldo", "Use balance"),
            VaultButton::All(withdraw),
            false,
        );
        if let Ok(n) = state.amount.parse::<u64>()
            && n > 0
            && n <= balance
            && state.pending.is_none()
        {
            let (caption, action) = if withdraw {
                (
                    tr(self.lang, "Retirar", "Withdraw"),
                    VaultAction::WithdrawCoins(n),
                )
            } else {
                (
                    tr(self.lang, "Depositar", "Deposit"),
                    VaultAction::DepositCoins(n),
                )
            };
            self.button(line, caption, VaultButton::Transfer(action), false);
        }
    }
}

pub(super) fn paint(
    cmd: &mut Commands,
    root: Entity,
    state: &VaultUi,
    frame: &GameFrame,
    l: Locale,
    font: &UiFont,
    assets: &AssetServer,
) {
    cmd.entity(root).despawn_related::<Children>();
    if !state.in_range {
        return;
    }
    let mut ui = Ui {
        cmd,
        font,
        assets,
        lang: l,
        order: 0,
    };
    if !state.open {
        return;
    }
    let panel = dialog(ui.cmd, root, 780., 0.);
    let heading = ui
        .cmd
        .spawn((
            header_node(),
            BorderColor::all(theme::BORDER),
            ChildOf(panel),
        ))
        .id();
    ui.cmd.spawn((
        Text::new(tr(l, "Banco dos Exploradores", "Explorer Bank")),
        TextFont::from_font_size(theme::TITLE_SIZE).with_font(theme::title_font(ui.assets)),
        TextColor(FG),
        ChildOf(heading),
    ));
    ui.button(
        heading,
        tr(l, "Fechar [G]", "Close [G]"),
        VaultButton::Toggle,
        false,
    );
    let panel = dialog_body(ui.cmd, root, panel);
    let nav = ui.line(panel);
    for (page, pt, en) in [
        (Page::Weapons, "Armas", "Weapons"),
        (Page::Items, "Itens", "Items"),
        (Page::Coins, "Tupi Coins", "Tupi Coins"),
    ] {
        ui.button(
            nav,
            tr(l, pt, en),
            VaultButton::Page(page),
            state.page == page,
        );
    }
    if state.pending.is_none() {
        ui.button(
            nav,
            tr(l, "Atualizar", "Refresh"),
            VaultButton::Refresh,
            false,
        );
    }
    let Some(v) = frame.vault.as_ref() else {
        ui.label(
            panel,
            tr(l, "Aguardando o banco…", "Waiting for the vault…"),
            15.,
            FG,
        );
        return;
    };
    if state.page == Page::Coins {
        ui.label(
            panel,
            format!(
                "{}   {} TC",
                tr(l, "Digite o valor", "Type an amount"),
                if state.amount.is_empty() {
                    "0"
                } else {
                    &state.amount
                }
            ),
            15.,
            FG,
        );
    }
    let cols = ui.line(panel);
    let pages = v.bag.len().max(v.storage.len()).div_ceil(PAGE_ROWS).max(1);
    let page = state.offset.min(pages - 1);
    for withdraw in [false, true] {
        let col = ui.column(cols);
        let title = if withdraw {
            tr(l, "NO BAÚ", "IN THE VAULT").to_owned()
        } else if state.page == Page::Weapons {
            format!("{}  {}/2", tr(l, "COM VOCÊ", "CARRIED"), v.carried_count)
        } else {
            tr(l, "COM VOCÊ", "CARRIED").to_owned()
        };
        ui.label(col, title, 14., GOLD);
        match state.page {
            Page::Weapons => ui.weapons(col, v, withdraw, state.pending.is_none()),
            Page::Items => ui.items(col, v, withdraw, page, state.pending.is_none()),
            Page::Coins => ui.coins(col, v, withdraw, state),
        }
    }
    if state.page == Page::Items && pages > 1 {
        let nav = ui.line(panel);
        if page > 0 {
            ui.button(nav, "‹", VaultButton::Prev, false);
        }
        ui.label(nav, format!("{} / {pages}", page + 1), 13., FG);
        if page + 1 < pages {
            ui.button(nav, "›", VaultButton::Next, false);
        }
    }
    let status = if state.pending.is_some() {
        tr(l, "Aguardando confirmação…", "Waiting for confirmation…")
    } else {
        match v.result {
            VaultResult::Ready if state.page == Page::Weapons && v.carried_count == 2 => tr(
                l,
                "Guarde uma arma para retirar outra.",
                "Store a weapon to take another.",
            ),
            VaultResult::Ready => "",
            VaultResult::Applied => tr(l, "Transferência confirmada.", "Transfer confirmed."),
            VaultResult::Stale => tr(
                l,
                "O saldo mudou. Confira os valores antes de repetir.",
                "The balance changed. Review it before retrying.",
            ),
            VaultResult::Rejected => tr(
                l,
                "Transferência recusada. Confira saldo, espaço e posição.",
                "Transfer declined. Check balance, space and location.",
            ),
        }
    };
    if !status.is_empty() {
        ui.label(panel, status, 13., FG);
    }
}
