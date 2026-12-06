//! ADR-0056 explorer equipment screen (key I): the fourteen worn slots around a whole-body
//! figure, the bag's wearables, the totals now and with a chosen piece (the authority's own
//! composition and walking-step functions), a piece's dye and a whole set's look. Every change
//! names the view's outfit revision, so a retry after a lost reply never moves a piece twice.

mod access;
mod compare;
mod layout;
mod look;
mod selection;
mod text;

pub(in crate::game) use look::trying_on;

pub(in crate::game) use text::{
    class as class_name, mods as mods_text, origin as origin_text, set as set_name,
    slot as slot_name,
};

use super::{
    GameCatalog, GameFrame, Link, Session, hud::look_portrait::Figure, hunter_bag, map, send,
};
use crate::appearance::{Attire, wear::wear_catalog};
use access::Access;
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use compare::{Change, Totals, compare, kept, occupied, placed, target_slot};
use look::{attire, local_look, whole_set};
use std::{sync::Arc, time::Duration};
use tbg_world_protocol::{OutfitAction, OutfitView, ResultCode, WearCard};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum OutfitButton {
    Close,
    /// A worn slot, by ordinal.
    Slot(u8),
    /// A wearable in the bag, by position.
    Piece(u8),
    Wear,
    Remove,
    /// Show the selected worn piece in this dye (0 natural).
    Dye(u8),
    /// Show the chosen piece's whole set on the figure (a look only; nothing is worn).
    SetPreview,
}

#[derive(Resource, Default)]
pub(in crate::game) struct OutfitUi {
    pub open: bool,
    slot: Option<u8>,
    piece: Option<[u8; 16]>,
    set_preview: bool,
    pending: Option<Duration>,
    refused: Option<ResultCode>,
    previous: Option<Arc<OutfitView>>,
    dirty: bool,
    figure_shown: bool,
    bag_was_open: bool,
    locale: Option<super::i18n::Locale>,
    /// Whether the explorer may change pieces now (the authority's rule, read from the frame).
    access: Access,
}

#[derive(Component)]
struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<OutfitUi>();
    commands.spawn((
        Root,
        super::map::GameplayHud,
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

impl OutfitUi {
    fn chosen<'a>(&self, view: &'a OutfitView) -> Option<&'a WearCard> {
        view.bag
            .iter()
            .find(|card| Some(card.instance) == self.piece)
    }

    fn worn<'a>(&self, view: &'a OutfitView) -> Option<&'a WearCard> {
        let slot = self.slot?;
        view.worn.iter().find(|card| card.slot == slot)
    }

    /// The selection as a change to compare.
    fn change<'a>(&self, view: &'a OutfitView) -> Change<'a> {
        if let Some(piece) = self.chosen(view) {
            return Change::Wear(piece, self.slot);
        }
        self.worn(view)
            .map_or(Change::None, |card| Change::Remove(card.slot))
    }

    /// The set of the piece under consideration, if it belongs to one.
    fn set<'a>(&self, view: &'a OutfitView) -> Option<&'static str> {
        let card = self.chosen(view).or_else(|| self.worn(view))?;
        wear_catalog().item(&card.item_id)?.wear.set.as_deref()
    }

    /// What the figure wears: the outfit, the outfit with the chosen piece, or a whole set.
    fn dress(&self, view: &OutfitView) -> Attire {
        if self.set_preview
            && let Some(set) = self.set(view)
        {
            return whole_set(set);
        }
        match self.change(view) {
            Change::Wear(piece, chosen) => match placed(view, piece, chosen) {
                Some(placed) => {
                    attire(kept(view, &placed, placed.slot).chain(std::iter::once(&placed)))
                }
                None => attire(view.worn.iter()),
            },
            _ => attire(view.worn.iter()),
        }
    }

    fn press(&mut self, button: OutfitButton, view: Option<&OutfitView>) -> Option<OutfitAction> {
        self.dirty = true;
        if button == OutfitButton::Close {
            self.open = false;
            return None;
        }
        let view = view?;
        let idle = self.pending.is_none() && self.access == Access::Free;
        match button {
            OutfitButton::Slot(slot) => self.pick_slot(slot, view),
            OutfitButton::Piece(index) => {
                self.piece = view.bag.get(usize::from(index)).map(|card| card.instance);
                self.set_preview = false;
            }
            OutfitButton::SetPreview => self.set_preview = !self.set_preview,
            OutfitButton::Wear if idle => {
                let card = self.chosen(view)?;
                let slot = target_slot(view, card, self.slot)?;
                return Some(OutfitAction::Wear {
                    item: card.instance,
                    slot,
                });
            }
            OutfitButton::Remove if idle => {
                let card = self.worn(view)?;
                return Some(OutfitAction::Remove { slot: card.slot });
            }
            OutfitButton::Dye(dye) if idle => {
                let card = self.worn(view)?;
                let item = wear_catalog().item(&card.item_id)?;
                return (item.wear.dyeable && card.dye != dye).then_some(OutfitAction::Dye {
                    slot: card.slot,
                    dye,
                });
            }
            _ => {}
        }
        None
    }

    /// A slot keeps the chosen bag piece when the piece fits it; otherwise it starts afresh.
    fn pick_slot(&mut self, slot: u8, view: &OutfitView) {
        self.set_preview = false;
        self.slot = Some(slot);
        let fits = self.chosen(view).is_some_and(|card| {
            wear_catalog()
                .item(&card.item_id)
                .is_some_and(|item| item.slots().contains(&slot))
        });
        if !fits {
            self.piece = None;
        }
    }
}

