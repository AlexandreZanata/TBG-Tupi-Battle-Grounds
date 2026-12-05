//! ADR-0052 dinosaur commerce at the ranch counter: the public board's listed individuals, a
//! species filter, one individual's sheet beside a pinned one for comparison, coins, materials
//! or mixed payment, a confirmation step and the authority's receipt. A purchase names the
//! buyer view's revision, so a retry after a lost reply can never pay or hand over twice.

mod layout;
mod text;

use crate::game::{GameCatalog, GameFrame, Link, Session, city, hunter_bag, i18n, send};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use std::{sync::Arc, time::Duration};
use tbg_world_protocol::{
    RanchAction, RanchBoard, RanchOffer, RanchPayment, RanchView, ResultCode,
};

/// Listed individuals per page.
const ROWS: usize = 6;
pub(super) const PAYMENTS: [RanchPayment; 3] = [
    RanchPayment::Coins,
    RanchPayment::Materials,
    RanchPayment::Mixed,
];

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum TradeButton {
    /// 0 shows every species; `n` the board's family `n - 1`.
    Family(u8),
    Select(u64),
    Pin,
    Payment(u8),
    Page(i32),
    Buy,
    Confirm,
    Cancel,
}

#[derive(Resource, Default)]
pub(in crate::game) struct RanchTradeUi {
    pub open: bool,
    family: u8,
    selected: Option<u64>,
    pinned: Option<u64>,
    payment: u8,
    page: usize,
    confirming: bool,
    pending: Option<Duration>,
    /// The request went out and no view answered it: a retry repeats the same revision.
    unanswered: bool,
    refused: Option<ResultCode>,
    view: Option<Arc<RanchView>>,
    board: Option<Arc<RanchBoard>>,
    dirty: bool,
    locale: Option<i18n::Locale>,
}

#[derive(Component)]
struct Root;

pub(in crate::game) fn setup(mut commands: Commands) {
    commands.init_resource::<RanchTradeUi>();
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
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

impl RanchTradeUi {
    fn payment(&self) -> RanchPayment {
        PAYMENTS[usize::from(self.payment).min(2)]
    }

    /// The listed individuals the filter shows, in registry order.
    fn listed<'a>(&self, board: &'a RanchBoard) -> Vec<&'a RanchOffer> {
        board
            .offers
            .iter()
            .filter(|o| self.family == 0 || o.family + 1 == self.family)
            .collect()
    }

    /// The individual on the sheet: the chosen one while it is listed, else the first shown.
    fn current<'a>(&self, board: &'a RanchBoard) -> Option<&'a RanchOffer> {
        let listed = self.listed(board);
        self.selected
            .and_then(|id| listed.iter().copied().find(|o| o.instance == id))
            .or_else(|| listed.first().copied())
    }

    fn pinned<'a>(&self, board: &'a RanchBoard) -> Option<&'a RanchOffer> {
        let id = self.pinned?;
        board.offers.iter().find(|o| o.instance == id)
    }

    fn press(&mut self, button: TradeButton) -> Option<RanchAction> {
        self.dirty = true;
        let board = self.board.clone()?;
        match button {
            TradeButton::Family(family) => {
                self.family = family;
                self.page = 0;
                self.confirming = false;
            }
            TradeButton::Select(id) => {
                self.selected = Some(id);
                self.confirming = false;
            }
            TradeButton::Pin => {
                let current = self.current(&board).map(|o| o.instance);
                self.pinned = if self.pinned == current {
                    None
                } else {
                    current
                };
            }
            TradeButton::Payment(i) => {
                self.payment = i.min(2);
                self.confirming = false;
            }
            TradeButton::Page(step) => {
                let pages = self.listed(&board).len().div_ceil(ROWS).max(1);
                self.page = (self.page as i32 + step).clamp(0, pages as i32 - 1) as usize;
            }
            TradeButton::Buy if self.pending.is_none() && self.view.is_some() => {
                self.confirming = self.current(&board).is_some();
            }
            TradeButton::Confirm if self.pending.is_none() && self.confirming => {
                self.confirming = false;
                let offer = self.current(&board)?;
                return Some(RanchAction::Buy {
                    instance: offer.instance,
                    price: offer.price,
                    payment: self.payment(),
                });
            }
            TradeButton::Cancel => self.confirming = false,
            _ => {}
        }
        None
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct Controls<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    city: Res<'w, city::ServiceContext>,
    settings: Res<'w, crate::game::settings::SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static TradeButton,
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
    revision: u64,
    action: RanchAction,
) -> bool {
    let now = session.clock.elapsed();
    let Some(message) = session.sync.prepare_ranch(revision, action, now) else {
        return false;
    };
    let Some(connection) = link.0.as_mut() else {
        return false;
    };
    send(&mut session.sync, &game.0, connection, &message, now);
    true
}

/// Follow the counter tab: open on arrival, forget the pending request on leaving.
fn follow(state: &mut RanchTradeUi, open: bool) -> bool {
    if open == state.open {
        return false;
    }
    state.open = open;
    state.confirming = false;
    state.refused = None;
    state.dirty = true;
    if !open {
        state.pending = None;
        state.unanswered = false;
    }
    open
}

/// A new buyer view or a refusal without one ends the pending request; a new board repaints.
fn settle(state: &mut RanchTradeUi, frame: &GameFrame, now: Duration) {
    let fresh_view = match (&state.view, &frame.ranch) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if fresh_view {
        state.view = frame.ranch.clone();
        state.pending = None;
        state.unanswered = false;
        state.refused = None;
        state.dirty = true;
    }
    let fresh_board = match (&state.board, &frame.ranch_board) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if fresh_board {
        state.board = frame.ranch_board.clone();
        state.dirty = true;
    }
    if state.pending.is_some()
        && let Some(code) = frame.ranch_result.filter(|c| *c != ResultCode::Accepted)
        && !fresh_view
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

pub(in crate::game) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<RanchTradeUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let open = ui.city.handler(&game) == city::Handler::Ranch;
    let now = session.clock.elapsed();
    let arrived = follow(&mut state, open);
    settle(&mut state, &frame, now);
    // Ask on arrival for the balance, materials, roster room and the purchase revision.
    if state.open
        && state.pending.is_none()
        && arrived
        && request(&mut session, &mut link, &game, 0, RanchAction::Inspect)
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
        let revision = state.view.as_ref().map_or(0, |v| v.revision);
        if let Some(action) = pressed.and_then(|b| state.press(b))
            && request(&mut session, &mut link, &game, revision, action)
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
            (locale, &ui.font, &ui.assets),
        );
    }
}
