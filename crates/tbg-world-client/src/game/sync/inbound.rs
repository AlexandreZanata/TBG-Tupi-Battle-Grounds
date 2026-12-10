//! Server control-plane message handlers, receipt accounting, and stalled-view recovery.

use std::time::Duration;

use tbg_world_core::{RegionId, content::Catalog};
use tbg_world_protocol::{
    IntentResult, RegionBegin, ResultCode, RewardNotice, RewardPhase, TransferNotice,
    TransferPhase, WireError,
};

use super::types::{ATTACK_RETRY_TICKS, SyncError, VIEW_STALE};
use super::{ClientStatus, ClientSync};

impl ClientSync {
    pub(super) fn begin(
        &mut self,
        catalog: &Catalog,
        begin: RegionBegin,
        now: Duration,
    ) -> Result<(), SyncError> {
        if matches!(self.status, ClientStatus::Connecting) {
            return Err(SyncError::UnexpectedControl);
        }
        if RegionId::new(begin.region_id)
            .and_then(|id| catalog.region_by_id(id))
            .is_none()
        {
            return Err(SyncError::UnsupportedRegion);
        }
        let from = self
            .view
            .region()
            .and_then(|region| RegionId::new(region.region_id));
        match self.view.begin(begin) {
            Ok(()) => {}
            Err(WireError::StaleView) => return Ok(()),
            Err(_) => return Err(SyncError::UnexpectedControl),
        }
        // Remember how this region began before the passage notice is cleared below.
        let mut seam_offset = None;
        if let Some(to) = RegionId::new(begin.region_id) {
            let after_pending = self.passage.is_some_and(|notice| {
                notice.phase == TransferPhase::Pending
                    && notice.destination_region_id == begin.region_id
            });
            if after_pending {
                seam_offset =
                    from.and_then(|from| super::super::road_crossing::offset(catalog, from, to));
            }
            if from != Some(to) || after_pending {
                let seq = self
                    .arrival
                    .map_or(1, |arrival| arrival.seq.wrapping_add(1));
                self.arrival = Some(super::super::Arrival {
                    seq,
                    from,
                    to,
                    after_pending,
                });
            }
        }
        // ADR-0047: the authority resends every custom look after each region begin.
        self.appearances.clear();
        self.climate.change_region();
        self.attires.clear();
        self.forage = None;
        self.vault = None;
        self.market = None;
        self.workshop = None;
        self.gear = None;
        self.mount_customization = None;
        self.mount_styles.clear();
        self.last_customization = None;
        self.customization_result = None;
        self.wanted = None;
        self.player_identities = None;
        self.pending_moves.clear();
        self.last_sample_step = None;
        self.held = (
            tbg_world_core::Direction::NEUTRAL,
            tbg_world_core::Pace::Walk,
        );
        self.baseline_stamina = 0;
        self.stamina = None;
        self.lead = Default::default();
        self.still = false;
        self.motion = self.motion.zip(seam_offset).map(|(mut motion, shift)| {
            motion.rebase(shift);
            motion
        });
        self.tracks.clear();
        self.anchor = None;
        self.server_tick = None;
        self.last_snapshot_at = None;
        self.outstanding_resync = None;
        self.passage = None;
        self.target = None;
        self.sent_aim = None;
        self.last_attack = None;
        self.attack_result = None;
        self.attack_ready_tick = 0;
        self.attack_retry_tick = 0;
        self.not_ready_since.get_or_insert(now);
        self.status = ClientStatus::AwaitingBaseline;
        Ok(())
    }

    pub(super) fn passage_notice(
        &mut self,
        catalog: &Catalog,
        notice: TransferNotice,
        now: Duration,
    ) -> Result<(), SyncError> {
        if self.view.region().map(|region| region.region_epoch) != Some(notice.source_epoch) {
            return Ok(());
        }
        if RegionId::new(notice.destination_region_id)
            .and_then(|id| catalog.region_by_id(id))
            .is_none()
        {
            return Err(SyncError::UnsupportedRegion);
        }
        self.passage = Some(notice);
        self.passage_notice_seq = self.passage_notice_seq.wrapping_add(1);
        if notice.phase == TransferPhase::Pending {
            // The authority fenced the character and dropped its held direction.
            self.pending_moves.clear();
            self.held = (
                tbg_world_core::Direction::NEUTRAL,
                tbg_world_core::Pace::Walk,
            );
            if let Some(motion) = &mut self.motion {
                motion.correct(motion.baseline, now);
                motion.stop_stride();
            }
        }
        Ok(())
    }

    pub(super) fn reward_notice(&mut self, notice: RewardNotice) -> Result<(), SyncError> {
        let Some((balance, revision)) = self.wallet else {
            return Err(SyncError::UnexpectedControl);
        };
        if let RewardPhase::Committed(receipt) = notice.phase {
            if receipt.revision_after == revision && receipt.balance_after != balance {
                return Err(SyncError::UnexpectedControl);
            }
            if receipt.revision_after > revision {
                self.wallet = Some((receipt.balance_after, receipt.revision_after));
            }
        }
        self.reward = Some(notice);
        Ok(())
    }

    pub(super) fn receipt(
        &mut self,
        catalog: &Catalog,
        result: IntentResult,
        now: Duration,
    ) -> Result<(), SyncError> {
        if result.client_seq <= self.last_receipt {
            return Ok(());
        }
        let covered = self.last_receipt.max(self.resolved_by_view);
        if result.client_seq >= self.sequence.next_expected()
            || result.client_seq > covered.saturating_add(1)
        {
            return Err(SyncError::InvalidSequence);
        }
        self.last_receipt = result.client_seq;
        if self.last_attack == Some(result.client_seq) {
            self.attack_result = Some(result.result_code);
            if result.result_code != ResultCode::Accepted {
                self.attack_retry_tick = self.server_tick.unwrap_or(0) + ATTACK_RETRY_TICKS;
            }
        }
        if self.last_market == Some(result.client_seq) {
            self.market_result = Some(result.result_code);
        }
        if self.last_craft == Some(result.client_seq) {
            self.craft_result = Some(result.result_code);
        }
        if self.last_outfit == Some(result.client_seq) {
            self.outfit_result = Some(result.result_code);
        }
        if self.last_gear == Some(result.client_seq) {
            self.gear_result = Some(result.result_code);
        }
        if self.last_customization == Some(result.client_seq) {
            self.customization_result = Some(result.result_code);
        }
        if self.last_ranch == Some(result.client_seq) {
            self.ranch_result = Some(result.result_code);
        }
        if self.last_life == Some(result.client_seq) {
            self.life_result = Some(result.result_code);
        }
        self.outstanding.retain(|seq| *seq != result.client_seq);
        if result.result_code != ResultCode::Accepted {
            if self.outstanding_resync == Some(result.client_seq) {
                self.outstanding_resync = None;
            }
            let pending = self.pending_moves.len();
            self.pending_moves
                .retain(|movement| movement.seq != result.client_seq);
            if self.pending_moves.len() != pending {
                self.reconcile(catalog, now);
                if self.pending_moves.is_empty()
                    && let Some(motion) = &mut self.motion
                {
                    motion.stop_stride();
                }
            }
        }
        Ok(())
    }

    pub(super) fn view_stalled(&self, now: Duration) -> bool {
        matches!(self.status, ClientStatus::Active)
            && self
                .last_snapshot_at
                .is_some_and(|since| now.saturating_sub(since) >= VIEW_STALE)
    }

    pub(super) fn request_recovery(&mut self, now: Duration) {
        self.not_ready_since.get_or_insert(now);
        self.status = ClientStatus::ResyncPending;
    }
}
