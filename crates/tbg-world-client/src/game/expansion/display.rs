//! Render bounded clan, commerce, calendar and boss projections in the shared HUD.

use bevy::{ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition};
use serde_json::Value;
use tbg_world_protocol::{ExpansionPanel, SeasonalView};

use super::{Panel, Session, data, forms};
use crate::game::{hud::theme, i18n::Locale, map::GameplayHud};

#[derive(Clone, Copy, Component)]
pub(in crate::game) enum Choice {
    Close,
    Clan,
    Commerce,
    Events,
    Boss,
    Read(&'static str),
    Previous,
    Next,
    Select,
    Clear,
    Retry,
    Workbench,
    Increase,
    Decrease,
    Trade,
    Claim,
    Change(&'static str),
}

#[derive(Component)]
pub(super) struct Root;
#[derive(Component)]
pub(super) struct Body;
#[derive(Component)]
pub(super) struct Toast;
#[derive(Component)]
pub(super) struct Caption(&'static str, &'static str);

const NAV: &[(Choice, &str, &str)] = &[
    (Choice::Clan, "Clãs", "Clans"),
    (Choice::Commerce, "Mercado", "Market"),
    (Choice::Events, "Eventos", "Events"),
    (Choice::Boss, "World Boss", "World Boss"),
    (Choice::Close, "Fechar", "Close"),
];
const ACTIONS: &[(Choice, &str, &str)] = &[
    (Choice::Read("view"), "Membros", "Members"),
    (Choice::Read("search"), "Pesquisar", "Search"),
    (Choice::Read("invites"), "Convites", "Invites"),
    (Choice::Read("requests"), "Solicitações", "Applications"),
    (Choice::Read("outgoing"), "Enviados", "Sent"),
    (Choice::Read("history"), "Histórico", "History"),
    (Choice::Previous, "Anterior", "Previous"),
    (Choice::Next, "Próximo", "Next"),
    (Choice::Select, "Selecionar", "Select"),
    (Choice::Clear, "Limpar campo", "Clear field"),
    (Choice::Retry, "Repetir operação", "Retry operation"),
    (Choice::Change("create"), "Criar clã", "Create clan"),
    (Choice::Change("apply"), "Solicitar entrada", "Apply"),
    (Choice::Change("accept"), "Aceitar", "Accept"),
    (Choice::Change("decline"), "Recusar", "Decline"),
    (Choice::Change("approve"), "Aprovar", "Approve"),
    (Choice::Change("reject"), "Rejeitar", "Reject"),
    (Choice::Change("revoke"), "Revogar", "Revoke"),
    (Choice::Change("invite"), "Convidar", "Invite"),
    (Choice::Change("remove"), "Expulsar", "Remove"),
    (Choice::Change("officer"), "Tornar oficial", "Make officer"),
    (Choice::Change("member"), "Tornar membro", "Make member"),
    (Choice::Change("recruit"), "Tornar recruta", "Make recruit"),
    (
        Choice::Change("transfer"),
        "Transferir liderança",
        "Transfer leadership",
    ),
    (
        Choice::Change("settings"),
        "Atualizar descrição",
        "Update description",
    ),
    (Choice::Change("leave"), "Sair do clã", "Leave clan"),
    (Choice::Change("dissolve"), "Dissolver clã", "Dissolve clan"),
    (Choice::Workbench, "Ver bancada", "Browse workbench"),
    (Choice::Decrease, "−", "−"),
    (Choice::Increase, "+", "+"),
    (Choice::Trade, "Confirmar troca", "Confirm exchange"),
    (Choice::Claim, "Recolher fabricação", "Collect crafting"),
];

pub(super) fn setup(commands: &mut Commands) {
    let panel = commands
        .spawn((
            Root,
            GameplayHud,
            GlobalZIndex(33),
            Node {
                position_type: PositionType::Absolute,
                top: px(55),
                left: px(28),
                width: px(462),
                max_width: percent(88),
                padding: UiRect::all(px(13)),
                row_gap: px(9),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::PANEL_BG),
            BorderColor::all(theme::PANEL_BORDER),
        ))
        .id();
    let navigation = commands.spawn((wrap(), ChildOf(panel))).id();
    for &(choice, pt, en) in NAV {
        button(commands, navigation, choice, pt, en);
    }
    commands.spawn((
        Body,
        Text::new(""),
        TextFont::from_font_size(14.),
        TextColor(theme::TEXT_IVORY),
        ChildOf(panel),
    ));
    let actions = commands.spawn((wrap(), ChildOf(panel))).id();
    for &(choice, pt, en) in ACTIONS {
        button(commands, actions, choice, pt, en);
    }
    commands.spawn((
        Toast,
        GameplayHud,
        GlobalZIndex(20),
        Text::new(""),
        TextFont::from_font_size(17.),
        TextColor(theme::TEXT_GOLD),
        BackgroundColor(theme::PANEL_BG),
        Node {
            display: Display::None,
            position_type: PositionType::Absolute,
            top: px(59),
            right: px(28),
            max_width: percent(35),
            padding: UiRect::axes(px(13), px(8)),
            border_radius: BorderRadius::all(px(5)),
            ..default()
        },
    ));
}

fn wrap() -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        column_gap: px(5),
        row_gap: px(4),
        ..default()
    }
}

