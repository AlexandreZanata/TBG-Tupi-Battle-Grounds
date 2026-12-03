//! Route private expansion requests through the existing lease and bounded SQL queues.

use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use tbg_world_core::ControlLease;
use tbg_world_protocol::{
    ExpansionNotice, ExpansionPanel, ExpansionRequest, ResultCode, ServerMsg,
};
use tokio::{
    sync::{OwnedSemaphorePermit, oneshot},
    time::Instant,
};

use super::{
    CloseReason, Owner, detach,
    session::{Operation, QueuedInput, SessionState},
};
use crate::persistence::{
    StorageError, exp_clans, exp_commerce,
    exp_events::{self, Occurrence},
};

type Completion<T> = oneshot::Receiver<Result<T, StorageError>>;

#[derive(Default)]
pub(super) struct Seasons {
    occurrences: Vec<Occurrence>,
    poll: Option<Completion<exp_events::Refreshed>>,
    catalog: Option<Arc<tbg_world_backend::content::BackendCatalog>>,
    reload_at: Option<Instant>,
    refresh_at: Option<Instant>,
    updated_at: Option<Instant>,
}

enum Query {
    Clan(exp_clans::Command),
    Tags(Vec<(u64, u64)>),
    Commerce(exp_commerce::Action),
    Events,
    Boss,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Trade {
    Browse {
        page: u16,
    },
    BrowseVendor {
        vendor: String,
        page: u16,
    },
    Execute {
        operation: String,
        vendor: String,
        entry: String,
        revision: u64,
        quantity: u16,
    },
    Claim {
        job: String,
    },
}

fn identify(value: &str) -> Option<u128> {
    let value = value.replace('-', "");
    (value.len() == 32).then_some(())?;
    u128::from_str_radix(&value, 16)
        .ok()
        .filter(|value| *value != 0)
}

fn trade(body: &str) -> Option<exp_commerce::Action> {
    Some(match serde_json::from_str(body).ok()? {
        Trade::Browse { page } => exp_commerce::Action::Browse { page },
        Trade::BrowseVendor { vendor, page } => exp_commerce::Action::BrowseVendor { vendor, page },
        Trade::Execute {
            operation,
            vendor,
            entry,
            revision,
            quantity,
        } => exp_commerce::Action::Execute {
            operation: identify(&operation)?,
            vendor,
            entry,
            revision,
            quantity,
        },
        Trade::Claim { job } => exp_commerce::Action::Claim {
            job: identify(&job)?,
        },
    })
}

fn query(request: &ExpansionRequest) -> Option<Query> {
    Some(match request.panel {
        ExpansionPanel::Clan => {
            let command = serde_json::from_str(&request.body).ok()?;
            if matches!(command, exp_clans::Command::Tags { .. }) {
                return None;
            }
            Query::Clan(command)
        }
        ExpansionPanel::ClanTags => {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Visible {
                entities: Vec<(u64, u64)>,
            }
            let visible: Visible = serde_json::from_str(&request.body).ok()?;
            if visible.entities.len() > 12 {
                return None;
            }
            Query::Tags(visible.entities)
        }
        ExpansionPanel::Commerce => Query::Commerce(trade(&request.body)?),
        ExpansionPanel::Events if request.body == "{}" => Query::Events,
        ExpansionPanel::Boss if request.body == "{}" => Query::Boss,
        _ => return None,
    })
}

enum Reply {
    Clan(Completion<exp_clans::Reply>),
    Commerce(Completion<exp_commerce::Reply>),
    Tags(Completion<exp_clans::Reply>, Vec<(u64, u64, i64)>),
    Immediate(String),
}

pub(super) struct Pending {
    input: QueuedInput,
    slot: OwnedSemaphorePermit,
    panel: ExpansionPanel,
    reply: Reply,
}

impl Pending {
    pub(super) fn start(
        owner: &Owner,
        session: &SessionState,
        input: QueuedInput,
        request: &ExpansionRequest,
        route: ControlLease,
    ) -> Result<Self, (QueuedInput, ResultCode)> {
        let Some(query) = query(request) else {
            return Err((input, ResultCode::InvalidIntent));
        };
        let Some(slot) = session.reserve_control() else {
            return Err((input, ResultCode::Busy));
        };
        match execute(owner, session, route, query) {
            Ok(reply) => Ok(Self {
                input,
                slot,
                panel: request.panel,
                reply,
            }),
            Err(code) => Err((input, code)),
        }
    }

    fn received(&mut self) -> Option<Option<String>> {
        fn take<T: serde::Serialize>(rx: &mut Completion<T>) -> Option<Option<String>> {
            match rx.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => None,
                Ok(Ok(reply)) => Some(serde_json::to_string(&reply).ok()),
                _ => Some(None),
            }
        }
        match &mut self.reply {
            Reply::Clan(rx) => take(rx),
            Reply::Commerce(rx) => take(rx),
            Reply::Tags(rx, mapping) => match rx.try_recv() {
                Err(oneshot::error::TryRecvError::Empty) => None,
                Ok(Ok(reply)) => {
                    let tags: Vec<_> = mapping
                        .iter()
                        .map(|&(id, generation, character)| {
                            let tag = reply
                                .tags
                                .iter()
                                .find(|tag| tag.character == character)
                                .map(|tag| tag.tag.as_str());
                            serde_json::json!([id, generation, character, tag])
                        })
                        .collect();
                    Some(Some(serde_json::json!({"entities":tags}).to_string()))
                }
                _ => Some(None),
            },
            Reply::Immediate(body) => Some(Some(std::mem::take(body))),
        }
    }
}

