//! Admit per-individual cosmetic mount customization requests and deliver committed views (ADR-0055).

mod projection;

use std::collections::BTreeMap;

use tbg_world_core::{
    RegionState,
    content::{Catalog, MountCustomizationCatalog, MountSkinTarget},
};
use tbg_world_protocol::{
    MountAction, MountCustomizationView, MountIntent, MountResult, MountStyle, ResultCode,
    ServerMsg,
};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

use super::{
    CloseReason, Owner, Resident, detach,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{Database, StorageError, customization as store};

pub(super) use projection::public_styles;

type Reply = Result<store::Reply, StorageError>;

enum Completion {
    Command(oneshot::Receiver<Reply>),
    Rejected(MountResult),
}

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    mount_instance_id: u64,
    form: String,
    receiver: Completion,
}

impl Pending {
    pub(super) fn start(
        db: &Database,
        session: &SessionState,
        region: &RegionState,
        catalog: &Catalog,
        input: QueuedInput,
        intent: MountIntent,
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let actor = session.lease.entity();
        let Some(form) = region.owned_mount_form(actor, intent.mount_instance_id) else {
            return Err((input, ResultCode::RuleRejected));
        };
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        let Ok(character) = i64::try_from(session.lease.character().get()) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let Ok(mount_instance_id) = i64::try_from(intent.mount_instance_id) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let request = prepare(
            catalog.mount().customization(),
            &form,
            region.can_customize_mount(actor),
            intent,
        );
        let receiver = match request {
            Ok(action) => match db.try_customization(store::Request {
                character,
                mount_instance_id,
                action,
            }) {
                Ok(receiver) => Completion::Command(receiver),
                Err(_) => return Err((input, ResultCode::Busy)),
            },
            Err(reason) => Completion::Rejected(reason),
        };
        Ok(Self {
            input,
            slot,
            mount_instance_id: intent.mount_instance_id,
            form,
            receiver,
        })
    }

    fn result(&mut self) -> Option<Result<Reply, MountResult>> {
        match &mut self.receiver {
            Completion::Rejected(reason) => Some(Err(*reason)),
            Completion::Command(rx) => match rx.try_recv() {
                Ok(result) => Some(Ok(result)),
                Err(oneshot::error::TryRecvError::Empty) => None,
                Err(oneshot::error::TryRecvError::Closed) => {
                    Some(Ok(Err(StorageError::UnknownOutcome)))
                }
            },
        }
    }
}

fn prepare(
    catalog: &MountCustomizationCatalog,
    form: &str,
    allowed: bool,
    intent: MountIntent,
) -> Result<store::Action, MountResult> {
    if matches!(intent.action, MountAction::Browse) {
        return Ok(store::Action::View);
    }
    let (change, compatible) = change(catalog, form, intent.action)?;
    let denial = if !allowed {
        Some(store::Status::Restricted)
    } else {
        (!compatible).then_some(store::Status::Incompatible)
    };
    Ok(store::Action::Change {
        operation: u128::from_be_bytes(intent.operation),
        revision: intent.revision,
        change,
        denial,
    })
}

fn change(
    catalog: &MountCustomizationCatalog,
    form: &str,
    action: MountAction,
) -> Result<(store::Change, bool), MountResult> {
    use store::Change;
    let fit = |ordinal, target| -> Result<(Option<String>, bool), MountResult> {
        if ordinal == 0 {
            return Ok((None, true));
        }
        let skin = catalog.skin(ordinal).ok_or(MountResult::Invalid)?;
        let compatible = skin.target == target && catalog.skin_fits(skin, form);
        Ok((Some(skin.id.clone()), compatible))
    };
    Ok(match action {
        MountAction::Browse => return Err(MountResult::Invalid),
        MountAction::ApplySkin(ordinal) => {
            let (skin, compatible) = fit(ordinal, MountSkinTarget::Body)?;
            (Change::Skin { skin }, compatible)
        }
        MountAction::ApplySaddleSkin(ordinal) => {
            let (skin, compatible) = fit(ordinal, MountSkinTarget::Saddle)?;
            (Change::SaddleSkin { skin }, compatible)
        }
        MountAction::UnlockSkin(ordinal) => {
            let skin = catalog.skin(ordinal).ok_or(MountResult::Invalid)?;
            let change = Change::Unlock {
                skin: skin.id.clone(),
                item: skin.token_item.clone(),
            };
            (change, catalog.skin_fits(skin, form))
        }
        MountAction::RestoreDefaults => (Change::Restore, true),
    })
}

impl Owner {
    pub(super) fn finish_customization(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            let Some(result) = resident
                .customization_pending
                .as_mut()
                .and_then(Pending::result)
            else {
                continue;
            };
            let Some(pending) = resident.customization_pending.take() else {
                continue;
            };
            let catalog = self.catalog.mount().customization();
            let view = finalize(
                resident,
                pending.input.seq.get(),
                pending.mount_instance_id,
                &pending.form,
                catalog,
                result,
            );
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if pending.input.session != session.lease.binding() {
                continue;
            }
            let reply = if view.is_some() {
                ResultCode::Accepted
            } else {
                ResultCode::Busy
            };
            let sent = view.is_none_or(|view| {
                session.send(ServerMsg::MountCustomization(view), pending.slot, now)
            });
            if !sent || !session.resolve(pending.input, Operation::Resolve(reply), reply, now) {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }
}

fn finalize(
    resident: &mut Resident,
    seq: u64,
    mount_instance_id: u64,
    form: &str,
    catalog: &MountCustomizationCatalog,
    result: Result<Reply, MountResult>,
) -> Option<MountCustomizationView> {
    let current = resident
        .customization
        .get(&mount_instance_id)
        .copied()
        .unwrap_or(MountStyle {
            revision: 1,
            ..Default::default()
        });
    match result {
        Ok(Ok(reply)) => {
            let view = projection::private_view(catalog, form, seq, mount_instance_id, reply);
            if view.style.revision >= current.revision {
                if view.style.customized() || view.style.revision > 1 {
                    resident.customization.insert(mount_instance_id, view.style);
                } else {
                    resident.customization.remove(&mount_instance_id);
                }
            }
            Some(view)
        }
        Ok(Err(_)) => None,
        Err(status) => Some(MountCustomizationView {
            client_seq: seq,
            mount_instance_id,
            status,
            style: current,
            skins: Vec::new(),
        }),
    }
}

pub(super) fn restore(
    catalog: &MountCustomizationCatalog,
    saved: Vec<store::MountState>,
) -> BTreeMap<u64, MountStyle> {
    saved
        .into_iter()
        .map(|row| {
            let style = projection::style(catalog, &row);
            (row.mount_instance_id, style)
        })
        .collect()
}
