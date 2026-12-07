//! WebSocket connection lifecycle, frame publishing, and reliable outbound sends.

use bevy::prelude::*;
use tbg_world_core::content::Catalog;
use tbg_world_protocol::{ClientMsg, Hello, ProtocolErrorCode, ServerMsg};

use super::sync::ClientSync;
use super::transport::{Connection, Event, SendError};
use super::{ClientStatus, GameCatalog, GameFrame, Link, Session};
use crate::assets::{AssetCatalog, CatalogState};

#[cfg(any(test, target_arch = "wasm32"))]
#[derive(Default)]
pub(super) struct BrowserWarmup {
    first: Option<std::time::Duration>,
    previous: Option<std::time::Duration>,
    responsive: u8,
}

#[cfg(any(test, target_arch = "wasm32"))]
impl BrowserWarmup {
    fn ready(&mut self, now: std::time::Duration) -> bool {
        use std::time::Duration;
        let first = *self.first.get_or_insert(now);
        let previous = self.previous.replace(now);
        // Last precedes WebGL extraction and presentation. Two short wall-clock gaps
        // mean that the browser actually returned through its event loop twice.
        self.responsive = if previous
            .is_some_and(|last| now.saturating_sub(last) <= Duration::from_millis(250))
        {
            self.responsive.saturating_add(1)
        } else {
            0
        };
        self.responsive >= 2 || now.saturating_sub(first) >= Duration::from_secs(4)
    }
}

pub(super) fn open_connection(
    keys: Res<ButtonInput<KeyCode>>,
    assets: Res<AssetCatalog>,
    mut session: ResMut<Session>,
    catalog: Res<GameCatalog>,
    mut link: NonSendMut<Link>,
    mut initial_attempted: Local<bool>,
    #[cfg(target_arch = "wasm32")] mut warmup: Local<BrowserWarmup>,
) {
    let requested = if *initial_attempted {
        keys.just_pressed(KeyCode::KeyR)
    } else {
        let ready = !matches!(assets.state(), CatalogState::Loading);
        #[cfg(target_arch = "wasm32")]
        let ready = ready && warmup.ready(session.clock.elapsed());
        ready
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
    time: Res<Time<Real>>,
) {
    let Some(connection) = link.0.as_mut() else {
        return;
    };
    // Views are stamped with the frame's own instant, the one `publish` presents at.
    let now = session.frame_time(&time);
    // A browser render may leave both an epoch's baseline and its newest view pending.
    let budget = 17 + usize::from(cfg!(target_arch = "wasm32"));
    for _ in 0..budget {
        #[cfg(target_arch = "wasm32")]
        let incoming = connection
            .poll()
            .map(|(event, at)| (event, at.saturating_duration_since(session.clock)));
        #[cfg(not(target_arch = "wasm32"))]
        let incoming = connection.poll().map(|event| (event, now));
        let Some((event, received_at)) = incoming else {
            break;
        };
        if let Err(reason) = accept(
            event,
            &mut session.sync,
            &catalog.0,
            connection,
            received_at,
        ) {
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

/// Present the frame at Bevy's own frame instant and fixed-step fraction, so what is drawn
/// advances by exactly the time between two presented frames.
pub(super) fn publish(
    session: Res<Session>,
    time: Res<Time<Real>>,
    fixed: Res<Time<Fixed>>,
    mut frame: ResMut<GameFrame>,
) {
    *frame = session
        .sync
        .present(session.frame_time(&time), fixed.overstep_fraction());
}

#[cfg(test)]
mod tests {
    use super::BrowserWarmup;
    use std::time::Duration;
    #[test]
    fn browser_admission_waits_for_presentation_but_also_opens_at_low_frame_rates() {
        let mut normal = BrowserWarmup::default();
        for ms in [0, 1200, 1240] {
            assert!(!normal.ready(Duration::from_millis(ms)));
        }
        assert!(normal.ready(Duration::from_millis(1280)));
        let mut slow = BrowserWarmup::default();
        for ms in [10, 1010, 2010, 3010] {
            assert!(!slow.ready(Duration::from_millis(ms)));
        }
        assert!(slow.ready(Duration::from_millis(4010)));
    }
}
