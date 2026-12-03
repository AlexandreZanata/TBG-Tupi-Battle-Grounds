//! ECO05 gear panel at Casa da Montaria: every owned dinosaur with its five slots around its
//! portrait, its stats before and after a chosen piece (the authority's own composition
//! function), and the bag's pieces with their anatomical fit. Equip and unequip name the
//! view's gear revision, so a retry after a lost reply never moves a piece twice.

mod layout;
pub(in crate::game) mod text;

use super::{GameCatalog, GameFrame, Link, Session, city, hunter_bag, send};
use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use std::{sync::Arc, time::Duration};
use tbg_world_core::{GearModifiers, genetics::EffectiveStats, with_gear};
use tbg_world_protocol::{GearAction, GearCard, GearView, MountLoadout, ResultCode};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum GearButton {
    /// A dinosaur of the view, by position.
    Mount(u8),
    /// A piece in the bag, by position.
    Piece(u8),
    Equip,
    /// Remove the piece in this slot of the chosen dinosaur.
    Unequip(u8),
}

#[derive(Resource, Default)]
pub(in crate::game) struct GearUi {
    pub open: bool,
    mount: u8,
    piece: Option<[u8; 16]>,
    pending: Option<Duration>,
    refused: Option<ResultCode>,
    previous: Option<Arc<GearView>>,
    dirty: bool,
    locale: Option<super::i18n::Locale>,
}

#[derive(Component)]
struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.init_resource::<GearUi>();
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

/// The pieces' combined modifiers; broken pieces give nothing (the authority's rule).
fn totals<'a>(pieces: impl Iterator<Item = &'a GearCard>) -> GearModifiers {
    pieces
        .filter(|p| p.durability > 0)
        .fold(GearModifiers::default(), |sum, p| GearModifiers {
            hp: sum.hp.saturating_add(p.mods.hp),
            damage: sum.damage.saturating_add(p.mods.damage),
            defense: sum.defense.saturating_add(p.mods.defense),
            speed_bps: sum.speed_bps.saturating_add(p.mods.speed_bps),
        })
}

fn natural(m: &MountLoadout) -> EffectiveStats {
    let step = i32::from(m.natural.step_cm);
    EffectiveStats {
        max_hp: m.natural.max_hp,
        damage: m.natural.damage,
        defense: m.natural.defense,
        step_cm: step,
        run_step_cm: step,
    }
}

/// The dinosaur's stats now, and with `piece` in its slot instead of what is there.
pub(super) fn compare(
    m: &MountLoadout,
    piece: Option<&GearCard>,
) -> (EffectiveStats, Option<EffectiveStats>) {
    let now = with_gear(natural(m), totals(m.pieces.iter()));
    let after = piece.map(|p| {
        let kept = m.pieces.iter().filter(|q| q.slot != p.slot);
        with_gear(natural(m), totals(kept.chain(std::iter::once(p))))
    });
    (now, after)
}

impl GearUi {
    fn loadout<'a>(&self, view: &'a GearView) -> Option<&'a MountLoadout> {
        view.mounts.get(usize::from(self.mount))
    }

    fn chosen<'a>(&self, view: &'a GearView) -> Option<&'a GearCard> {
        view.bag.iter().find(|c| Some(c.instance) == self.piece)
    }

    /// Whether the chosen piece fits the chosen dinosaur, by the authority's mark.
    fn fits(&self, card: &GearCard) -> bool {
        card.fits & (1u32 << self.mount.min(31)) != 0
    }

    fn press(&mut self, button: GearButton, view: Option<&GearView>) -> Option<GearAction> {
        self.dirty = true;
        let view = view?;
        match button {
            GearButton::Mount(i) => {
                self.mount = i;
                self.piece = None;
            }
            GearButton::Piece(i) => {
                self.piece = view.bag.get(usize::from(i)).map(|c| c.instance);
            }
            GearButton::Equip if self.pending.is_none() => {
                let mount = self.loadout(view)?.instance;
                let card = self.chosen(view)?;
                return self.fits(card).then_some(GearAction::Equip {
                    mount,
                    item: card.instance,
                });
            }
            GearButton::Unequip(slot) if self.pending.is_none() => {
                let mount = self.loadout(view)?;
                return mount.pieces.iter().any(|p| p.slot == slot).then_some(
                    GearAction::Unequip {
                        mount: mount.instance,
                        slot,
                    },
                );
            }
            GearButton::Equip | GearButton::Unequip(_) => {}
        }
        None
    }
}

