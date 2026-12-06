//! ECO03 workshop counter: refine and make components against the authority's private view.
//! Quantities, ingredients and costs shown are the last confirmed ones; a craft names the
//! view's operation revision, so a retry after a lost reply never consumes twice. ECO04: the
//! armoury's tabs craft individual weapons and upgrade and repair carried ones. ECO05: the
//! mount artisan's tabs craft saddles and armor, upgrade and repair owned pieces (in the bag
//! or installed), and list the owner's gear. ADR-0056: the outfitters' tabs do the same for
//! the explorer's wearables, with a look at a product on the explorer's own body.

mod armory;
mod saddlery;
mod tailoring;
pub(in crate::game) use armory::{metres, seconds};
mod layout;
mod text;

use super::{GameCatalog, GameFrame, Link, Session, city, hunter_bag, i18n, send};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use std::{sync::Arc, time::Duration};
use tbg_world_protocol::{CraftAction, CraftRecipe, CraftView, ResultCode};

/// The open tab at the counter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Refine,
    Components,
    Recipes,
    /// ECO04 armoury: craft one individual weapon.
    Forge,
    Upgrade,
    Repair,
    /// ECO05 mount artisan: the owner's saddles and armor.
    Gear,
}

impl Mode {
    fn of(capability: Option<&str>) -> Option<Self> {
        match capability? {
            "refine" => Some(Self::Refine),
            "components" => Some(Self::Components),
            "recipes" => Some(Self::Recipes),
            "craft" => Some(Self::Forge),
            "upgrade" => Some(Self::Upgrade),
            "repair" => Some(Self::Repair),
            // ECO05 the artisan's gear tab; ADR-0056 the outfitters' fitting tab.
            "gear" | "fitting" => Some(Self::Gear),
            _ => None,
        }
    }

    /// The armoury's tabs, which work on individual weapons.
    pub(super) fn armory(self) -> bool {
        matches!(self, Self::Forge | Self::Upgrade | Self::Repair)
    }

    /// The tab's slot in the remembered selections (the armoury shares the forge's three).
    fn index(self) -> usize {
        match self {
            Self::Refine | Self::Forge | Self::Gear => 0,
            Self::Components | Self::Upgrade => 1,
            Self::Recipes | Self::Repair => 2,
        }
    }

    /// Whether this tab lists the recipe.
    pub(super) fn lists(self, recipe: &CraftRecipe, everything: bool) -> bool {
        match self {
            Self::Refine => recipe.category == 1,
            Self::Components => recipe.category == 2,
            Self::Recipes => everything || recipe.status == 0,
            // The armoury makes weapons (3); the mount artisan saddles (4) and armor (5).
            Self::Forge => recipe.category >= 3,
            Self::Upgrade | Self::Repair | Self::Gear => false,
        }
    }
}

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum WorkshopButton {
    Select(u8),
    /// ECO04: a carried weapon at the armoury, by its position in the view's services.
    Weapon(u8),
    Batch(i32),
    Max,
    Confirm,
    Page(i32),
    History(bool),
    HistoryPage(u16),
    Everything(bool),
    /// ADR-0056: show the chosen wearable on the explorer's body.
    Preview,
}

#[derive(Resource, Default)]
pub(in crate::game) struct WorkshopUi {
    pub open: bool,
    mode: Mode,
    selected: [u8; 3],
    /// ECO04: the carried weapon chosen for an upgrade or a repair (ECO05: the gear piece).
    weapon: u8,
    /// ECO05: the counter is the mount artisan, whose services work on gear.
    pub(super) artisan: bool,
    /// ADR-0056: the counter is an outfitter, whose services work on wearables.
    pub(super) outfitter: bool,
    /// ADR-0056: the product's look on the explorer is shown.
    preview: bool,
    /// The figure was asked for, so leaving lets it go.
    asked: bool,
    /// The last paint showed the figure.
    figured: bool,
    batch: u16,
    page: usize,
    history: bool,
    everything: bool,
    pending: Option<Duration>,
    /// The craft went out and no view answered it: a retry repeats the same revision.
    unanswered: bool,
    refused: Option<ResultCode>,
    previous: Option<Arc<CraftView>>,
    dirty: bool,
    locale: Option<i18n::Locale>,
}

#[derive(Component)]
struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<WorkshopUi>();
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

/// How many of each input the bag holds.
pub(super) fn held(view: &CraftView, item: &str) -> u16 {
    view.stock
        .iter()
        .find(|g| g.item_id == item)
        .map_or(0, |g| g.quantity)
}

impl WorkshopUi {
    fn index(&self) -> usize {
        self.mode.index()
    }