fn request(
    session: &mut Session,
    link: &mut Link,
    game: &GameCatalog,
    revision: u64,
    action: OutfitAction,
) -> bool {
    let now = session.clock.elapsed();
    let Some(message) = session.sync.prepare_outfit(revision, action, now) else {
        return false;
    };
    let Some(connection) = link.0.as_mut() else {
        return false;
    };
    send(&mut session.sync, &game.0, connection, &message, now);
    true
}

/// A new confirmed view or a refusal without one ends the pending request.
fn settle(state: &mut OutfitUi, frame: &GameFrame, now: Duration) {
    let changed = match (&state.previous, &frame.outfit) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if changed {
        state.previous = frame.outfit.clone();
        state.pending = None;
        state.refused = None;
        state.dirty = true;
        if let Some(view) = &frame.outfit
            && state
                .piece
                .is_some_and(|p| view.bag.iter().all(|card| card.instance != p))
        {
            state.piece = None;
        }
    }
    if state.pending.is_some()
        && let Some(code) = frame.outfit_result.filter(|c| *c != ResultCode::Accepted)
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
        state.dirty = true;
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Controls<'w, 's> {
    input: map::WorldInput<'w>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    settings: Res<'w, super::settings::SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    figure: ResMut<'w, Figure>,
    targets: Query<
        'w,
        's,
        (
            &'static OutfitButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, super::i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

/// Opens with I, closes with I, Esc, the close button, the bag or any modal taking the world.
fn toggle(state: &mut OutfitUi, ui: &mut Controls) -> bool {
    let free = ui.input.enabled() && !ui.settings.open;
    let bag_opened = ui.bag.open && !state.bag_was_open;
    let mut open = state.open;
    if free && ui.window.focused && ui.keys.just_pressed(KeyCode::KeyI) {
        open = !open;
    }
    if !free || bag_opened || ui.keys.just_pressed(KeyCode::Escape) {
        open = false;
    }
    if open {
        ui.bag.open = false;
    }
    state.bag_was_open = ui.bag.open;
    let arrived = open && !state.open;
    if open != state.open {
        state.open = open;
        state.refused = None;
        state.set_preview = false;
        state.dirty = true;
        if !open {
            state.pending = None;
            ui.figure.want(None);
        }
    }
    arrived
}

pub(super) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<OutfitUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let arrived = toggle(&mut state, &mut ui);
    let now = session.clock.elapsed();
    settle(&mut state, &frame, now);
    let access = access::access(&frame, &game);
    if access != state.access {
        state.access = access;
        state.dirty = true;
    }
    // Ask on arrival: the view is the authority's, never a cached one.
    if arrived
        && state.pending.is_none()
        && request(&mut session, &mut link, &game, 0, OutfitAction::Inspect)
    {
        state.pending = Some(now);
    }
    if state.open && ui.window.focused {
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
        let view = frame.outfit.as_deref();
        if let Some(action) = pressed.and_then(|b| state.press(b, view))
            && let Some(revision) = view.map(|v| v.revision)
            && request(&mut session, &mut link, &game, revision, action)
        {
            state.pending = Some(now);
        }
    }
    if state.open
        && let Some(view) = frame.outfit.as_deref()
    {
        let look = local_look(&frame, &session, &ui.settings);
        ui.figure.want(look.map(|look| (look, state.dress(view))));
    }
    let shown = ui.figure.shown().is_some();
    let locale = ui.settings.active_locale();
    if state.dirty || state.locale != Some(locale) || state.figure_shown != shown {
        state.dirty = false;
        state.locale = Some(locale);
        state.figure_shown = shown;
        layout::paint(
            &mut commands,
            *ui.root,
            &state,
            &frame,
            ui.figure.shown().cloned(),
            (locale, &ui.font, &ui.assets),
        );
    }
}
