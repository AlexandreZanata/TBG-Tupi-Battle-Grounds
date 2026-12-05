//! Retain cosmetic selections across region changes and resolve their bounded database writes in order.

use super::{
    CloseReason, Owner, detach,
    session::{Operation, QueuedInput},
};
use crate::persistence::{
    Database, StorageError,
    accounts::{Reply, Request, StoredIdentity, appearance_id},
};
use std::time::Duration;
use tbg_world_core::CharacterId;
use tbg_world_protocol::ResultCode;
use tokio::{sync::oneshot, time::Instant};

struct Pending {
    input: QueuedInput,
    slot: u8,
    credential: [u8; 32],
    result: oneshot::Receiver<Result<Reply, StorageError>>,
}
pub(super) struct AppearanceState {
    slot: u8,
    credential: Option<[u8; 32]>,
    /// ADR-0044: the permanent recipe. Once held, rows show the custom ordinal and the legacy
    /// slot can no longer change.
    custom: Option<StoredIdentity>,
    next: Instant,
    pending: Option<Pending>,
}
pub(super) enum Started {
    Pending,
    Immediate(QueuedInput, ResultCode),
}
impl AppearanceState {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            slot: 0,
            credential: None,
            custom: None,
            next: now,
            pending: None,
        }
    }
    pub(super) fn attach(
        &mut self,
        slot: u8,
        credential: Option<[u8; 32]>,
        custom: Option<StoredIdentity>,
    ) {
        if credential.is_some() || self.credential.is_some() {
            self.slot = slot;
        }
        self.credential = credential;
        // A recorded identity is permanent: a reattach never drops one the resident holds.
        self.custom = custom.or(self.custom);
    }
    pub(super) fn snapshot(&self, now: Instant) -> (u8, Option<[u8; 32]>, u64) {
        (
            self.slot,
            self.credential,
            self.next.saturating_duration_since(now).as_millis() as u64,
        )
    }
    pub(super) fn restored(
        slot: u8,
        credential: Option<[u8; 32]>,
        cooldown: u64,
        custom: Option<StoredIdentity>,
        now: Instant,
    ) -> Option<Self> {
        (slot < 3 && cooldown <= 1000).then_some(Self {
            slot,
            credential,
            custom,
            next: now + Duration::from_millis(cooldown),
            pending: None,
        })
    }
    pub(super) fn custom(&self) -> Option<StoredIdentity> {
        self.custom
    }
    pub(super) fn wire(&self) -> u8 {
        let ordinal = match self.custom {
            Some(_) => tbg_world_protocol::APPEARANCE_CUSTOM,
            None => self.slot,
        };
        ordinal
            | if self.credential.is_none() {
                tbg_world_protocol::LOCAL_APPEARANCE_PREFERENCE
            } else {
                0
            }
    }
    pub(super) fn pending(&self) -> bool {
        self.pending.is_some()
    }
    pub(super) fn select(
        &mut self,
        db: &Database,
        character: CharacterId,
        slot: u8,
        now: Instant,
        input: QueuedInput,
    ) -> Started {
        let Some(id) = appearance_id(slot) else {
            return Started::Immediate(input, ResultCode::InvalidIntent);
        };
        // ADR-0044: a custom look is permanent; the legacy picker no longer applies.
        if self.custom.is_some() {
            return Started::Immediate(input, ResultCode::RuleRejected);
        }
        if self.slot == slot {
            return Started::Immediate(input, ResultCode::Accepted);
        }
        if now < self.next {
            return Started::Immediate(input, ResultCode::Busy);
        }
        self.next = now + Duration::from_secs(1);
        let Some(credential) = self.credential else {
            self.slot = slot;
            return Started::Immediate(input, ResultCode::Accepted);
        };
        let Ok(character) = i64::try_from(character.get()) else {
            return Started::Immediate(input, ResultCode::InvalidIntent);
        };
        let req = Request::Appearance {
            session: credential,
            character,
            appearance: id.to_owned(),
        };
        match db.try_account(req) {
            Ok(result) => {
                self.pending = Some(Pending {
                    input,
                    slot,
                    credential,
                    result,
                });
                Started::Pending
            }
            Err(_) => Started::Immediate(input, ResultCode::Busy),
        }
    }
    fn finish(&mut self) -> Option<(QueuedInput, ResultCode)> {
        let result = match self.pending.as_mut()?.result.try_recv() {
            Ok(Ok(Reply::Done)) => ResultCode::Accepted,
            Ok(Ok(Reply::Denied)) => ResultCode::RuleRejected,
            Err(oneshot::error::TryRecvError::Empty) => return None,
            _ => ResultCode::Busy,
        };
        let work = self.pending.take()?;
        if result == ResultCode::Accepted && self.credential == Some(work.credential) {
            self.slot = work.slot;
        }
        Some((work.input, result))
    }
}
impl Owner {
    pub(super) fn finish_appearances(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            let Some((input, result)) = resident.appearance.finish() else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if input.session == session.lease.binding()
                && !session.resolve(input, Operation::Resolve(result), result, now)
            {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}