fn execute(
    owner: &Owner,
    session: &SessionState,
    route: ControlLease,
    query: Query,
) -> Result<Reply, ResultCode> {
    let character = route.character();
    let region = owner
        .world
        .region(route.entity().region)
        .ok_or(ResultCode::StaleView)?;
    match query {
        Query::Clan(command) => {
            let request = exp_clans::Request {
                world: i64::try_from(route.binding().world().get())
                    .map_err(|_| ResultCode::InvalidIntent)?,
                actor: i64::try_from(character.get()).map_err(|_| ResultCode::InvalidIntent)?,
                command,
            };
            owner
                .db
                .try_clan(request)
                .map(Reply::Clan)
                .map_err(|_| ResultCode::Busy)
        }
        Query::Tags(entities) => {
            let visible: Vec<_> = entities
                .into_iter()
                .filter_map(|(id, generation)| {
                    let handle = session.target(id, generation)?;
                    let character = owner.residents.iter().find(|(_, r)| r.handle == handle)?.0;
                    Some((id, generation, i64::try_from(character.get()).ok()?))
                })
                .collect();
            if visible.is_empty() {
                return Ok(Reply::Immediate(r#"{"entities":[]}"#.to_owned()));
            }
            let request = exp_clans::Request {
                world: i64::try_from(route.binding().world().get())
                    .map_err(|_| ResultCode::InvalidIntent)?,
                actor: i64::try_from(character.get()).map_err(|_| ResultCode::InvalidIntent)?,
                command: exp_clans::Command::Tags {
                    characters: visible.iter().map(|&(_, _, character)| character).collect(),
                },
            };
            owner
                .db
                .try_clan(request)
                .map(|rx| Reply::Tags(rx, visible))
                .map_err(|_| ResultCode::Busy)
        }
        Query::Commerce(action) => {
            let actor = region
                .entity_view(route.entity())
                .map_err(|_| ResultCode::StaleView)?;
            if actor.life != tbg_world_core::EntityLife::Live {
                return Err(ResultCode::RuleRejected);
            }
            let catalog = Arc::clone(owner.seasons.catalog.as_ref().ok_or(ResultCode::Busy)?);
            let request = exp_commerce::Request {
                character: character.get(),
                region: region.definition().key().to_owned(),
                x_cm: actor.pose.position.x_cm,
                z_cm: actor.pose.position.z_cm,
                action,
                catalog,
            };
            owner
                .db
                .try_commerce(request)
                .map(Reply::Commerce)
                .map_err(|_| ResultCode::Busy)
        }
        Query::Events => {
            let view = exp_events::view(&owner.seasons.occurrences, region.definition().key());
            serde_json::to_string(&view)
                .map(Reply::Immediate)
                .map_err(|_| ResultCode::Busy)
        }
        Query::Boss => {
            let view = serde_json::json!({ "boss": owner.boss_status(character) });
            Ok(Reply::Immediate(view.to_string()))
        }
    }
}

impl Owner {
    pub(super) fn finish_expansion(&mut self, now: Instant) {
        for resident in self.residents.values_mut() {
            let Some(body) = resident.expansion.as_mut().and_then(Pending::received) else {
                continue;
            };
            let Some(pending) = resident.expansion.take() else {
                continue;
            };
            let Some(session) = resident.session.as_mut() else {
                continue;
            };
            if pending.input.session != session.lease.binding() {
                continue;
            }
            let body = body.filter(|body| body.len() <= 990);
            let code = if body.is_some() {
                ResultCode::Accepted
            } else {
                ResultCode::Busy
            };
            let sent = body.is_none_or(|body| {
                session.send(
                    ServerMsg::Expansion(ExpansionNotice {
                        client_seq: pending.input.seq.get(),
                        panel: pending.panel,
                        body,
                    }),
                    pending.slot,
                    now,
                )
            });
            if !sent || !session.resolve(pending.input, Operation::Resolve(code), code, now) {
                detach(&mut self.world, resident, now, CloseReason::Detached);
            }
        }
    }

    pub(super) fn advance_seasons(&mut self, now: Instant, running: bool) {
        let state = &mut self.seasons;
        if let Some(receive) = &mut state.poll {
            match receive.try_recv() {
                Ok(Ok(refreshed)) => {
                    state.occurrences = refreshed.occurrences;
                    state.catalog = Some(refreshed.catalog);
                    state.updated_at = Some(now);
                }
                Err(oneshot::error::TryRecvError::Empty) => return,
                _ => {}
            }
            state.poll = None;
        }
        if state
            .updated_at
            .is_some_and(|last| now.duration_since(last) > Duration::from_secs(5))
        {
            state.occurrences.clear();
        }
        if running && state.refresh_at.is_none_or(|at| now >= at) {
            state.refresh_at = Some(now + Duration::from_secs(1));
            let root = if state.reload_at.is_none_or(|at| now >= at) {
                state.reload_at = Some(now + Duration::from_secs(5));
                Some(self.ground.root.clone())
            } else {
                None
            };
            let catalog = state
                .catalog
                .as_ref()
                .unwrap_or(&self.ground.hunting.catalog);
            state.poll = self
                .db
                .try_seasons(exp_events::Refresh {
                    root,
                    catalog: Arc::clone(catalog),
                    verified: state.catalog.is_some(),
                })
                .ok();
        }
    }
}
