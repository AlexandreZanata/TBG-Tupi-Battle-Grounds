//! Publish compact, change-only mount styles for the connection's current AOI.

use std::collections::BTreeMap;

use tbg_world_core::EntityHandle;
use tbg_world_protocol::{MAX_STYLE_ROWS, MountStyle, MountStyleRow, MountStyles, ServerMsg};
use tokio::time::Instant;

use super::SessionState;

impl SessionState {
    pub(in crate::runtime) fn publish_mount_styles(
        &mut self,
        visible: &BTreeMap<EntityHandle, MountStyle>,
        now: Instant,
    ) {
        if visible.is_empty() && self.mount_styles_sent.is_empty() {
            return;
        }
        // Clear departed entities before adding entrants so an AOI refresh never
        // grows the cache past the avatar budget, including across a hot handoff.
        let removed = self.mount_styles_sent.keys().filter_map(|&handle| {
            (!visible.contains_key(&handle) || !self.previous.contains(&handle))
                .then_some((handle, MountStyle::default()))
        });
        let changed = self.previous.iter().filter_map(|handle| {
            let style = *visible.get(handle)?;
            (self.mount_styles_sent.get(handle) != Some(&style)).then_some((*handle, style))
        });
        let selected: Vec<_> = removed.chain(changed).take(MAX_STYLE_ROWS).collect();
        if selected.is_empty() {
            return;
        }
        let Some(slot) = self.reserve_control() else {
            return;
        };
        let mut rows: Vec<_> = selected
            .iter()
            .map(|(handle, style)| MountStyleRow {
                entity_id: handle.id.get(),
                entity_generation: handle.generation.get(),
                style: *style,
            })
            .collect();
        rows.sort_unstable_by_key(|row| (row.entity_id, row.entity_generation));
        let reply = MountStyles {
            region_epoch: self.epoch.get(),
            rows,
        };
        if self.send(ServerMsg::MountStyles(reply), slot, now) {
            for (handle, style) in selected {
                if style.customized() {
                    self.mount_styles_sent.insert(handle, style);
                } else {
                    self.mount_styles_sent.remove(&handle);
                }
            }
        }
    }
}