fn request(
    session: &mut Session,
    link: &mut Link,
    game: &GameCatalog,
    revision: u64,
    action: GearAction,
) -> bool {
    let now = session.clock.elapsed();
    let Some(message) = session.sync.prepare_mount_gear(revision, action, now) else {
        return false;
    };
    let Some(connection) = link.0.as_mut() else {
        return false;
    };
    send(&mut session.sync, &game.0, connection, &message, now);
    true
}

/// A new confirmed view or a refusal without one ends the pending request.
fn settle(state: &mut GearUi, frame: &GameFrame, now: Duration) {
    let changed = match (&state.previous, &frame.gear) {
        (Some(a), Some(b)) => !Arc::ptr_eq(a, b),
        (None, None) => false,
        _ => true,
    };
    if changed {
        state.previous = frame.gear.clone();
        state.pending = None;
        state.refused = None;
        state.dirty = true;
        if let Some(view) = &frame.gear {
            if usize::from(state.mount) >= view.mounts.len() {
                state.mount = 0;
            }
            if state
                .piece
                .is_some_and(|p| view.bag.iter().all(|c| c.instance != p))
            {
                state.piece = None;
            }
        }
    }
    if state.pending.is_some()
        && let Some(code) = frame.gear_result.filter(|c| *c != ResultCode::Accepted)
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
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    city: Res<'w, city::ServiceContext>,
    settings: Res<'w, super::settings::SettingsState>,
    bag: ResMut<'w, hunter_bag::HunterBagState>,
    targets: Query<
        'w,
        's,
        (
            &'static GearButton,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
        ),
    >,
    assets: Res<'w, AssetServer>,
    font: Res<'w, super::i18n::UiFont>,
    root: Single<'w, 's, Entity, With<Root>>,
}

pub(super) fn update(
    mut commands: Commands,
    mut ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut state: ResMut<GearUi>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
) {
    let open = ui.city.handler(&game) == city::Handler::Gear;
    let arrived = open && !state.open;
    if open != state.open {
        state.open = open;
        state.refused = None;
        state.dirty = true;
        if !open {
            state.pending = None;
        }
    }
    let now = session.clock.elapsed();
    settle(&mut state, &frame, now);
    // Ask on arrival: the view is the authority's, never a cached one.
    if state.open
        && state.pending.is_none()
        && (arrived || frame.gear.is_none())
        && state.refused.is_none()
        && request(&mut session, &mut link, &game, 0, GearAction::Inspect)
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
        let view = frame.gear.as_deref();
        if let Some(action) = pressed.and_then(|b| state.press(b, view))
            && let Some(revision) = view.map(|v| v.revision)
            && request(&mut session, &mut link, &game, revision, action)
        {
            state.pending = Some(now);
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

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_protocol::{GEAR_IN_BAG, GEAR_INSTALLED, GearMods, NaturalStats};

    fn card(slot: u8, mods: GearMods, durability: u16, place: u8) -> GearCard {
        GearCard {
            instance: [slot + place * 8; 16],
            item_id: "piece".into(),
            slot,
            visual: 1,
            place,
            mount: if place == GEAR_INSTALLED { 7 } else { 0 },
            upgrade: 0,
            durability,
            max_durability: 200,
            repairs: 0,
            mods,
            bound: false,
            origin: 3,
            maker: "#1".into(),
            made_unix: 0,
            fits: 1,
        }
    }

    #[test]
    fn eco05_the_comparison_swaps_the_slot_and_ignores_broken_pieces() {
        let saddle = GearMods {
            hp: 10,
            damage: 0,
            defense: 2,
            speed_bps: 0,
        };
        let barding = GearMods {
            hp: 15,
            damage: 0,
            defense: 12,
            speed_bps: -300,
        };
        let mount = MountLoadout {
            instance: 7,
            mount_ref: 3,
            natural: NaturalStats {
                max_hp: 250,
                damage: 35,
                defense: 20,
                step_cm: 15,
            },
            pieces: vec![
                card(0, saddle, 200, GEAR_INSTALLED),
                card(2, barding, 0, GEAR_INSTALLED),
            ],
        };
        let (now, none) = compare(&mount, None);
        assert_eq!(
            (now.max_hp, now.defense, now.step_cm),
            (260, 22, 15),
            "broken: no bonus"
        );
        assert!(none.is_none());
        // A whole barding replaces the broken one in the body slot; the saddle stays.
        let fresh = card(2, barding, 200, GEAR_IN_BAG);
        let (_, after) = compare(&mount, Some(&fresh));
        let after = after.unwrap();
        assert_eq!((after.max_hp, after.defense, after.step_cm), (275, 34, 14));
    }
}