fn button(
    commands: &mut Commands,
    parent: Entity,
    choice: Choice,
    pt: &'static str,
    en: &'static str,
) {
    commands
        .spawn((
            choice,
            RelativeCursorPosition::default(),
            ChildOf(parent),
            BackgroundColor(theme::CARD_BG),
            BorderColor::all(theme::PANEL_BORDER),
            Node {
                padding: UiRect::axes(px(8), px(4)),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(4)),
                ..default()
            },
        ))
        .with_children(|button| {
            button.spawn((
                Caption(pt, en),
                Text::new(en),
                TextFont::from_font_size(13.),
                TextColor(theme::TEXT_GOLD),
            ));
        });
}

#[derive(SystemParam)]
pub(in crate::game) struct Surface<'w, 's> {
    root: Query<'w, 's, &'static mut Node, (With<Root>, Without<Choice>, Without<Toast>)>,
    body: Query<'w, 's, &'static mut Text, (With<Body>, Without<Caption>, Without<Toast>)>,
    toast: Query<
        'w,
        's,
        (&'static mut Node, &'static mut Text),
        (
            With<Toast>,
            Without<Root>,
            Without<Choice>,
            Without<Body>,
            Without<Caption>,
        ),
    >,
    buttons: Query<'w, 's, (&'static Choice, &'static mut Node), (Without<Root>, Without<Toast>)>,
    labels: Query<'w, 's, (&'static Caption, &'static mut Text), (Without<Body>, Without<Toast>)>,
}

impl Surface<'_, '_> {
    pub(super) fn render(
        &mut self,
        panel: &Panel,
        session: &Session,
        locale: Locale,
        region: Option<&str>,
        events: &SeasonalView,
        boss: &Value,
        now: f64,
    ) {
        let pt = locale == Locale::PtBr;
        let toast = panel
            .toast
            .as_ref()
            .filter(|(_, expiry)| *expiry > now)
            .map(|(name, _)| name.clone());
        let badge = toast.or_else(|| {
            (panel.open.is_none() && boss["hp"].as_u64().unwrap_or(0) > 0).then(|| {
                format!(
                    "{}  •  {} / {} HP",
                    boss_name(boss, locale),
                    num(boss, "hp"),
                    num(boss, "max_hp")
                )
            })
        });
        if let Ok((mut node, mut text)) = self.toast.single_mut() {
            node.display = show(badge.is_some());
            set(&mut text, badge.unwrap_or_default());
        }
        if let Ok(mut node) = self.root.single_mut() {
            node.display = show(panel.open.is_some());
        }
        let Some(screen) = panel.open else {
            return;
        };
        let reply = data(session, screen);
        let mut body = match screen {
            ExpansionPanel::Clan => clan_text(&reply, panel, pt),
            ExpansionPanel::Commerce => trade_text(&reply, panel, pt),
            ExpansionPanel::Events => event_text(events, pt, region),
            ExpansionPanel::Boss => boss_text(boss, pt, locale),
            ExpansionPanel::ClanTags => String::new(),
        };
        if panel.delivery.is_some() {
            body.push_str(local(
                pt,
                "\nAguardando resposta do servidor…",
                "\nWaiting for the server…",
            ));
        } else if let Some(code) = panel.feedback {
            let feedback = match code {
                "pending" => local(
                    pt,
                    "Resultado pendente. Confira o saldo e o inventário.",
                    "Result unresolved. Check the balance and inventory.",
                ),
                "invalid" => local(
                    pt,
                    "Entrada longa demais ou inválida.",
                    "Input is too long or invalid.",
                ),
                _ => local(
                    pt,
                    "Operação rejeitada pelo servidor.",
                    "Server rejected the operation.",
                ),
            };
            body.push_str(&format!("\n{feedback}"));
        }
        if let Ok(mut text) = self.body.single_mut() {
            set(&mut text, body);
        }
        for (choice, mut node) in &mut self.buttons {
            let display = show(visible(*choice, screen, panel, &reply));
            if node.display != display {
                node.display = display;
            }
        }
        for (label, mut text) in &mut self.labels {
            let label = if pt { label.0 } else { label.1 };
            if text.0 != label {
                text.0 = label.to_owned();
            }
        }
    }
}

