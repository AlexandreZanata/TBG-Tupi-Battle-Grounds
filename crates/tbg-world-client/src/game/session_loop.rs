//! WebSocket connection lifecycle, frame publishing, and reliable outbound sends.

use bevy::prelude::*;
use tbg_world_core::content::Catalog;
use tbg_world_protocol::{ClientMsg, Hello, ProtocolErrorCode, ServerMsg};

use super::sync::ClientSync;
use super::transport::{Connection, Event, SendError};
use super::{ClientStatus, GameCatalog, GameFrame, Link, Session};
use crate::assets::{AssetCatalog, CatalogState};

pub(super) fn open_connection(
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<AssetCatalog>,
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
    mut initial_attempted: Local<bool>,
) {
    let requested = if *initial_attempted {
        keys.just_pressed(KeyCode::KeyR)
    } else {
        !matches!(assets.state(), CatalogState::Loading)
    };
    if requested && link.0.is_none() {
        *initial_attempted = true;
        open(&mut session, &catalog.0, &mut link);
    }
}

fn open(session: &mut Session, catalog: &Catalog, link: &mut Link) {
    session.sync = ClientSync::new();
    let hello = Hello {
        catalog_digest: catalog.digest(),
        dev_credential: session.credential,
    };
    match Connection::open(&session.endpoint, hello) {
        Ok(connection) => link.0 = Some(connection),
        Err(_) => session.sync.close("Connection could not start"),
    }
}

pub(super) fn poll_network(
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    let now = session.clock.elapsed();
    for _ in 0..17 {
        let Some(event) = connection.poll() else {
            break;
        };
        if let Err(reason) = accept(event, &mut session.sync, &catalog.0, connection, now) {
            session.sync.close(reason);
            break;
        }
    }
    session.sync.advance(now);
    if let Some(request) = session.sync.prepare_resync(now) {
        send(&mut session.sync, &catalog.0, connection, &request, now);
    }
    if let Some(request) = session.sync.prepare_aim(now) {
        send(&mut session.sync, &catalog.0, connection, &request, now);
    }
    if matches!(session.sync.status(), ClientStatus::Closed(_)) {
        link.0 = None;
    }
}

fn accept(
    event: Event,
    sync: &mut ClientSync,
    catalog: &Catalog,
    connection: &mut Connection,
    now: std::time::Duration,
) -> Result<(), &'static str> {
    match event {
        Event::Closed(cause) => Err(cause.label()),
        Event::Message(ServerMsg::Ping { nonce }) => connection
            .try_send(&ClientMsg::Pong { nonce })
            .map_err(|_| "Heartbeat could not be sent"),
        Event::Message(ServerMsg::ProtocolError(code)) => Err(protocol_failure(code)),
        Event::Message(message) => sync
            .receive(catalog, message, now)
            .map_err(|error| error.label()),
    }
}

fn protocol_failure(code: ProtocolErrorCode) -> &'static str {
    match code {
        ProtocolErrorCode::UnsupportedVersion => "Client/server version mismatch",
        ProtocolErrorCode::CatalogMismatch => "The server uses a different gameplay catalog",
        ProtocolErrorCode::AdmissionDenied => "Development credential rejected",
        ProtocolErrorCode::RateLimited => "Connection rate limited",
        ProtocolErrorCode::Unavailable => "Server unavailable",
        _ => "The server closed the session",
    }
}

pub(in crate::game) fn send(
    sync: &mut ClientSync,
    catalog: &Catalog,
    connection: &mut Connection,
    message: &ClientMsg,
    now: std::time::Duration,
) {
    match connection.try_send(message) {
        Ok(()) => {
            if let Err(error) = sync.record_sent(catalog, message, now) {
                sync.close(error.label());
            }
        }
        Err(SendError::Busy) => {}
        Err(_) => sync.close("Connection could not send"),
    }
}

pub(super) fn publish(session: Res<Session>, mut frame: ResMut<GameFrame>) {
    *frame = session.sync.frame(session.clock.elapsed());
}
