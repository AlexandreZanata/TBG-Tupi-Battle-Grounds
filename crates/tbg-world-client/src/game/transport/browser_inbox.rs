//! Retains browser callback times and the initial playable view across a slow render frame.

use super::{CloseCause, Event, Inbox};
use std::collections::VecDeque;
use tbg_world_protocol::{ServerMsg, Snapshot};
use web_time::Instant;

// JavaScript can give consecutive callbacks the same reduced-precision timestamp.
type Arrival = (Instant, u64);

#[derive(Default)]
pub(super) struct BrowserInbox {
    pub(super) queue: Inbox,
    controls: VecDeque<Arrival>,
    received: u64,
    // One baseline for synchronization, one replaceable view for presentation.
    baseline: Option<(Arrival, Snapshot)>,
    need_baseline: bool,
    newest_at: Option<Arrival>,
}

impl BrowserInbox {
    pub(super) fn receive(&mut self, bytes: &[u8], at: Instant) -> Result<(), CloseCause> {
        self.received += 1;
        let arrival = (at, self.received);
        let previous_epoch = self.queue.region_epoch;
        let previous_seq = self.queue.latest.as_ref().map(|s| s.view_seq);
        let controls = self.queue.reliable.len();
        self.queue.receive(bytes)?;
        if self.queue.reliable.len() != controls {
            self.controls.push_back(arrival);
            if self.queue.region_epoch != previous_epoch {
                self.baseline = None;
                self.need_baseline = true;
                self.newest_at = None;
            }
            return Ok(());
        }
        if self.queue.latest.as_ref().map(|s| s.view_seq) != previous_seq {
            if self.need_baseline {
                self.need_baseline = false;
                self.baseline = self.queue.latest.take().map(|view| (arrival, view));
            } else {
                self.newest_at = Some(arrival);
            }
        }
        Ok(())
    }

    pub(super) fn poll(&mut self) -> Option<(Event, Instant)> {
        // A control received after a baseline must not expire readiness before
        // that earlier baseline is tested.
        let control_at = self.controls.front().copied();
        if self.queue.ended.is_none() {
            if self
                .baseline
                .as_ref()
                .is_some_and(|(time, _)| control_at.is_none_or(|c| c > *time))
                && let Some(((at, _), view)) = self.baseline.take()
            {
                return Some((Event::Message(ServerMsg::Snapshot(view)), at));
            }
            if self
                .newest_at
                .is_some_and(|at| control_at.is_none_or(|c| c > at))
                && self.baseline.is_none()
                && let Some(view) = self.queue.latest.take()
            {
                return self
                    .newest_at
                    .take()
                    .map(|(at, _)| (Event::Message(ServerMsg::Snapshot(view)), at));
            }
        }
        let event = self.queue.poll()?;
        let at = self
            .controls
            .pop_front()
            .map_or_else(Instant::now, |(at, _)| at);
        Some((event, at))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{
        ClientStatus,
        sync::{
            ClientSync,
            tests::{fixture_catalog, ms, row, snapshot},
        },
    };
    use tbg_world_protocol::{RegionBegin, Welcome, encode_server};

    #[test]
    fn browser_readiness_distinguishes_a_late_frame_from_a_late_baseline() {
        let catalog = fixture_catalog();
        let start = Instant::now();
        for first_ms in [120, 2010] {
            let mut inbox = BrowserInbox::default();
            let mut post = |time, message| {
                inbox
                    .receive(&encode_server(&message).unwrap(), start + ms(time))
                    .unwrap();
            };
            post(
                0,
                ServerMsg::Welcome(Welcome {
                    session_generation: 1,
                    world_id: 1,
                    character_id: 1,
                    wallet_balance: 0,
                    wallet_revision: 1,
                    nameplate_colors: tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB,
                }),
            );
            post(
                10,
                ServerMsg::RegionBegin(RegionBegin {
                    region_epoch: 1,
                    region_id: 1,
                    self_entity_id: 1,
                    self_entity_generation: 1,
                    begin_tick: 0,
                }),
            );
            let local = [row(1, 1, 0)];
            post(first_ms, ServerMsg::Snapshot(snapshot(1, 1, 1, &local)));
            post(3000, ServerMsg::Ping { nonce: 1 });
            post(3050, ServerMsg::Snapshot(snapshot(1, 2, 65, &local)));
            post(3100, ServerMsg::Snapshot(snapshot(1, 3, 66, &local)));
            let mut sync = ClientSync::new();
            let mut sequences = Vec::new();
            while let Some((Event::Message(message), received)) = inbox.poll() {
                if let ServerMsg::Snapshot(ref s) = message {
                    sequences.push(s.view_seq);
                }
                sync.receive(&catalog, message, received.duration_since(start))
                    .unwrap();
            }
            sync.advance(ms(3200));
            assert_eq!(sequences, vec![1, 3]);
            if first_ms == 120 {
                assert_eq!(sync.status(), ClientStatus::Active);
            } else {
                assert!(matches!(sync.status(), ClientStatus::Closed(_)));
            }
        }
    }
}
