//! Keep one private stable request in flight and reuse its operation ID on retry.

use std::time::Duration;

use tbg_world_protocol::{ClientMsg, MountAction, MountCustomizationView, MountResult};

use super::localize;
use crate::game::{GameCatalog, Link, Session, i18n::Locale, send};

const RESPONSE_DEADLINE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy)]
struct Operation {
    mount_ref: u16,
    action: MountAction,
    revision: u64,
    nonce: [u8; 16],
}

#[derive(Clone, Copy)]
struct Sent {
    sequence: u64,
    at: Duration,
}

#[derive(Default)]
pub(super) struct Requests {
    operation: Option<Operation>,
    sent: Option<Sent>,
    now: Duration,
    outcome: Option<MountResult>,
    retry_ready: bool,
}

impl Requests {
    pub fn outstanding(&self) -> bool {
        self.operation.is_some()
    }

    pub fn changing(&self) -> bool {
        self.operation
            .is_some_and(|op| op.action != MountAction::Browse)
    }

    pub fn timed_out(&self) -> bool {
        self.retry_ready
            || self
                .sent
                .is_some_and(|sent| self.now.saturating_sub(sent.at) >= RESPONSE_DEADLINE)
    }

    pub fn clear_outcome(&mut self) {
        self.outcome = None;
    }

    pub fn browse(&mut self, mount_ref: u16) {
        if self.operation.is_none() {
            self.operation = Some(Operation {
                mount_ref,
                action: MountAction::Browse,
                revision: 0,
                nonce: [0; 16],
            });
        }
    }

    pub fn change(&mut self, view: &MountCustomizationView, action: MountAction) {
        if self.outstanding() || view.style.revision == 0 {
            return;
        }
        let Some(nonce) = crate::game::customization::mount_operation() else {
            self.outcome = Some(MountResult::Unavailable);
            return;
        };
        self.clear_outcome();
        self.operation = Some(Operation {
            mount_ref: view.mount_ref,
            action,
            revision: view.style.revision,
            nonce,
        });
    }

    pub fn retry(&mut self) {
        if self.timed_out() {
            self.retry_ready = false;
            self.sent = None;
        }
    }

    pub fn observe(&mut self, session: &Session) -> Option<MountCustomizationView> {
        self.now = session.clock.elapsed();
        let operation = self.operation?;
        let sent = self.sent?;
        self.retry_ready = session.sync.mount_request_rejected(sent.sequence);
        let view = session.sync.mount_customization()?;
        if view.mount_ref != operation.mount_ref || view.client_seq != sent.sequence {
            return None;
        }
        self.operation = None;
        self.sent = None;
        self.retry_ready = false;
        self.outcome = Some(view.status);
        Some(view.clone())
    }

    pub fn dispatch(&mut self, session: &mut Session, catalog: &GameCatalog, link: &mut Link) {
        if self.sent.is_some() {
            return;
        }
        let Some(operation) = self.operation else {
            return;
        };
        let Some(connection) = link.0.as_mut() else {
            return;
        };
        let now = session.clock.elapsed();
        let Some(message) = session.sync.prepare_mount_customization(
            operation.mount_ref,
            operation.action,
            operation.revision,
            operation.nonce,
            now,
        ) else {
            return;
        };
        let ClientMsg::Intent(intent) = &message else {
            return;
        };
        if send(&mut session.sync, &catalog.0, connection, &message, now) {
            self.sent = Some(Sent {
                sequence: intent.client_seq,
                at: now,
            });
        }
    }

    pub fn caption(&self, locale: Locale) -> &'static str {
        let (pt, en) = if self.timed_out() {
            (
                "Resposta pendente. Tente novamente.",
                "Response pending. Retry the operation.",
            )
        } else if let Some(operation) = self.operation {
            match operation.action {
                MountAction::Browse => {
                    ("Consultando a Casa da Montaria…", "Loading stable records…")
                }
                _ => ("Aguardando confirmação…", "Waiting for confirmation…"),
            }
        } else {
            match self.outcome {
                None | Some(MountResult::Ready) => ("", ""),
                Some(MountResult::Applied) => ("Personalização salva", "Customization saved"),
                Some(MountResult::Stale) => (
                    "A montaria foi atualizada. Confira a configuração.",
                    "Mount changed. Review the current configuration.",
                ),
                Some(MountResult::Conflict) => (
                    "A solicitação já foi usada",
                    "This request was already used",
                ),
                Some(MountResult::Invalid) => ("Opção inválida", "Invalid option"),
                Some(MountResult::Unavailable) => {
                    ("Casa da Montaria indisponível", "Mount Stable unavailable")
                }
                Some(MountResult::ItemUnavailable) => (
                    "Item indisponível no inventário",
                    "Item unavailable in inventory",
                ),
                Some(MountResult::InventoryFull) => (
                    "Sem espaço para devolver o equipamento",
                    "No room to return the equipment",
                ),
                Some(MountResult::SkinLocked) => {
                    ("Esta skin está bloqueada", "This skin is locked")
                }
                Some(MountResult::AlreadyUnlocked) => {
                    ("Skin já desbloqueada", "Skin already unlocked")
                }
                Some(MountResult::Incompatible) => (
                    "Incompatível com esta montaria",
                    "Incompatible with this mount",
                ),
                Some(MountResult::Restricted) => (
                    "Alterações só são permitidas no estábulo, fora de combate",
                    "Changes require the stable and leaving combat",
                ),
                Some(MountResult::Level) => (
                    "Nível insuficiente para este equipamento",
                    "Level too low for this equipment",
                ),
            }
        };
        localize(locale, pt, en)
    }
}
