//! Wire 1.25: deliver the public names of the players in view to a connection that opted in.

use std::collections::BTreeMap;

use tbg_world_core::EntityHandle;
use tbg_world_protocol::{PlayerIdentities, PlayerIdentityRow, ServerMsg};
use tokio::time::Instant;

use super::{Look, SessionState};

const _: () =
    assert!(tbg_world_core::MAX_CHARACTERS_PER_REGION <= tbg_world_protocol::MAX_PLAYER_IDENTITIES);

impl SessionState {
    /// After a published view: send the names of the players it shows when they changed since
    /// the last list this connection received. Silent unless the WebSocket opted in.
    pub(in crate::runtime) fn publish_player_identities(
        &mut self,
        looks: &BTreeMap<EntityHandle, Look>,
        now: Instant,
    ) {
        if !self.wants_player_identities {
            return;
        }
        let current: Vec<_> = self
            .previous
            .iter()
            .filter_map(|&handle| Some((handle, looks.get(&handle)?.public.clone()?)))
            .collect();
        if self.identities_sent.as_ref() == Some(&current) {
            return;
        }
        let Some(slot) = self.reserve_control() else {
            return;
        };
        let rows = current
            .iter()
            .map(|(handle, identity)| PlayerIdentityRow {
                entity_id: handle.id.get(),
                generation: handle.generation.get(),
                display_name: identity.profile.display_name.clone(),
                player_id: identity.profile.player_id.clone(),
            })
            .collect();
        let view = PlayerIdentities {
            epoch: self.epoch.get(),
            rows,
        };
        if self.send(ServerMsg::PlayerIdentities(view), slot, now) {
            self.identities_sent = Some(current);
        }
    }
}
