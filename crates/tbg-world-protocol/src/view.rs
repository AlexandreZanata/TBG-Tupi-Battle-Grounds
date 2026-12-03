//! Track the ordered wire state a transport binding carries across frames.

use crate::{ClientMsg, RegionBegin, Snapshot, WireError};

/// Ingress sequence for one established connection binding. Replacing the
/// session starts a fresh tracker, while changing region view does not.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientSequence {
    next: u64,
}

impl Default for ClientSequence {
    fn default() -> Self {
        Self::new()
    }
}

impl ClientSequence {
    pub const fn new() -> Self {
        Self { next: 1 }
    }

    /// Continue an authenticated transport binding after its entire accepted prefix has settled.
    pub fn after_committed(watermark: u64) -> Option<Self> {
        watermark.checked_add(1).map(|next| Self { next })
    }

    pub const fn next_expected(&self) -> u64 {
        self.next
    }

    /// Admitting a wire sequence does not accept the underlying gameplay action.
    pub fn observe(&mut self, message: &ClientMsg) -> Result<(), WireError> {
        let seq = match message {
            ClientMsg::Intent(intent) => intent.client_seq,
            ClientMsg::Expansion(request) => request.client_seq,
            ClientMsg::Resync(resync) => resync.client_seq,
            ClientMsg::Hello(_) => return Err(WireError::UnexpectedMessage),
            ClientMsg::Pong { .. } => return Ok(()),
        };
        if seq != self.next {
            return Err(WireError::Sequence);
        }
        self.next = self.next.checked_add(1).ok_or(WireError::Sequence)?;
        Ok(())
    }
}

/// Client-side acceptance checks for complete views within one session.
/// It tracks only wire progress and does not retain old or pending snapshots.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ClientView {
    region: Option<RegionBegin>,
    last_view_seq: u64,
    last_tick: u64,
    last_applied_move_seq: u64,
    last_resolved_client_seq: u64,
}

impl ClientView {
    pub const fn region(&self) -> Option<&RegionBegin> {
        self.region.as_ref()
    }

    pub const fn last_view_seq(&self) -> u64 {
        self.last_view_seq
    }

    /// Observe an ordered reliable RegionBegin from the active connection.
    pub fn begin(&mut self, begin: RegionBegin) -> Result<(), WireError> {
        begin.validate()?;
        match self.region {
            None if begin.region_epoch != 1 => return Err(WireError::UnestablishedEpoch),
            Some(current) if begin.region_epoch <= current.region_epoch => {
                return Err(WireError::StaleView);
            }
            _ => {}
        }
        self.region = Some(begin);
        self.last_view_seq = 0;
        self.last_tick = begin.begin_tick;
        self.last_applied_move_seq = 0;
        Ok(())
    }

    /// Return success only if this entire snapshot may replace the current
    /// view. The catalog count is from the catalog admitted at handshake.
    pub fn accept(
        &mut self,
        snapshot: &Snapshot,
        public_definition_count: u16,
    ) -> Result<(), WireError> {
        snapshot.validate()?;
        let region = self.region.as_ref().ok_or(WireError::UnestablishedEpoch)?;
        if snapshot.region_epoch != region.region_epoch {
            return Err(WireError::UnestablishedEpoch);
        }
        self.check_progress(snapshot)?;
        snapshot.check_content_ordinals(public_definition_count)?;
        let self_row = snapshot
            .rows
            .binary_search_by_key(&region.self_entity_id, |row| row.entity_id)
            .map_err(|_| WireError::MissingSelf)?;
        if snapshot.rows[self_row].entity_generation != region.self_entity_generation {
            return Err(WireError::MissingSelf);
        }

        self.last_view_seq = snapshot.view_seq;
        self.last_tick = snapshot.server_tick;
        self.last_applied_move_seq = snapshot.last_applied_move_seq;
        self.last_resolved_client_seq = snapshot.last_resolved_client_seq;
        Ok(())
    }

    fn check_progress(&self, snapshot: &Snapshot) -> Result<(), WireError> {
        if snapshot.view_seq <= self.last_view_seq || snapshot.server_tick < self.last_tick {
            return Err(WireError::StaleView);
        }
        if snapshot.last_applied_move_seq < self.last_applied_move_seq
            || snapshot.last_resolved_client_seq < self.last_resolved_client_seq
        {
            return Err(WireError::InvalidWatermark);
        }
        Ok(())
    }
}
