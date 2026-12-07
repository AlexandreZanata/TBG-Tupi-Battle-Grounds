//! Drive one bounded WebSocket session through the shared Origins wire codec.

use std::{net::SocketAddr, time::Duration};

use futures_util::{SinkExt, StreamExt};
use tbg_world_core::{Position, content::Catalog};
use tbg_world_protocol::{
    ClientMsg, ClientSequence, ClientView, EntityLife, Hello, Intent, IntentKind, MAX_SERVER_FRAME,
    ResultCode, RewardPhase, ServerDecoder, ServerMsg, Snapshot, TransferPhase, Welcome,
    encode_client, encode_server,
};
use tokio::{
    net::TcpStream,
    time::{Instant, timeout_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{Error, Message, protocol::WebSocketConfig},
};

use crate::{Totals, measure::Traffic, route::Route};

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const SEND_TIMEOUT: Duration = Duration::from_secs(2);
type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Fault {
    Admission,
    Protocol,
    Transport,
    Timeout,
}

impl Fault {
    pub fn count(self, totals: &mut Totals) {
        match self {
            Self::Admission => totals.admission_failures += 1,
            Self::Protocol => totals.protocol_failures += 1,
            Self::Transport => totals.transport_failures += 1,
            Self::Timeout => totals.timeout_failures += 1,
        }
    }
}

pub(crate) struct Wire {
    socket: Ws,
    /// ADR-0048: follows every server frame to rebuild delta snapshots.
    decoder: ServerDecoder,
    sequence: ClientSequence,
    view: ClientView,
    inflight: Option<u64>,
    snapshot: Option<Snapshot>,
    climate_revision: Option<u64>,
    lunar_phase_offset_turns: Option<u16>,
    transfer_pending: bool,
    pub welcome: Option<Welcome>,
    pub traffic: Traffic,
}

impl Wire {
    pub async fn connect(
        endpoint: SocketAddr,
        catalog: &Catalog,
        credential: [u8; 32],
        end: Instant,
        totals: &mut Totals,
    ) -> Result<Self, Fault> {
        let deadline = end.min(Instant::now() + HANDSHAKE_TIMEOUT);
        let buffers = WebSocketConfig::default()
            .read_buffer_size(4096)
            .write_buffer_size(0)
            .max_write_buffer_size(16384)
            .max_frame_size(Some(MAX_SERVER_FRAME))
            .max_message_size(Some(MAX_SERVER_FRAME));
        let url = format!("ws://{endpoint}/ws");
        let (socket, _) = timeout_at(
            deadline,
            connect_async_with_config(url, Some(buffers), true),
        )
        .await
        .map_err(|_| Fault::Timeout)?
        .map_err(|error| {
            if matches!(error, Error::Http(_)) {
                Fault::Admission
            } else {
                Fault::Transport
            }
        })?;
        let mut wire = Self {
            socket,
            decoder: ServerDecoder::default(),
            sequence: ClientSequence::new(),
            view: ClientView::default(),
            inflight: None,
            snapshot: None,
            climate_revision: None,
            lunar_phase_offset_turns: None,
            transfer_pending: false,
            welcome: None,
            traffic: Traffic::default(),
        };
        let hello = ClientMsg::Hello(Hello {
            catalog_digest: catalog.digest(),
            dev_credential: credential,
        });
        wire.send(&hello, deadline, totals).await?;
        while wire.snapshot.is_none()
            || (catalog.climate().is_some() && wire.climate_revision.is_none())
        {
            let packet = timeout_at(deadline, wire.read())
                .await
                .map_err(|_| Fault::Timeout)??;
            wire.accept(packet, catalog, deadline, totals).await?;
        }
        Ok(wire)
    }

    pub async fn read(&mut self) -> Result<Message, Fault> {
        self.socket
            .next()
            .await
            .ok_or(Fault::Transport)?
            .map_err(|error| match error {
                Error::Protocol(_) | Error::Capacity(_) | Error::Utf8(_) => Fault::Protocol,
                _ => Fault::Transport,
            })
    }

    pub async fn accept(
        &mut self,
        packet: Message,
        catalog: &Catalog,
        end: Instant,
        totals: &mut Totals,
    ) -> Result<(), Fault> {
        match packet {
            Message::Binary(bytes) => {
                let now = Instant::now();
                let size = bytes.len() as u64;
                totals.received_application_bytes += size;
                self.traffic.observe(now, size);
                let msg = self.decoder.decode(&bytes).map_err(|_| Fault::Protocol)?;
                if matches!(msg, ServerMsg::Snapshot(_)) {
                    totals.snapshot_bytes += size;
                    totals.full_snapshot_bytes +=
                        encode_server(&msg).map_or(0, |full| full.len() as u64);
                }
                self.accept_server(msg, catalog, end, totals).await
            }
            Message::Ping(_) => {
                // Tungstenite queues its masked RFC 6455 Pong on receipt.
                timeout_at(end.min(Instant::now() + SEND_TIMEOUT), self.socket.flush())
                    .await
                    .map_err(|_| Fault::Timeout)?
                    .map_err(|_| Fault::Transport)
            }
            Message::Pong(_) => Ok(()),
            Message::Close(_) => Err(Fault::Transport),
            _ => Err(Fault::Protocol),
        }
    }

    async fn accept_server(
        &mut self,
        msg: ServerMsg,
        catalog: &Catalog,
        end: Instant,
        totals: &mut Totals,
    ) -> Result<(), Fault> {
        match msg {
            ServerMsg::Welcome(welcome) if self.welcome.is_none() => {
                self.welcome = Some(welcome);
                Ok(())
            }
            ServerMsg::ProtocolError(_) if self.welcome.is_none() => Err(Fault::Admission),
            ServerMsg::Ping { nonce } => self.send(&ClientMsg::Pong { nonce }, end, totals).await,
            msg if self.welcome.is_some() => self.accept_active(msg, catalog, totals),
            _ => Err(Fault::Protocol),
        }
    }

    fn accept_active(
        &mut self,
        msg: ServerMsg,
        catalog: &Catalog,
        totals: &mut Totals,
    ) -> Result<(), Fault> {
        match msg {
            ServerMsg::RegionBegin(begin) => {
                if self
                    .view
                    .region()
                    .is_some_and(|current| current.region_id != begin.region_id)
                {
                    totals.passages += 1;
                }
                self.view.begin(begin).map_err(|_| Fault::Protocol)?;
                self.snapshot = None;
                self.climate_revision = None;
                self.transfer_pending = false;
            }
            ServerMsg::Snapshot(snapshot) => self.observe_snapshot(snapshot, catalog, totals)?,
            ServerMsg::ClimateSync(sample) => {
                let region = self.view.region().ok_or(Fault::Protocol)?;
                if self
                    .welcome
                    .is_none_or(|welcome| welcome.world_id != sample.world_id)
                    || sample.region_id != region.region_id
                    || sample.region_epoch != region.region_epoch
                    || self
                        .climate_revision
                        .is_some_and(|previous| sample.revision <= previous)
                    || self
                        .lunar_phase_offset_turns
                        .is_some_and(|offset| offset != sample.lunar_phase_offset_turns)
                {
                    return Err(Fault::Protocol);
                }
                self.climate_revision = Some(sample.revision);
                self.lunar_phase_offset_turns = Some(sample.lunar_phase_offset_turns);
            }
            ServerMsg::IntentResult(result) if self.inflight == Some(result.client_seq) => {
                self.inflight = None;
                if result.result_code == ResultCode::Accepted {
                    totals.intents_accepted += 1;
                } else {
                    totals.intents_rejected += 1;
                }
            }
            ServerMsg::TransferNotice(notice)
                if self
                    .view
                    .region()
                    .is_some_and(|region| region.region_epoch == notice.source_epoch) =>
            {
                self.transfer_pending = notice.phase == TransferPhase::Pending;
            }
            // Personal panels (ECO02–ECO06), the ranch boards and the identity roster arrive on
            // join and change nothing a bot steers by.
            ServerMsg::FarmNotice(_)
            | ServerMsg::RanchBoard(_)
            | ServerMsg::Ranch(_)
            | ServerMsg::PlayerIdentities(_)
            | ServerMsg::Forage(_)
            | ServerMsg::Stable(_)
            | ServerMsg::Vault(_)
            | ServerMsg::Market(_)
            | ServerMsg::Workshop(_)
            | ServerMsg::Arsenal(_)
            | ServerMsg::Gear(_)
            | ServerMsg::RanchBoard(_)
            | ServerMsg::Ranch(_)
            | ServerMsg::PlayerIdentities(_)
            | ServerMsg::MountCustomization(_)
            | ServerMsg::MountStyles(_)
            | ServerMsg::Outfit(_)
            | ServerMsg::Attire(_)
            | ServerMsg::Life(_)
            | ServerMsg::Wanted(_)
            | ServerMsg::Appearance(_)
            | ServerMsg::WorldEvents(_)
            | ServerMsg::Caravan(_)
            | ServerMsg::Clan(_)
            | ServerMsg::Chat(_)
            | ServerMsg::LootBags(_)
            | ServerMsg::LootBagDetail(_)
            | ServerMsg::Party(_)
            | ServerMsg::Discovery(_) => {}
            ServerMsg::RewardNotice(notice) => {
                if matches!(notice.phase, RewardPhase::Committed(_)) {
                    totals.confirmed_rewards += 1;
                }
            }
            _ => return Err(Fault::Protocol),
        }
        Ok(())
    }

    fn observe_snapshot(
        &mut self,
        snapshot: Snapshot,
        catalog: &Catalog,
        totals: &mut Totals,
    ) -> Result<(), Fault> {
        self.view
            .accept(&snapshot, catalog.public_definition_count())
            .map_err(|_| Fault::Protocol)?;
        let region = self.view.region().ok_or(Fault::Protocol)?;
        if let (Some(previous), Some(current)) = (
            self.snapshot
                .as_ref()
                .and_then(|view| own_position(view, region.self_entity_id)),
            own_position(&snapshot, region.self_entity_id),
        ) && previous != current
        {
            totals.moving_snapshots += 1;
        }
        totals.snapshots += 1;
        totals.capital_views += u64::from(region.region_id == 1);
        totals.forest_views += u64::from(region.region_id == 2);
        totals.view_rows_max = totals.view_rows_max.max(snapshot.rows.len());
        self.traffic.begin(Instant::now());
        self.snapshot = Some(snapshot);
        Ok(())
    }

    pub async fn act(
        &mut self,
        route: &mut Route,
        catalog: &Catalog,
        end: Instant,
        totals: &mut Totals,
    ) -> Result<(), Fault> {
        if let Some(kind) = self.action(route, catalog) {
            let region_epoch = self.view.region().ok_or(Fault::Protocol)?.region_epoch;
            let client_seq = self.sequence.next_expected();
            let msg = ClientMsg::Intent(Intent {
                client_seq,
                region_epoch,
                kind,
            });
            self.sequence.observe(&msg).map_err(|_| Fault::Protocol)?;
            self.send(&msg, end, totals).await?;
            self.inflight = Some(client_seq);
            totals.intents_sent += 1;
        }
        Ok(())
    }

    fn action(&self, route: &mut Route, catalog: &Catalog) -> Option<IntentKind> {
        if self.inflight.is_some() || self.transfer_pending {
            return None;
        }
        let region = self.view.region()?;
        let snapshot = self.snapshot.as_ref()?;
        let row = snapshot
            .rows
            .iter()
            .find(|row| row.entity_id == region.self_entity_id)?;
        if row.life != EntityLife::Live {
            return None;
        }
        let position = Position::new(row.x_cm, row.z_cm);
        Some(route.next(catalog, region.region_id, position, snapshot))
    }

    async fn send(
        &mut self,
        msg: &ClientMsg,
        end: Instant,
        totals: &mut Totals,
    ) -> Result<(), Fault> {
        let bytes = encode_client(msg).map_err(|_| Fault::Protocol)?;
        let size = bytes.len() as u64;
        timeout_at(
            end.min(Instant::now() + SEND_TIMEOUT),
            self.socket.send(Message::Binary(bytes.into())),
        )
        .await
        .map_err(|_| Fault::Timeout)?
        .map_err(|_| Fault::Transport)?;
        totals.sent_application_bytes += size;
        Ok(())
    }

    pub async fn close(&mut self) {
        let end = Instant::now() + Duration::from_millis(200);
        let _ = timeout_at(end, self.socket.close(None)).await;
    }
}

fn own_position(snapshot: &Snapshot, self_id: u64) -> Option<Position> {
    snapshot
        .rows
        .iter()
        .find(|row| row.entity_id == self_id)
        .map(|row| Position::new(row.x_cm, row.z_cm))
}
