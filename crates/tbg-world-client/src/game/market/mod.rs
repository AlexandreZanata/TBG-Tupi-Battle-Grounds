//! ECO02 merchant counter: buy, sell and barter, and ECO07 supply orders, against the
//! authority's private view. Prices, stock, production and balances shown are always the last
//! confirmed ones; a request names the view's operation revision, so a retry after a lost reply
//! can never pay or deliver twice.

mod layout;
mod text;
pub(in crate::game) use text::when;

use super::{GameCatalog, GameFrame, Link, Session, city, hunter_bag, i18n, send};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use std::{sync::Arc, time::Duration};
use tbg_world_protocol::{MAX_ORDER_LOTS, MarketAction, MarketView, ResultCode};

/// The open tab's capability at the counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Buy,
    Sell,
    Barter,
    /// ECO07: deliver goods to a limited supply order.
    Orders,
}

impl Mode {
    fn of(capability: Option<&str>) -> Option<Self> {
        match capability? {
            "buy" => Some(Self::Buy),
            "sell" => Some(Self::Sell),
            "barter" => Some(Self::Barter),
            "orders" => Some(Self::Orders),
            _ => None,
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum MarketButton {
    Select(u8),
    Quantity(i32),
    Max,
    Confirm,
    Page(i32),
    History(bool),
    HistoryPage(u16),
}

#[derive(Resource, Default)]
pub(in crate::game) struct MarketUi {
    pub open: bool,
    mode: Mode,
    selected: [u8; 4],
    quantity: u16,
    page: usize,
    history: bool,
    pending: Option<Duration>,
    /// The request went out and no view answered it: a retry repeats the same revision.
    unanswered: bool,
    refused: Option<ResultCode>,
    previous: Option<Arc<MarketView>>,
    dirty: bool,
    locale: Option<i18n::Locale>,
}

#[derive(Component)]
struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<MarketUi>();
    commands.spawn((
        Root,
        super::map::GameplayHud,
        GlobalZIndex(33),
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

impl MarketUi {
    fn index(&self) -> usize {
        self.mode as usize
    }

    pub(super) fn selected(&self) -> u8 {
        self.selected[self.index()]
    }

    /// The largest quantity the confirmed view allows for the selected offer.
    fn limit(&self, view: &MarketView) -> u16 {
        let pick = usize::from(self.selected());
        let cap = |v: u32| u16::try_from(v).unwrap_or(u16::MAX).min(999);
        match self.mode {
            Mode::Buy => view.offers.get(pick).map_or(0, |o| {
                let afford = view.wallet / u64::from(o.sell_price.max(1));
                cap(u32::from(o.stock).min(u32::try_from(afford).unwrap_or(u32::MAX)))
            }),
            Mode::Sell => view.offers.get(pick).map_or(0, |o| {
                cap(u32::from(o.owned).min(u32::from(o.maximum - o.stock)))
            }),
            Mode::Barter => view.barters.get(pick).map_or(0, |b| {
                let owned = |id: &str| view.offers.iter().find(|o| o.item_id == id);
                let fits = |side: &[tbg_world_protocol::BarterGood], own: bool| {
                    side.iter()
                        .map(|g| {
                            owned(&g.item_id).map_or(0, |o| {
                                u32::from(if own { o.owned } else { o.stock })
                                    / u32::from(g.quantity.max(1))
                            })
                        })
                        .min()
                        .unwrap_or(0)
                };
                cap(fits(&b.inputs, true).min(fits(&b.outputs, false)).min(99))
            }),
            Mode::Orders => view.orders.get(pick).map_or(0, |o| {
                let held = o.owned / u16::from(o.request.quantity.max(1));
                let mine = o.mine_limit.saturating_sub(o.mine);
                o.lots_left.min(mine).min(held).min(MAX_ORDER_LOTS)
            }),
        }
    }

    /// The request for the selected offer at the quoted price; `None` when nothing applies.
    fn action(&self, view: &MarketView) -> Option<MarketAction> {
        let offer = self.selected();
        let quantity = self.quantity.max(1);
        let quote = view.offers.get(usize::from(offer));
        match self.mode {
            Mode::Buy => quote
                .filter(|o| o.sell_price > 0)
                .map(|o| MarketAction::Buy {
                    offer,
                    quantity,
                    unit_price: o.sell_price,
                }),
            Mode::Sell => quote
                .filter(|o| o.buy_price > 0)
                .map(|o| MarketAction::Sell {
                    offer,
                    quantity,
                    unit_price: o.buy_price,
                }),
            Mode::Barter => {
                (usize::from(offer) < view.barters.len()).then_some(MarketAction::Barter {
                    offer,
                    times: quantity.min(99),
                })
            }
            Mode::Orders => {
                (usize::from(offer) < view.orders.len()).then_some(MarketAction::Deliver {
                    order: offer,
                    lots: quantity.min(MAX_ORDER_LOTS),
                })
            }
        }
    }

    fn press(&mut self, button: MarketButton, view: Option<&MarketView>) -> Option<MarketAction> {
        self.dirty = true;
        let view = view?;
        match button {
            MarketButton::Select(i) => {
                self.selected[self.index()] = i;
                self.quantity = 1;
            }
            MarketButton::Quantity(delta) => {
                let next = i32::from(self.quantity.max(1)) + delta;
                self.quantity = next.clamp(1, i32::from(self.limit(view).max(1))) as u16;
            }
            MarketButton::Max => self.quantity = self.limit(view).max(1),
            MarketButton::Page(step) => {
                self.page = (self.page as i32 + step).max(0) as usize;
            }
            MarketButton::History(open) => {
                self.history = open;
                return open.then_some(MarketAction::History { page: 0 });
            }
            MarketButton::HistoryPage(page) => return Some(MarketAction::History { page }),
            MarketButton::Confirm if self.pending.is_none() => return self.action(view),
            MarketButton::Confirm => {}
        }
        None
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Controls<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    city: Res<'w, city::ServiceContext>,
    settings: Res<'w, super::settings::SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static MarketButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

fn request(
    session: &mut Session,
    link: &mut Link,
    game: &GameCatalog,
    view: Option<&MarketView>,
    action: MarketAction,
) -> bool {
    let now = session.clock.elapsed();
    let (revision, prices) = if action.trades() {
        view.map_or((0, 0), |v| (v.revision, v.prices))
    } else {
        (0, 0)
    };
    let Some(message) = session.sync.prepare_market(revision, prices, action, now) else {
        return false;
    };
    let Some(connection) = link.0.as_mut() else {
        return false;
    };
    send(&mut session.sync, &game.0, connection, &message, now);
    true
}

/// Follow the counter: open with the tab, refresh on arrival, close on leaving.
fn follow(state: &mut MarketUi, mode: Option<Mode>) -> bool {
    let open = mode.is_some();
    if open != state.open || (open && mode != Some(state.mode)) {
        let arrived = open && !state.open;
        state.open = open;
        state.mode = mode.unwrap_or_default();
        state.quantity = 1;
        state.page = 0;
        state.history = false;
        state.refused = None;
        state.dirty = true;
        if !open {
            state.pending = None;
            state.unanswered = false;
        }
        return arrived;
    }
    false
}

/// A new confirmed view or a refusal without one ends the pending request.
fn settle(state: &mut MarketUi, frame: &GameFrame, now: Duration) {
    let changed = match (&state.previous, &frame.market) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if changed {
        state.previous = frame.market.clone();
        state.pending = None;
        state.unanswered = false;
        state.refused = None;
        state.dirty = true;
        if let Some(view) = &frame.market {
            state.quantity = state.quantity.clamp(1, state.limit(view).max(1));
        }
    }
    if state.pending.is_some()
        && let Some(code) = frame.market_result.filter(|c| *c != ResultCode::Accepted)
        && !changed
    {
        state.refused = Some(code);
        state.pending = None;
        state.dirty = true;
    }
    if state
        .pending
        .is_some_and(|at| now.saturating_sub(at) > Duration::from_secs(5))
    {
        state.pending = None;
        state.unanswered = true;
        state.dirty = true;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<MarketUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let mode = (ui.city.handler(&game) == city::Handler::Market)
        .then(|| Mode::of(ui.city.capability(&game)))
        .flatten();
    let now = session.clock.elapsed();
    let arrived = follow(&mut state, mode);
    settle(&mut state, &frame, now);
    // Ask on arrival, and again while no view or refusal answered (e.g. during a resync).
    let unasked = frame.market.is_none() && state.refused.is_none() && !state.unanswered;
    if state.open
        && state.pending.is_none()
        && (arrived || unasked)
        && request(&mut session, &mut link, &game, None, MarketAction::Inspect)
    {
        state.pending = Some(now);
    }
    if state.open && ui.window.focused {
        ui.bag.open = false;
        let pressed = ui
            .mouse
            .just_pressed(MouseButton::Left)
            .then(|| {
                ui.targets
                    .iter()
                    .find(|(_, cursor, node)| !node.is_empty() && cursor.cursor_over())
                    .map(|(button, ..)| *button)
            })
            .flatten();
        let view = frame.market.as_deref();
        if let Some(action) = pressed.and_then(|b| state.press(b, view))
            && request(&mut session, &mut link, &game, view, action)
        {
            state.pending = Some(now);
            state.unanswered = false;
        }
    }
    let locale = ui.settings.active_locale();
    if state.dirty || state.locale != Some(locale) {
        state.dirty = false;
        state.locale = Some(locale);
        layout::paint(
            &mut commands,
            *ui.root,
            &state,
            &frame,
            &game,
            &ui.city,
            locale,
            &ui.font,
            &ui.assets,
        );
    }
}
