//! Publish compact, change-only cosmetic mount styles for the connection's current AOI (ADR-0055).

use std::collections::BTreeMap;

use tbg_world_core::EntityHandle;
use tbg_world_protocol::{MAX_STYLE_ROWS, MountStyleRow, MountStyles, ServerMsg};
use tokio::time::Instant;

use super::SessionState;

impl SessionState {
    pub(in crate::runtime) fn publish_mount_styles(
        &mut self,
        visible: &BTreeMap<EntityHandle, (u16, u16)>,
        now: Instant,
    ) {
        if visible.is_empty() && self.mount_styles_sent.is_empty() {
            return;
        }
        // Clear departed or reset entities first; newer generations for the same entity_id
        // overwrite clears so rows remain strictly ascending by entity_id.
        let mut by_id: BTreeMap<u64, (EntityHandle, (u16, u16), Option<EntityHandle>)> =
            BTreeMap::new();
        for &handle in self.mount_styles_sent.keys() {
            if !visible.contains_key(&handle) || self.previous.binary_search(&handle).is_err() {
                by_id.insert(handle.id.get(), (handle, (0, 0), Some(handle)));
            }
        }
        for &handle in &self.previous {
            let Some(&pair) = visible.get(&handle) else {
                continue;
            };
            if self.mount_styles_sent.get(&handle) != Some(&pair) {
                let replaced = by_id.get(&handle.id.get()).and_then(|(_, _, old)| *old);
                by_id.insert(handle.id.get(), (handle, pair, replaced));
            }
        }
        let selected: Vec<_> = by_id.into_values().take(MAX_STYLE_ROWS).collect();
        if selected.is_empty() {
            return;
        }
        let Some(slot) = self.reserve_control() else {
            return;
        };
        let rows: Vec<_> = selected
            .iter()
            .map(|(handle, (skin, saddle_skin), _)| MountStyleRow {
                entity_id: handle.id.get(),
                entity_generation: handle.generation.get(),
                skin: *skin,
                saddle_skin: *saddle_skin,
            })
            .collect();
        let reply = MountStyles {
            region_epoch: self.epoch.get(),
            rows,
        };
        if self.send(ServerMsg::MountStyles(reply), slot, now) {
            for (handle, pair, replaced) in selected {
                if let Some(old) = replaced {
                    self.mount_styles_sent.remove(&old);
                }
                if pair != (0, 0) {
                    self.mount_styles_sent.insert(handle, pair);
                } else {
                    self.mount_styles_sent.remove(&handle);
                }
            }
        }
    }
}
