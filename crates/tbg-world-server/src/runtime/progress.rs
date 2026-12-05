//! Durable experience of resident characters (ADR-0024, ADR-0031, ADR-0052): one
//! monotonic write per ledger (an individual, or a coat for legacy characters) whenever
//! the region's value passes the stored one.

use std::{collections::BTreeMap, time::Duration};

use tbg_world_core::{CharacterId, EntityHandle, MountLedger};
use tokio::sync::oneshot::{self, error::TryRecvError};
use tokio::time::Instant;

use crate::persistence::{Database, StorageError};

const RETRY_PERIOD: Duration = Duration::from_secs(1);

struct Flight {
    mount: MountLedger,
    experience: u32,
    receiver: oneshot::Receiver<Result<(), StorageError>>,
}

pub(crate) struct Progress {
    /// The value PostgreSQL holds for each ledger; a ledger without a row holds zero.
    saved: BTreeMap<MountLedger, u32>,
    flight: Option<Flight>,
    retry_at: Instant,
}

impl Progress {
    pub fn new(saved: impl IntoIterator<Item = (MountLedger, u32)>, now: Instant) -> Self {
        Self {
            saved: saved.into_iter().collect(),
            flight: None,
            retry_at: now,
        }
    }

    fn saved(&self, mount: &MountLedger) -> u32 {
        self.saved.get(mount).copied().unwrap_or(0)
    }

    /// True once no write is in flight and every mount's value is stored.
    pub(super) fn settled<'a>(
        &self,
        mut mounts: impl Iterator<Item = &'a (MountLedger, u32)>,
    ) -> bool {
        self.flight.is_none() && mounts.all(|(mount, experience)| self.saved(mount) == *experience)
    }

    /// Settle a finished write, then start one for the first mount the region is ahead on.
    pub fn sync(
        &mut self,
        db: &Database,
        character: CharacterId,
        handle: EntityHandle,
        mounts: &[(MountLedger, u32)],
        now: Instant,
    ) {
        if !self.land(now) || now < self.retry_at {
            return;
        }
        let Some((mount, experience)) = mounts
            .iter()
            .find(|(mount, experience)| *experience > self.saved(mount))
        else {
            return;
        };
        match db.try_record_experience(handle.world, character, mount.clone(), *experience) {
            Ok(receiver) => {
                self.flight = Some(Flight {
                    mount: mount.clone(),
                    experience: *experience,
                    receiver,
                })
            }
            Err(_) => self.retry_at = now + RETRY_PERIOD,
        }
    }

    /// Record the outcome of the write in flight; false while it is still pending.
    fn land(&mut self, now: Instant) -> bool {
        let Some(flight) = &mut self.flight else {
            return true;
        };
        match flight.receiver.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok(())) => self.confirm(),
            Ok(Err(_)) | Err(TryRecvError::Closed) => {
                self.flight = None;
                self.retry_at = now + RETRY_PERIOD;
            }
        }
        true
    }

    fn confirm(&mut self) {
        if let Some(flight) = self.flight.take() {
            let saved = self.saved.entry(flight.mount).or_insert(0);
            *saved = (*saved).max(flight.experience);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coat(key: &str) -> MountLedger {
        MountLedger::Coat(key.to_owned())
    }

    fn flight(mount: &str, experience: u32, outcome: Result<(), StorageError>) -> Flight {
        let (sender, receiver) = oneshot::channel();
        sender.send(outcome).ok();
        Flight {
            mount: coat(mount),
            experience,
            receiver,
        }
    }

    #[tokio::test]
    async fn adr0031_every_mount_settles_on_its_own_stored_value() {
        let now = Instant::now();
        let mut progress = Progress::new([(coat("starter-mount"), 120)], now);
        let starter = [(coat("starter-mount"), 120)];
        let both = [
            (coat("carnotaurus-forest"), 45),
            (coat("starter-mount"), 120),
        ];
        assert!(progress.settled(starter.iter()));
        assert!(
            progress.settled([(coat("ankylosaurus-moss"), 0), (coat("starter-mount"), 120)].iter()),
            "a mount that never earned anything needs no row"
        );
        assert!(
            !progress.settled(both.iter()),
            "another mount's unsaved gain keeps the character unsettled"
        );

        progress.flight = Some(flight("carnotaurus-forest", 45, Ok(())));
        assert!(!progress.settled(both.iter()), "a write is in flight");
        assert!(progress.land(now));
        assert!(progress.settled(both.iter()));
        assert_eq!(progress.saved(&coat("starter-mount")), 120);

        progress.flight = Some(flight(
            "carnotaurus-forest",
            60,
            Err(StorageError::Unavailable),
        ));
        assert!(progress.land(now));
        assert_eq!(
            progress.saved(&coat("carnotaurus-forest")),
            45,
            "a failed write stores nothing"
        );
        assert!(progress.retry_at > now);
    }
}
