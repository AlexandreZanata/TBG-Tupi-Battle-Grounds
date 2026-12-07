//! Explorer City Cartographer counter panel (`ADR-0064`, `F3`, `F8`): shows each world
//! region's walked exploration percentage and survey chart status at `explorer_lodge` (Joana),
//! letting explorers purchase regional charts with Resources (`wood` + `plant_fiber`) or Tupi
//! Coins (`TC`). Nodes spawn only while open and despawn on close.

use std::sync::Arc;

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_core::RegionId;
use tbg_world_protocol::{ChartPayment, DiscoveryAction, DiscoveryResult, DiscoveryView};

use crate::game::{
    GameCatalog, GameFrame, Link, Session, city,
    counter_kit::{BAD, CARD, GOOD, MUTED, PAPER, Ui},
    hunter_bag::{self, tr},
    i18n::{self, Locale},
    send,
    settings::SettingsState,
};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum ChartButton {
    Buy {
        region_id: u16,
        payment: ChartPayment,
    },
    Refresh,
}

#[derive(Clone, PartialEq)]
struct Shown {
    view: Option<Arc<DiscoveryView>>,
    locale: Locale,
    wallet: Option<u64>,
}

#[derive(Resource, Default)]
pub(in crate::game) struct DiscoveryUi {
    pub open: bool,
    asked: bool,
    shown: Option<Shown>,
}

#[derive(Component)]
struct Root;

pub(super) struct DiscoveryUiPlugin;

impl Plugin for DiscoveryUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DiscoveryUi>()
            .add_systems(Startup, setup)
            .add_systems(Update, update);
    }
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
        GlobalZIndex(34),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    ));
}

#[derive(bevy::ecs::system::SystemParam)]
struct Controls<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    city: Res<'w, city::ServiceContext>,
    settings: Res<'w, SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static ChartButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

impl Controls<'_, '_> {
    fn pressed(&self) -> Option<ChartButton> {
        if !self.window.focused || !self.mouse.just_pressed(MouseButton::Left) {
            return None;
        }
        self.targets
            .iter()
            .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
            .map(|(button, ..)| *button)
    }
}

fn result_line(l: Locale, result: DiscoveryResult) -> Option<(&'static str, bool)> {
    Some(match result {
        DiscoveryResult::Ready => return None,
        DiscoveryResult::Applied => (
            tr(
                l,
                "Carta adquirida! Terreno, estradas e marcos revelados no mapa.",
                "Chart purchased! Terrain, roads and landmarks revealed on your map.",
            ),
            true,
        ),
        DiscoveryResult::AlreadyOwned => (
            tr(
                l,
                "Você já possui esta carta.",
                "You already own this chart.",
            ),
            false,
        ),
        DiscoveryResult::InsufficientFunds => (
            tr(
                l,
                "Tupi Coins insuficientes para esta carta.",
                "Not enough Tupi Coins for this chart.",
            ),
            false,
        ),
        DiscoveryResult::MissingItems => (
            tr(
                l,
                "Recursos insuficientes na bolsa (Madeira / Fibra vegetal).",
                "Not enough resources in your bag (Wood / Plant fiber).",
            ),
            false,
        ),
        DiscoveryResult::Stale | DiscoveryResult::Conflict => (
            tr(
                l,
                "O registro mudou. Atualize e tente de novo.",
                "Records changed. Refresh and try again.",
            ),
            false,
        ),
        DiscoveryResult::Unavailable | DiscoveryResult::InvalidRegion => (
            tr(
                l,
                "Aproxime-se do balcão da Cartógrafa na Cidade dos Exploradores.",
                "Step up to the Cartographer counter in Explorer City.",
            ),
            false,
        ),
    })
}

fn explored_pct(view: &DiscoveryView, region_id: u16) -> u8 {
    let Some(r) = view.regions.iter().find(|r| r.region_id == region_id) else {
        return 0;
    };
    let total = usize::from(r.cols) * usize::from(r.rows);
    if total == 0 {
        return 0;
    }
    let ones: usize = r.visited_bits.iter().map(|b| b.count_ones() as usize).sum();
    ((ones.min(total) * 100) / total) as u8
}