    pub(super) fn selected(&self) -> u8 {
        self.selected[self.index()]
    }

    /// The most repetitions the confirmed view allows: every input in hand, within the station's
    /// batch limit. Bag space is checked by the authority after inputs are consumed.
    pub(super) fn limit(&self, view: &CraftView) -> u16 {
        let Some(recipe) = view.recipes.get(usize::from(self.selected())) else {
            return 0;
        };
        if recipe.status != 0 {
            return 0;
        }
        recipe
            .inputs
            .iter()
            .map(|g| held(view, &g.item_id) / g.quantity.max(1))
            .min()
            .unwrap_or(0)
            .min(view.max_batch)
    }

    /// The armoury service the open tab would request for the chosen weapon, if it can now.
    pub(super) fn service(&self, view: &CraftView) -> Option<CraftAction> {
        let (instance, upgrade, repair) = if self.outfitter {
            let offer = view.wear_services.get(usize::from(self.weapon))?;
            (offer.card.instance, &offer.upgrade, &offer.repair)
        } else if self.artisan {
            let offer = view.gear_services.get(usize::from(self.weapon))?;
            (offer.card.instance, &offer.upgrade, &offer.repair)
        } else {
            let offer = view.services.get(usize::from(self.weapon))?;
            (offer.weapon.instance, &offer.upgrade, &offer.repair)
        };
        let quote = match self.mode {
            Mode::Upgrade => upgrade.as_ref()?,
            Mode::Repair => repair.as_ref()?,
            _ => return None,
        };
        let affordable = view.wallet >= u64::from(quote.cost)
            && quote
                .inputs
                .iter()
                .all(|g| held(view, &g.item_id) >= g.quantity);
        affordable.then_some(if self.mode == Mode::Upgrade {
            CraftAction::Upgrade { instance }
        } else {
            CraftAction::Repair { instance }
        })
    }

    /// Keep the selection on a recipe the open tab and filter list, else the first one listed.
    fn fit(&mut self, view: &CraftView) {
        let served = if self.outfitter {
            view.wear_services.len()
        } else if self.artisan {
            view.gear_services.len()
        } else {
            view.services.len()
        };
        if usize::from(self.weapon) >= served {
            self.weapon = 0;
        }
        if matches!(self.mode, Mode::Upgrade | Mode::Repair | Mode::Gear) {
            return;
        }
        let listed = |i: usize| {
            view.recipes
                .get(i)
                .is_some_and(|r| self.mode.lists(r, self.everything))
        };
        if listed(usize::from(self.selected())) {
            return;
        }
        if let Some(first) = (0..view.recipes.len()).find(|i| listed(*i)) {
            self.selected[self.index()] = first as u8;
            self.batch = 1;
            self.dirty = true;
        }
    }

