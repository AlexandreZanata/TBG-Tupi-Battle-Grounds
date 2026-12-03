//! Resolve durable mount state into the public compact IDs and private options.

use super::super::Owner;
use crate::persistence::customization::{MountState, Reply, Status};
use std::collections::BTreeMap;
use tbg_world_backend::ids::Uuid128;
use tbg_world_core::{EntityHandle, content::MountCustomizationCatalog};
use tbg_world_protocol::{
    MAX_MOUNT_OPTIONS, MountCustomizationView, MountItemOption, MountResult, MountSkinOption,
    MountStyle,
};

pub(in crate::runtime) fn style(
    catalog: &MountCustomizationCatalog,
    state: &MountState,
) -> MountStyle {
    let lookup = |id: &Option<String>| {
        id.as_ref()
            .and_then(|id| catalog.skins.iter().find(|def| def.id == *id))
            .map_or(0, |def| def.ordinal)
    };
    let mut style = MountStyle {
        skin: lookup(&state.skin),
        saddle_skin: lookup(&state.saddle_skin),
        revision: state.revision,
        ..MountStyle::default()
    };
    for equipped in &state.equipment {
        if let Some(def) = catalog.item(&equipped.item) {
            match equipped.slot as usize {
                0 => style.saddle = def.ordinal,
                slot @ 1..=5 => style.gear[slot - 1] = def.ordinal,
                _ => {}
            }
        }
    }
    style
}

pub(super) fn private_view(
    catalog: &MountCustomizationCatalog,
    form: &str,
    client_seq: u64,
    mount_ref: u16,
    reply: Reply,
) -> MountCustomizationView {
    let mut items = BTreeMap::new();
    for item in &reply.bag {
        if let Some(def) = catalog.item(&item.item)
            && catalog.fits(def, form)
            && let Some(id) = item
                .instance
                .as_ref()
                .and_then(|id| Uuid128::parse_hyphenated(id).ok())
        {
            items.entry(def.ordinal).or_insert(MountItemOption {
                definition: def.ordinal,
                instance: id.0,
            });
        }
    }
    let mut skins: Vec<_> = catalog
        .skins
        .iter()
        .filter(|skin| catalog.skin_fits(skin, form))
        .map(|skin| MountSkinOption {
            definition: skin.ordinal,
            unlocked: reply.skins.contains(&skin.id),
            has_token: reply
                .bag
                .iter()
                .any(|item| item.item == skin.token_item && item.quantity > 0),
        })
        .collect();
    skins.sort_unstable_by_key(|skin| skin.definition);
    let status = match reply.status {
        Status::Ready => MountResult::Ready,
        Status::Applied => MountResult::Applied,
        Status::Stale => MountResult::Stale,
        Status::Conflict => MountResult::Conflict,
        Status::Invalid => MountResult::Invalid,
        Status::Unavailable => MountResult::Unavailable,
        Status::ItemUnavailable => MountResult::ItemUnavailable,
        Status::InventoryFull => MountResult::InventoryFull,
        Status::SkinLocked => MountResult::SkinLocked,
        Status::AlreadyUnlocked => MountResult::AlreadyUnlocked,
        Status::Level => MountResult::Level,
        Status::Incompatible => MountResult::Incompatible,
        Status::Restricted => MountResult::Restricted,
    };
    MountCustomizationView {
        client_seq,
        mount_ref,
        status,
        style: style(catalog, &reply.state),
        items: items.into_values().take(MAX_MOUNT_OPTIONS).collect(),
        skins,
    }
}

pub(in crate::runtime) fn public_styles(owner: &Owner) -> BTreeMap<EntityHandle, MountStyle> {
    let mut styles = BTreeMap::new();
    for resident in owner
        .residents
        .values()
        .filter(|resident| !resident.customization.is_empty())
    {
        if let Some(region) = owner.world.region(resident.handle.region)
            && let Some(key) = region.active_mount_key(resident.handle)
            && let Some(style) = resident
                .customization
                .get(key)
                .filter(|style| style.customized())
            && let Ok(actor) = region.entity_view(resident.handle)
        {
            if actor.content.kind == tbg_world_core::content::DefinitionKind::Mount {
                styles.insert(resident.handle, *style);
            }
            if let Some(parked) = actor.parked_mount {
                styles.insert(parked, *style);
            }
        }
    }
    styles
}