#[allow(clippy::too_many_arguments)]
fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<DiscoveryUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let open = ui.city.handler(&game) == city::Handler::Charts;
    if open != state.open {
        state.open = open;
        state.asked = false;
    }
    if state.open {
        ui.bag.open = false;
        let action = if !state.asked {
            state.asked = true;
            Some((0u64, DiscoveryAction::Inspect))
        } else {
            match ui.pressed() {
                Some(ChartButton::Refresh) => Some((0, DiscoveryAction::Inspect)),
                Some(ChartButton::Buy { region_id, payment }) => {
                    let rev = frame.discovery.as_deref().map_or(1, |v| v.revision);
                    Some((rev, DiscoveryAction::BuyChart { region_id, payment }))
                }
                None => None,
            }
        };
        if let Some((revision, act)) = action
            && let Some(conn) = link.0.as_mut()
        {
            let now = session.clock.elapsed();
            if let Some(msg) = session.sync.prepare_discovery(revision, act, now) {
                send(&mut session.sync, &game.0, conn, &msg, now);
            }
        }
    }

    let shown = state.open.then(|| Shown {
        view: frame.discovery.clone(),
        locale: ui.settings.active_locale(),
        wallet: frame.wallet_balance,
    });
    if shown == state.shown {
        return;
    }
    commands.entity(*ui.root).despawn_related::<Children>();
    if let Some(shown) = &shown {
        let mut kit = Ui {
            cmd: &mut commands,
            font: &ui.font,
            assets: &ui.assets,
            l: shown.locale,
        };
        paint(
            &mut kit,
            *ui.root,
            shown.view.as_deref(),
            shown.wallet,
            &game,
            &ui.city,
        );
    }
    state.shown = shown;
}

fn paint(
    ui: &mut Ui,
    root: Entity,
    view: Option<&DiscoveryView>,
    wallet: Option<u64>,
    game: &GameCatalog,
    context: &city::ServiceContext,
) {
    let l = ui.l;
    let panel = crate::game::counter_kit::dialog(ui.cmd, root, 780., 68.);
    let header = ui.header(panel);
    let hrow = ui.row(header, 10.);
    ui.image(hrow, "ui/map_icons/explorer_lodge.png", 30.);
    let names = ui.col(hrow, 1., Val::Auto);
    ui.title(names, tr(l, "Cartas de Exploração", "Exploration Charts"));
    let who = context.building(game).map_or_else(String::new, |s| {
        format!("{}  ·  {}", s.npc.name, city::panel_text(l, &s.npc.role))
    });
    ui.label(names, who, 13., MUTED);
    ui.close(header);

    let body = crate::game::counter_kit::dialog_body(ui.cmd, root, panel);
    let about = tr(
        l,
        "Cartas revelam terreno, estradas e marcos de regiões ainda não visitadas. Criaturas, jogadores e eventos aparecem onde você andar.",
        "Charts reveal terrain, roads and landmarks of unvisited regions. Creatures, players and live events appear where you walk.",
    );
    ui.label(body, about, 12., MUTED);
    if let Some(tc) = wallet {
        ui.label(
            body,
            format!(
                "{} {tc} TC",
                tr(l, "Saldo disponível:", "Available balance:")
            ),
            12.5,
            PAPER,
        );
    }

    let Some(view) = view else {
        ui.label(
            body,
            tr(l, "Consultando cartas…", "Loading survey charts…"),
            14.,
            MUTED,
        );
        ui.button(
            body,
            tr(l, "Atualizar", "Refresh"),
            Some(ChartButton::Refresh),
            false,
        );
        return;
    };

    if let Some((msg, good)) = result_line(l, view.result) {
        ui.label(body, msg, 13., if good { GOOD } else { BAD });
    }

    for offer in &view.offers {
        let name = RegionId::new(u64::from(offer.region_id))
            .and_then(|id| game.0.region_by_id(id))
            .map_or_else(
                || format!("Region #{}", offer.region_id),
                |r| i18n::region_name(l, r).to_owned(),
            );
        let pct = explored_pct(view, offer.region_id);
        let card = ui.node(
            body,
            Node {
                width: percent(100),
                padding: UiRect::axes(px(10), px(8)),
                border: UiRect::all(px(1.)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: px(10),
                ..default()
            },
            CARD,
        );
        let left = ui.col(card, 2., px(280.));
        ui.label(left, name, 14., PAPER);
        let status = if offer.owned {
            format!(
                "{} {pct}%  ·  {}",
                tr(l, "Explorado", "Explored"),
                tr(l, "Carta adquirida", "Chart owned")
            )
        } else {
            format!(
                "{} {pct}%  ·  {}",
                tr(l, "Explorado", "Explored"),
                tr(l, "Não cartografada", "Uncharted")
            )
        };
        ui.label(left, status, 12., if offer.owned { GOOD } else { MUTED });

        let actions = ui.row(card, 8.);
        if offer.owned {
            ui.label(actions, tr(l, "✓ Revelada", "✓ Surveyed"), 13., GOOD);
        } else {
            let res_label = format!(
                "{} {} + {} {}",
                offer.wood_cost,
                tr(l, "Mad.", "Wood"),
                offer.fiber_cost,
                tr(l, "Fib.", "Fiber"),
            );
            ui.button(
                actions,
                &res_label,
                Some(ChartButton::Buy {
                    region_id: offer.region_id,
                    payment: ChartPayment::Resources,
                }),
                false,
            );
            let tc_label = format!("{} TC", offer.tc_cost);
            ui.button(
                actions,
                &tc_label,
                Some(ChartButton::Buy {
                    region_id: offer.region_id,
                    payment: ChartPayment::Coins,
                }),
                false,
            );
        }
    }
}