fn show(visible: bool) -> Display {
    if visible {
        Display::Flex
    } else {
        Display::None
    }
}

fn visible(choice: Choice, screen: ExpansionPanel, panel: &Panel, reply: &Value) -> bool {
    match choice {
        Choice::Retry => panel
            .unresolved
            .as_ref()
            .is_some_and(|(pending, _)| *pending == screen),
        Choice::Trade | Choice::Claim | Choice::Change(_) if panel.unresolved.is_some() => false,
        Choice::Close | Choice::Clan | Choice::Commerce | Choice::Events | Choice::Boss => true,
        Choice::Previous => {
            panel.page != 0 && matches!(screen, ExpansionPanel::Clan | ExpansionPanel::Commerce)
        }
        Choice::Next => match screen {
            ExpansionPanel::Clan => reply["more"] == true,
            ExpansionPanel::Commerce => u64::from(panel.page) + 1 < num(reply, "total"),
            _ => false,
        },
        Choice::Read(_) | Choice::Select | Choice::Clear | Choice::Change(_)
            if screen == ExpansionPanel::Clan =>
        {
            let role = word(&reply["clan"], "role");
            let officer = matches!(role, "leader" | "officer");
            match choice {
                Choice::Read("requests" | "outgoing") => officer,
                Choice::Read("history") => !role.is_empty(),
                Choice::Select => forms::count(reply, panel.mode) > 1,
                Choice::Change("create") => role.is_empty(),
                Choice::Change("apply") => {
                    role.is_empty() && panel.mode == "search" && forms::count(reply, panel.mode) > 0
                }
                Choice::Change("accept" | "decline") => {
                    panel.mode == "invites" && forms::count(reply, panel.mode) > 0
                }
                Choice::Change("approve" | "reject") => {
                    officer && panel.mode == "requests" && forms::count(reply, panel.mode) > 0
                }
                Choice::Change("revoke") => {
                    officer && panel.mode == "outgoing" && forms::count(reply, panel.mode) > 0
                }
                Choice::Change("remove" | "invite") => officer && panel.mode == "view",
                Choice::Change(
                    "settings" | "officer" | "member" | "recruit" | "transfer" | "dissolve",
                ) => role == "leader" && panel.mode == "view",
                Choice::Change("leave") => !role.is_empty() && role != "leader",
                _ => true,
            }
        }
        Choice::Increase | Choice::Decrease | Choice::Trade => {
            screen == ExpansionPanel::Commerce && reply["entry"].is_object()
        }
        Choice::Workbench => screen == ExpansionPanel::Commerce && reply["vendor"].is_object(),
        Choice::Claim => screen == ExpansionPanel::Commerce && reply["pending_job"].is_string(),
        _ => false,
    }
}

fn set(text: &mut Text, next: String) {
    if text.0 != next {
        text.0 = next;
    }
}

fn word<'a>(object: &'a Value, key: &str) -> &'a str {
    object[key].as_str().unwrap_or_default()
}
fn num(object: &Value, key: &str) -> u64 {
    object[key].as_u64().unwrap_or_default()
}
fn local<'a>(pt: bool, portuguese: &'a str, english: &'a str) -> &'a str {
    if pt { portuguese } else { english }
}

