//! Resolve durable per-individual mount styles into compact public IDs and private skin options.

use std::collections::BTreeMap;

use tbg_world_core::{
    EntityHandle,
    content::{DefinitionKind, MountCustomizationCatalog},
};
use tbg_world_protocol::{
    MAX_MOUNT_SKINS, MountCustomizationView, MountResult, MountSkinOption, MountStyle,
};

use super::super::Owner;
use crate::persistence::customization::{MountState, Reply, Status};

pub(in crate::runtime) fn style(
    catalog: &MountCustomizationCatalog,
    state: &MountState,
) -> MountStyle {
    let lookup = |id: &Option<String>| {
        id.as_ref()
            .and_then(|id| catalog.skins.iter().find(|def| def.id == *id))
            .map_or(0, |def| def.ordinal)
    };
    MountStyle {
        skin: lookup(&state.skin),
        saddle_skin: lookup(&state.saddle_skin),
        revision: state.revision,
    }
}

pub(super) fn private_view(
    catalog: &MountCustomizationCatalog,
    form: &str,
    client_seq: u64,
    mount_instance_id: u64,
    reply: Reply,
) -> MountCustomizationView {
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
        .take(MAX_MOUNT_SKINS)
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
        Status::SkinLocked => MountResult::SkinLocked,
        Status::AlreadyUnlocked => MountResult::AlreadyUnlocked,
        Status::Incompatible => MountResult::Incompatible,
        Status::Restricted => MountResult::Restricted,
    };
    MountCustomizationView {
        client_seq,
        mount_instance_id,
        status,
        style: style(catalog, &reply.state),
        skins,
    }
}

/// Active public cosmetic finishes for every visible mounted or parked dinosaur in the world.
pub(in crate::runtime) fn public_styles(owner: &Owner) -> BTreeMap<EntityHandle, (u16, u16)> {
    let mut styles = BTreeMap::new();
    for resident in owner
        .residents
        .values()
        .filter(|resident| !resident.customization.is_empty())
    {
        if let Some(region) = owner.world.region(resident.handle.region)
            && let Some(instance_id) = region.selected_mount(resident.handle)
            && let Some(style) = resident
                .customization
                .get(&instance_id)
                .filter(|style| style.customized())
            && let Ok(actor) = region.entity_view(resident.handle)
        {
            let pair = (style.skin, style.saddle_skin);
            if actor.content.kind == DefinitionKind::Mount {
                styles.insert(resident.handle, pair);
            }
            if let Some(parked) = actor.parked_mount {
                styles.insert(parked, pair);
            }
        }
    }
    styles
}
