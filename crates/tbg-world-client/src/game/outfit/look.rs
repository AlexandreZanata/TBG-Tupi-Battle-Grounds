//! ADR-0048 what the explorer's figure wears: the outfit, the outfit with one more piece, or a
//! whole set, on the local explorer's own recipe or its legacy look's preset.
use super::compare::occupied;
use crate::appearance::{Attire, wear::wear_catalog};
use crate::game::{GameFrame, Session, roster, settings::SettingsState};
use tbg_world_protocol::WearCard;

pub(super) fn attire<'a>(worn: impl Iterator<Item = &'a WearCard>) -> Attire {
    Attire::from_pieces(worn.filter_map(|card| {
        let item = wear_catalog().item(&card.item_id)?;
        Some((card.slot, item.wear.visual, card.dye))
    }))
}

/// Every piece of a set at its preferred slot, natural colour: a look, never an offer.
pub(super) fn whole_set(set: &str) -> Attire {
    Attire::from_pieces(
        wear_catalog()
            .items
            .iter()
            .filter(|item| item.wear.set.as_deref() == Some(set))
            .filter_map(|item| Some((*item.slots().first()?, item.wear.visual, 0))),
    )
}

/// The local explorer's recipe on the parametric body: its own, or its roster look's preset.
pub(super) fn local_look(
    frame: &GameFrame,
    session: &Session,
    settings: &SettingsState,
) -> Option<tbg_world_core::CharacterAppearance> {
    let local = frame.entities.iter().find(|entity| entity.local)?;
    let stored = session.sync.appearances().get(local.id, local.generation);
    roster::custom_look(local.appearance, stored)
        .or_else(|| roster::dressed_look(local.appearance, true, settings))
}

/// ADR-0048: the local explorer in its outfit with one more piece at that piece's preferred
/// slot (what it would take returns to the bag): the look of a product before it is made.
pub(in crate::game) fn trying_on(
    frame: &GameFrame,
    session: &Session,
    settings: &SettingsState,
    item_id: &str,
) -> Option<crate::game::hud::look_portrait::Dress> {
    let look = local_look(frame, session, settings)?;
    let item = wear_catalog().item(item_id)?;
    let slot = *item.slots().first()?;
    let taken = item.occupies(slot);
    let worn = frame
        .outfit
        .as_deref()
        .map_or(&[][..], |view| view.worn.as_slice());
    let kept = worn
        .iter()
        .filter(|card| occupied(card, card.slot).iter().all(|s| !taken.contains(s)));
    let mut dress = attire(kept);
    if let Some(worn) = dress.0.get_mut(usize::from(slot)) {
        worn.visual = item.wear.visual;
        worn.dye = 0;
    }
    Some((look, dress))
}