fn clan_text(reply: &Value, panel: &Panel, pt: bool) -> String {
    let clan = &reply["clan"];
    let mut text = if clan.is_null() {
        local(pt, "Você ainda está sem clã", "You have no clan yet").to_owned()
    } else {
        format!(
            "[{}] {}  •  {}  •  {} XP\n{}",
            word(clan, "tag"),
            word(clan, "name"),
            word(clan, "role"),
            num(clan, "experience"),
            word(clan, "description")
        )
    };
    if let Some(rows) = reply[forms::rows(panel.mode)].as_array() {
        for (index, row) in rows.iter().enumerate() {
            let mark = if index == panel.selected { "›" } else { " " };
            let label = match panel.mode {
                "history" => format!("{}  #{}", word(row, "action"), num(row, "actor")),
                "view" => format!(
                    "{}  #{}  ·  {}",
                    word(row, "name"),
                    num(row, "character"),
                    word(row, "role")
                ),
                _ => format!(
                    "[{}] {}  #{}",
                    word(row, "tag"),
                    word(row, "name"),
                    num(row, "character")
                ),
            };
            text.push_str(&format!("\n{mark} {label}"));
        }
    }
    text.push_str(&format!(
        "\n\n{}\n{}",
        local(
            pt,
            "Campo  ·  Nome | Sigla | Descrição, busca ou nº do personagem",
            "Field  ·  Name | Tag | Description, search or character number"
        ),
        if panel.text.is_empty() {
            "…"
        } else {
            panel.text.as_str()
        }
    ));
    let status = word(reply, "status");
    if !status.is_empty() && status != "ok" {
        text.push_str(&format!("\n{}", status_text(pt, status)));
    }
    text
}

fn trade_text(reply: &Value, panel: &Panel, pt: bool) -> String {
    let vendor = &reply["vendor"];
    let entry = &reply["entry"];
    if vendor.is_null() {
        let status = word(reply, "status");
        if !matches!(status, "" | "OutOfRange") {
            return format!("{} TC\n{}", num(reply, "balance"), status_text(pt, status));
        }
        return local(
            pt,
            "Aproxime-se de um comerciante no Explorer Outpost e reabra o mercado.",
            "Approach a vendor at Explorer Outpost and reopen the market.",
        )
        .to_owned();
    }
    let stock = entry["stock"]
        .as_u64()
        .map_or_else(|| "∞".into(), |n| n.to_string());
    let mut text = format!(
        "{}  •  {} TC\n{}  ·  {} {}  ·  Lv {}\n{} {}",
        word(vendor, "name"),
        num(reply, "balance"),
        word(entry, "name"),
        local(pt, "Estoque", "Stock"),
        stock,
        num(entry, "required_level"),
        local(pt, "Quantidade", "Quantity"),
        panel.quantity
    );
    for (label, key, coins) in [
        (local(pt, "Entrega", "Give"), "inputs", "coins_cost"),
        (local(pt, "Recebe", "Receive"), "outputs", "coins_payout"),
    ] {
        let amount = num(entry, coins);
        let mut resources = Vec::new();
        if amount > 0 {
            resources.push(format!(
                "{} TC",
                amount.saturating_mul(u64::from(panel.quantity))
            ));
        }
        if let Some(items) = entry[key].as_array() {
            resources.extend(items.iter().map(|item| {
                format!(
                    "{} × {} ({} {})",
                    num(item, "quantity").saturating_mul(u64::from(panel.quantity)),
                    word(item, "id"),
                    num(item, "owned"),
                    local(pt, "na bolsa", "owned")
                )
            }));
        }
        text.push_str(&format!("\n{label} · {}", resources.join(", ")));
    }
    text.push_str(&format!("\n{}", status_text(pt, word(reply, "status"))));
    text
}

fn event_text(view: &SeasonalView, pt: bool, region: Option<&str>) -> String {
    let mut text = region.map_or_else(String::new, |name| format!("{name}\n\n"));
    if let Some(event) = &view.active {
        text.push_str(&format!(
            "{}  •  {} s\n{}",
            event.name, event.seconds_to_end, event.description
        ));
        if let Some(boss) = &event.boss {
            text.push_str(&format!("\nWorld Boss  •  {}", boss.replace('_', " ")));
        }
    } else {
        text.push_str(local(
            pt,
            "Nenhum evento ativo nesta região.",
            "No active event in this region.",
        ));
    }
    if let Some(next) = &view.next {
        text.push_str(&format!(
            "\n\n{}  •  {}  •  {} s",
            local(pt, "Próximo", "Next"),
            next.name,
            next.seconds_to_start
        ));
    }
    text
}