    fn press(&mut self, button: WorkshopButton, view: Option<&CraftView>) -> Option<CraftAction> {
        self.dirty = true;
        let view = view?;
        match button {
            WorkshopButton::Select(i) => {
                self.selected[self.index()] = i;
                self.batch = 1;
            }
            WorkshopButton::Weapon(i) => self.weapon = i,
            WorkshopButton::Preview => self.preview = !self.preview,
            WorkshopButton::Batch(delta) => {
                let next = i32::from(self.batch.max(1)) + delta;
                self.batch = next.clamp(1, i32::from(self.limit(view).max(1))) as u16;
            }
            WorkshopButton::Max => self.batch = self.limit(view).max(1),
            WorkshopButton::Page(step) => {
                self.page = (self.page as i32 + step).max(0) as usize;
            }
            WorkshopButton::Everything(all) => {
                self.everything = all;
                self.page = 0;
            }
            WorkshopButton::History(open) => {
                self.history = open;
                return open.then_some(CraftAction::History { page: 0 });
            }
            WorkshopButton::HistoryPage(page) => return Some(CraftAction::History { page }),
            // The artisan's Equipment tab only shows the owner's gear.
            WorkshopButton::Confirm if self.mode == Mode::Gear => {}
            WorkshopButton::Confirm
                if self.pending.is_none() && matches!(self.mode, Mode::Upgrade | Mode::Repair) =>
            {
                return self.service(view);
            }
            WorkshopButton::Confirm if self.pending.is_none() && self.limit(view) > 0 => {
                return Some(CraftAction::Craft {
                    recipe: self.selected(),
                    batch: self.batch.clamp(1, self.limit(view)),
                });
            }
            WorkshopButton::Confirm => {}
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
            &'static WorkshopButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
    figure: ResMut<'w, crate::game::hud::look_portrait::Figure>,
}

/// ADR-0056: while the preview is on, the figure wears the chosen wearable recipe's product;
/// turning it off or leaving lets the figure go.
fn figure(state: &mut WorkshopUi, ui: &mut Controls, frame: &GameFrame, session: &Session) {
    let product = frame
        .workshop
        .as_deref()
        .and_then(|view| view.recipes.get(usize::from(state.selected())))
        .filter(|recipe| recipe.wear.is_some())
        .map(|recipe| recipe.output.item_id.as_str());
    let wanted = (state.open && state.outfitter && state.preview && state.mode == Mode::Forge)
        .then_some(product)
        .flatten();
    match wanted {
        Some(item) => {
            let dress = crate::game::outfit::trying_on(frame, session, &ui.settings, item);
            ui.figure.want(dress);
            state.asked = true;
        }
        None if state.asked => {
            ui.figure.want(None);
            state.asked = false;
        }
        None => {}
    }
}

fn request(
    session: &mut Session,
    link: &mut Link,
    game: &GameCatalog,
    view: Option<&CraftView>,
    action: CraftAction,
) -> bool {
    let now = session.clock.elapsed();
    let (revision, catalog) = if action.crafts() {
        view.map_or((0, 0), |v| (v.revision, v.catalog))
    } else {
        (0, 0)
    };
    let Some(message) = session.sync.prepare_craft(revision, catalog, action, now) else {
        return false;
    };
    let Some(connection) = link.0.as_mut() else {
        return false;
    };
    send(&mut session.sync, &game.0, connection, &message, now);
    true
}

/// Follow the counter: open with the tab, refresh on arrival, close on leaving.
fn follow(state: &mut WorkshopUi, mode: Option<Mode>, (artisan, outfitter): (bool, bool)) -> bool {
    let open = mode.is_some();
    state.artisan = artisan;
    state.outfitter = outfitter;
    if open != state.open || (open && mode != Some(state.mode)) {
        let arrived = open && !state.open;
        state.open = open;
        state.mode = mode.unwrap_or_default();
        state.batch = 1;
        state.page = 0;
        state.history = false;
        state.preview = false;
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
fn settle(state: &mut WorkshopUi, frame: &GameFrame, now: Duration) {
    let changed = match (&state.previous, &frame.workshop) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if changed {
        state.previous = frame.workshop.clone();
        state.pending = None;
        state.unanswered = false;
        state.refused = None;
        state.dirty = true;
        if let Some(view) = &frame.workshop {
            state.batch = state.batch.clamp(1, state.limit(view).max(1));
        }
    }
    if state.pending.is_some()
        && let Some(code) = frame.workshop_result.filter(|c| *c != ResultCode::Accepted)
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
    mut state: ResMut<WorkshopUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let mode = (ui.city.handler(&game) == city::Handler::Workshop)
        .then(|| Mode::of(ui.city.capability(&game)))
        .flatten();
    let now = session.clock.elapsed();
    let building = ui.city.building(&game).map(|s| s.id.as_str());
    let artisan = building == Some("mount_artisan");
    let outfitter = matches!(building, Some("explorer_outfitter" | "ancestral_armory"));
    let arrived = follow(&mut state, mode, (artisan, outfitter));
    settle(&mut state, &frame, now);
    if let Some(view) = frame.workshop.as_deref() {
        state.fit(view);
    }
    // Ask on arrival, and again while no station view or refusal answered.
    let unasked = frame.workshop.as_ref().is_none_or(|v| v.station.is_empty())
        && state.refused.is_none()
        && !state.unanswered;
    if state.open
        && state.pending.is_none()
        && (arrived || unasked)
        && request(&mut session, &mut link, &game, None, CraftAction::Inspect)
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
        let view = frame.workshop.as_deref();
        if let Some(action) = pressed.and_then(|b| state.press(b, view))
            && request(&mut session, &mut link, &game, view, action)
        {
            state.pending = Some(now);
            state.unanswered = false;
        }
    }
    figure(&mut state, &mut ui, &frame, &session);
    let shown = ui.figure.shown().is_some();
    let locale = ui.settings.active_locale();
    if state.dirty || state.locale != Some(locale) || (state.preview && shown != state.figured) {
        state.dirty = false;
        state.locale = Some(locale);
        state.figured = state.preview && shown;
        layout::paint(
            &mut commands,
            *ui.root,
            &state,
            (&frame, ui.figure.shown().cloned().filter(|_| state.preview)),
            &game,
            &ui.city,
            locale,
            &ui.font,
            &ui.assets,
        );
    }
}
