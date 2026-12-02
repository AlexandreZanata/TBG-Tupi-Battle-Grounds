//! Durable experience of resident characters (ADR-0024): a monotonic write
//! whenever the region's value passes the stored one.

use std::time::Duration;

use tbg_world_core::{CharacterId, EntityHandle};
use tokio::sync::oneshot::{self, error::TryRecvError};
use tokio::time::Instant;

use crate::persistence::{Database, StorageError};

const RETRY_PERIOD: Duration = Duration::from_secs(1);

type Flight = (u32, oneshot::Receiver<Result<(), StorageError>>);

pub(crate) struct Progress {
    saved: u32,
    flight: Option<Flight>,
    retry_at: Instant,
}

impl Progress {
    pub fn new(saved: u32, now: Instant) -> Self {
        Self {
            saved,
            flight: None,
            retry_at: now,
        }
    }

    pub(super) fn settled(&self, experience: u32) -> bool {
        self.flight.is_none() && self.saved == experience
    }

    /// Settle a finished write, then start one if the region is ahead.
    pub fn sync(
        &mut self,
        db: &Database,
        character: CharacterId,
        handle: EntityHandle,
        experience: u32,
        now: Instant,
    ) {
        if let Some((value, receiver)) = &mut self.flight {
            match receiver.try_recv() {
                Ok(Ok(())) => {
                    self.saved = self.saved.max(*value);
                    self.flight = None;
                }
                Err(TryRecvError::Empty) => return,
                Ok(Err(_)) | Err(TryRecvError::Closed) => {
                    self.flight = None;
                    self.retry_at = now + RETRY_PERIOD;
                }
            }
        }
        if experience <= self.saved || now < self.retry_at {
            return;
        }
        match db.try_record_experience(handle.world, character, experience) {
            Ok(receiver) => self.flight = Some((experience, receiver)),
            Err(_) => self.retry_at = now + RETRY_PERIOD,
        }
    }
}