pub(super) fn boss_name(boss: &Value, locale: Locale) -> String {
    let key = if locale == Locale::PtBr {
        "name_pt_br"
    } else {
        "name_en_us"
    };
    boss[key].as_str().unwrap_or("World Boss").to_owned()
}

fn boss_text(boss: &Value, pt: bool, locale: Locale) -> String {
    if boss.is_null() {
        return local(
            pt,
            "Nenhum World Boss nesta região.",
            "No World Boss in this region.",
        )
        .to_owned();
    }
    let phases = if pt {
        [
            "Preparação",
            "Combate",
            "Vulnerável",
            "Reagrupando",
            "Derrotado",
            "Encerrado",
        ]
    } else {
        [
            "Preparing",
            "Combat",
            "Vulnerable",
            "Regrouping",
            "Defeated",
            "Ended",
        ]
    };
    let phase = phases.get(num(boss, "phase") as usize).unwrap_or(&"");
    let damage = num(boss, "damage");
    let percent = damage as f64 * 100. / num(boss, "eligible_damage").max(1) as f64;
    let mut text = format!(
        "{}  ·  {phase}\n{} / {} HP  •  {} s\n{} {}  •  {} {} ({percent:.1}%)",
        boss_name(boss, locale),
        num(boss, "hp"),
        num(boss, "max_hp"),
        num(boss, "remaining_seconds"),
        local(pt, "Participantes", "Participants"),
        num(boss, "participants"),
        local(pt, "Seu dano", "Your damage"),
        damage
    );
    if let Some(coins) = boss["settled"][0].as_u64() {
        let rank = boss["settled"][1].as_u64().unwrap_or_default();
        text.push_str(&format!(
            "\n{} {coins} TC   •   #{rank}",
            local(pt, "Liquidado", "Settled")
        ));
    } else {
        text.push_str(&format!(
            "\n{} {} TC",
            local(pt, "Estimativa provisória", "Provisional estimate"),
            num(boss, "estimated_coins")
        ));
    }
    text
}

fn status_text(pt: bool, status: &str) -> &str {
    match status {
        "Applied" => local(pt, "Transação concluída.", "Exchange completed."),
        "InsufficientCoins" | "insufficient_funds" => local(
            pt,
            "Saldo de Tupi Coins insuficiente.",
            "Insufficient Tupi Coins.",
        ),
        "InsufficientItems" => local(pt, "Materiais insuficientes.", "Insufficient materials."),
        "SoldOut" => local(pt, "Estoque esgotado.", "Out of stock."),
        "OutOfRange" => local(
            pt,
            "Aproxime-se do comerciante.",
            "Move closer to the vendor.",
        ),
        "Unavailable" => local(pt, "Oferta indisponível.", "Offer unavailable."),
        "InventoryFull" => local(pt, "Bolsa cheia.", "Bag is full."),
        "Limit" => local(pt, "Limite de compra atingido.", "Trade limit reached."),
        "Level" => local(pt, "Nível insuficiente.", "Level requirement not met."),
        "Crafting" => local(pt, "Fabricação iniciada.", "Crafting started."),
        "CraftBusy" => local(
            pt,
            "Você já tem uma fabricação em andamento.",
            "A crafting job is already in progress.",
        ),
        "NotReady" => local(
            pt,
            "A fabricação ainda está em andamento.",
            "Crafting is still in progress.",
        ),
        "Stale" | "stale" => local(
            pt,
            "Dados atualizados. Confira e tente de novo.",
            "Details changed. Review and try again.",
        ),
        "forbidden" => local(
            pt,
            "Seu cargo não permite esta ação.",
            "Your role cannot perform this action.",
        ),
        "Conflict" | "conflict" => local(
            pt,
            "Conflito com outra operação.",
            "Conflict with another operation.",
        ),
        "Ready" => "",
        _ => status,
    }
}
