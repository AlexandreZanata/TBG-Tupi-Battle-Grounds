//! Bounded v1.0 client transport shared by the native and browser adapters.

use std::{
    collections::{BTreeMap, VecDeque},
    fmt,
    net::SocketAddr,
    time::Duration,
};

use tbg_world_protocol::{
    AppearanceNotice, AttireNotice, ClientMsg, Hello, ServerDecoder, ServerMsg, Snapshot,
    encode_client,
};

#[cfg(any(test, target_arch = "wasm32"))]
mod browser_inbox;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::Connection;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::Connection;

const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
const WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const RELIABLE_CAPACITY: usize = 16;
/// ADR-0047 look notices are state, not events: the newest revision per entity replaces any
/// pending one, so a crowd entering view never fills the reliable queue. A server that names more
/// distinct entities than this between two frames is misbehaving.
const PENDING_LOOKS: usize = 1024;
/// ADR-0056 attire notices are held the same way.
const PENDING_ATTIRES: usize = 1024;

pub(crate) enum Event {
    Message(ServerMsg),
    Closed(CloseCause),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CloseCause {
    PeerClosed,
    Superseded,
    CredentialExpired,
    Detached,
    Draining,
    TimedOut,
    VersionMismatch,
    Protocol,
    BufferFull,
    Unavailable,
}

impl CloseCause {
    fn from_code(code: u16) -> Self {
        match code {
            1000 => Self::PeerClosed,
            1001 => Self::Draining,
            1002 | 1003 | 1007 | 1009 => Self::Protocol,
            1013 => Self::Unavailable,
            4001 => Self::Superseded,
            4002 => Self::CredentialExpired,
            4003 => Self::Detached,
            _ => Self::Unavailable,
        }
    }

    pub(crate) const fn text_key(self) -> crate::game::i18n::TextKey {
        use crate::game::i18n::TextKey;
        match self {
            Self::PeerClosed => TextKey::ClosePeerClosed,
            Self::Superseded => TextKey::CloseSuperseded,
            Self::CredentialExpired => TextKey::CloseCredentialExpired,
            Self::Detached => TextKey::CloseDetached,
            Self::Draining => TextKey::CloseDraining,
            Self::TimedOut => TextKey::CloseTimedOut,
            Self::VersionMismatch => TextKey::CloseVersionMismatch,
            Self::Protocol => TextKey::CloseProtocol,
            Self::BufferFull => TextKey::CloseBufferFull,
            Self::Unavailable => TextKey::CloseUnavailable,
        }
    }

    pub(crate) fn localized_label(self, locale: crate::game::i18n::Locale) -> &'static str {
        crate::game::i18n::tr(locale, self.text_key())
    }

    pub(crate) fn all_from_label(label: &str) -> Option<Self> {
        [
            Self::PeerClosed,
            Self::Superseded,
            Self::CredentialExpired,
            Self::Detached,
            Self::Draining,
            Self::TimedOut,
            Self::VersionMismatch,
            Self::Protocol,
            Self::BufferFull,
            Self::Unavailable,
        ]
        .into_iter()
        .find(|cause| cause.label() == label)
    }

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::PeerClosed => "Connection closed",
            Self::Superseded => "Another connection took over this character",
            Self::CredentialExpired => "Development credential expired",
            Self::Detached => "Character disconnected",
            Self::Draining => "Server shutting down",
            Self::TimedOut => "Connection timed out",
            Self::VersionMismatch => "Client/server version mismatch",
            Self::Protocol => "Invalid server message",
            Self::BufferFull => "Connection queue full",
            Self::Unavailable => "Server unavailable",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TransportError {
    InvalidEndpoint,
    Unavailable,
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidEndpoint => {
                "The development server requires a loopback WebSocket endpoint"
            }
            Self::Unavailable => "Could not start the WebSocket connection",
        })
    }
}

impl std::error::Error for TransportError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SendError {
    Busy,
    Closed,
    InvalidMessage,
}

fn initial_envelope(endpoint: &str, hello: Hello) -> Result<Vec<u8>, TransportError> {
    // C010-I01: validate the destination before constructing the envelope
    // containing the credential.
    if !endpoint_allowed(endpoint) {
        return Err(TransportError::InvalidEndpoint);
    }
    encode_client(&ClientMsg::Hello(hello)).map_err(|_| TransportError::Unavailable)
}

/// A credential travels only to a loopback `ws://` server or over TLS to a
/// named host's `/ws` (the protected preview, ADR-0023): never plaintext
/// across the network, never with user info, a query or another path.
fn endpoint_allowed(endpoint: &str) -> bool {
    if let Some(address) = endpoint
        .strip_prefix("ws://")
        .and_then(|rest| rest.strip_suffix("/ws"))
    {
        return address
            .parse::<SocketAddr>()
            .is_ok_and(|address| address.ip().is_loopback() && address.port() != 0);
    }
    let Some(authority) = endpoint
        .strip_prefix("wss://")
        .and_then(|rest| rest.strip_suffix("/ws"))
    else {
        return false;
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, port.parse::<u16>().ok().filter(|port| *port != 0)),
        None => (authority, Some(443)),
    };
    port.is_some()
        && (1..=253).contains(&host.len())
        && host.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                && !label.starts_with('-')
                && !label.ends_with('-')
        })
}

fn active_envelope(message: &ClientMsg) -> Result<Vec<u8>, SendError> {
    if matches!(message, ClientMsg::Hello(_)) {
        return Err(SendError::InvalidMessage);
    }
    encode_client(message).map_err(|_| SendError::InvalidMessage)
}

#[derive(Default)]
struct Inbox {
    /// ADR-0048: follows every server frame, so delta snapshots rebuild whole views.
    decoder: ServerDecoder,
    reliable: VecDeque<ServerMsg>,
    /// Pending look notices by entity lifetime, newest revision only.
    looks: BTreeMap<(u64, u64), AppearanceNotice>,
    /// Pending attire notices by entity lifetime, newest revision only.
    attires: BTreeMap<(u64, u64), AttireNotice>,
    latest: Option<Snapshot>,
    region_epoch: Option<u64>,
    welcomed: bool,
    ended: Option<CloseCause>,
    reported_close: bool,
}

impl Inbox {
    fn receive(&mut self, bytes: &[u8]) -> Result<(), CloseCause> {
        let message = self.decoder.decode(bytes).map_err(|error| match error {
            tbg_world_protocol::WireError::Version => CloseCause::VersionMismatch,
            _ => CloseCause::Protocol,
        })?;
        self.push(message)
    }

    fn push(&mut self, message: ServerMsg) -> Result<(), CloseCause> {
        if let Some(reason) = self.ended {
            return Err(reason);
        }
        match message {
            ServerMsg::Snapshot(snapshot) => {
                // C008-I02 and C009-I01: keep one complete pending view. A
                // view without its ordered begin cannot evict the valid one.
                if self.region_epoch == Some(snapshot.region_epoch)
                    && self
                        .latest
                        .as_ref()
                        .is_none_or(|view| snapshot.view_seq > view.view_seq)
                {
                    self.latest = Some(snapshot);
                }
            }
            ServerMsg::Appearance(notice) => self.hold_look(notice)?,
            ServerMsg::Attire(notice) => self.hold_attire(notice)?,
            message => {
                if self.reliable.len() >= RELIABLE_CAPACITY {
                    return Err(CloseCause::BufferFull);
                }
                if let ServerMsg::RegionBegin(begin) = &message
                    && self
                        .region_epoch
                        .is_none_or(|epoch| begin.region_epoch > epoch)
                {
                    self.region_epoch = Some(begin.region_epoch);
                    self.latest = None;
                    // The authority forgets what it sent at a region begin and sends it again.
                    self.looks.clear();
                    self.attires.clear();
                }
                self.welcomed |= matches!(message, ServerMsg::Welcome(_));
                self.reliable.push_back(message);
            }
        }
        Ok(())
    }

    fn hold_look(&mut self, notice: AppearanceNotice) -> Result<(), CloseCause> {
        let key = (notice.entity_id, notice.entity_generation);
        if !self.looks.contains_key(&key) && self.looks.len() >= PENDING_LOOKS {
            return Err(CloseCause::BufferFull);
        }
        let newer = self
            .looks
            .get(&key)
            .is_none_or(|held| notice.revision >= held.revision);
        if newer {
            self.looks.insert(key, notice);
        }
        Ok(())
    }

    fn hold_attire(&mut self, notice: AttireNotice) -> Result<(), CloseCause> {
        let key = (notice.entity_id, notice.entity_generation);
        if !self.attires.contains_key(&key) && self.attires.len() >= PENDING_ATTIRES {
            return Err(CloseCause::BufferFull);
        }
        if self
            .attires
            .get(&key)
            .is_none_or(|held| notice.revision >= held.revision)
        {
            self.attires.insert(key, notice);
        }
        Ok(())
    }

    fn can_send(&self) -> Result<(), SendError> {
        if self.ended.is_some() {
            return Err(SendError::Closed);
        }
        if !self.welcomed {
            return Err(SendError::Busy);
        }
        Ok(())
    }

    fn finish(&mut self, reason: CloseCause) {
        self.ended.get_or_insert(reason);
        self.latest = None;
    }

    fn poll(&mut self) -> Option<Event> {
        if let Some(message) = self.reliable.pop_front() {
            return Some(Event::Message(message));
        }
        if let Some((_, notice)) = self.looks.pop_first() {
            return Some(Event::Message(ServerMsg::Appearance(notice)));
        }
        if let Some((_, notice)) = self.attires.pop_first() {
            return Some(Event::Message(ServerMsg::Attire(notice)));
        }
        if let Some(snapshot) = self.latest.take() {
            return Some(Event::Message(ServerMsg::Snapshot(snapshot)));
        }
        if !self.reported_close
            && let Some(reason) = self.ended
        {
            self.reported_close = true;
            return Some(Event::Closed(reason));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c010_i01_credentials_go_to_loopback_or_over_tls_to_a_named_host() {
        for allowed in [
            "ws://127.0.0.1:8787/ws",
            "ws://[::1]:8787/ws",
            "wss://api.tupibg.com/ws",
            "wss://api.tupibg.com:8443/ws",
        ] {
            assert!(endpoint_allowed(allowed), "{allowed}");
        }
        for refused in [
            "ws://203.0.113.4:8787/ws",
            "ws://api.tupibg.com/ws",
            "wss://api.tupibg.com/ws?x=1",
            "wss://user@api.tupibg.com/ws",
            "wss://API.tupibg.com/ws",
            "wss://api.tupibg.com/other",
            "wss://api.tupibg.com:0/ws",
            "https://api.tupibg.com/ws",
            "wss://-bad.example/ws",
        ] {
            assert!(!endpoint_allowed(refused), "{refused}");
        }
    }
    use tbg_world_protocol::RegionBegin;

    fn begin(region_epoch: u64) -> ServerMsg {
        ServerMsg::RegionBegin(RegionBegin {
            region_epoch,
            region_id: 1,
            self_entity_id: 1,
            self_entity_generation: 1,
            begin_tick: 0,
        })
    }

    fn view(region_epoch: u64, view_seq: u64) -> ServerMsg {
        ServerMsg::Snapshot(Snapshot {
            region_epoch,
            view_seq,
            server_tick: view_seq,
            last_applied_move_seq: 0,
            last_resolved_client_seq: 0,
            self_attack_ready_tick: 0,
            self_experience: 0,
            self_stamina: 0,
            rows: Vec::new(),
        })
    }

    #[test]
    fn complete_views_coalesce_only_after_the_reliable_epoch_barrier() {
        // C008-I02/I04 and C009-I01.
        let mut inbox = Inbox::default();
        inbox.push(begin(1)).unwrap();
        inbox.push(view(1, 5)).unwrap();
        inbox.push(view(2, 100)).unwrap();
        inbox.push(view(1, 6)).unwrap();
        inbox.push(view(1, 2)).unwrap();
        assert!(matches!(inbox.poll(), Some(Event::Message(message)) if message == begin(1)));
        assert!(matches!(inbox.poll(), Some(Event::Message(message)) if message == view(1, 6)));

        inbox.push(view(1, 7)).unwrap();
        inbox.push(begin(2)).unwrap();
        inbox.push(view(2, 1)).unwrap();
        assert!(matches!(inbox.poll(), Some(Event::Message(message)) if message == begin(2)));
        assert!(matches!(inbox.poll(), Some(Event::Message(message)) if message == view(2, 1)));
        assert!(inbox.poll().is_none());
    }

    #[test]
    fn reliable_transport_pressure_preserves_already_queued_controls() {
        // C008-I03: a bounded receive queue cannot silently discard controls.
        let mut inbox = Inbox::default();
        for nonce in 0..RELIABLE_CAPACITY as u64 {
            inbox.push(ServerMsg::Ping { nonce }).unwrap();
        }
        let rejected = inbox.push(ServerMsg::Ping { nonce: u64::MAX }).unwrap_err();
        assert_eq!(rejected, CloseCause::BufferFull);
        inbox.finish(rejected);
        for expected in 0..RELIABLE_CAPACITY as u64 {
            assert!(matches!(
                inbox.poll(),
                Some(Event::Message(ServerMsg::Ping { nonce })) if nonce == expected
            ));
        }
        assert!(matches!(
            inbox.poll(),
            Some(Event::Closed(CloseCause::BufferFull))
        ));
        assert_eq!(inbox.can_send(), Err(SendError::Closed));
        assert!(inbox.poll().is_none());
    }

    #[test]
    fn dev_hello_requires_a_literal_loopback_endpoint() {
        // C010-I01: no DNS resolution, URL credentials, path or query
        // overrides may redirect the development credential.
        let hello = Hello {
            catalog_digest: [0; 32],
            dev_credential: [0; 32],
        };
        assert!(initial_envelope("ws://127.0.0.1:8787/ws", hello.clone()).is_ok());
        assert!(initial_envelope("ws://[::1]:8787/ws", hello.clone()).is_ok());
        for invalid in [
            "ws://localhost:8787/ws",
            "ws://192.0.2.1:8787/ws",
            "ws://127.0.0.1:8787/ws?q=local",
            "ws://127.0.0.1:8787/private",
            "ws://127.0.0.1:0/ws",
            "ws://user@127.0.0.1:8787/ws",
        ] {
            assert_eq!(
                initial_envelope(invalid, hello.clone()),
                Err(TransportError::InvalidEndpoint)
            );
        }
    }

    #[test]
    fn wire_version_error_maps_to_distinct_version_mismatch_cause() {
        let mut inbox = Inbox::default();
        let err = inbox
            .receive(&[b'T', b'B', b'G', b'O', 1, 6, 0, 0])
            .unwrap_err();
        assert_eq!(err, CloseCause::VersionMismatch);
        assert_eq!(err.label(), "Client/server version mismatch");
    }

    #[test]
    fn adr0047_look_notices_coalesce_outside_the_reliable_queue() {
        let mut inbox = Inbox::default();
        let notice = |id, revision| {
            ServerMsg::Appearance(AppearanceNotice {
                entity_id: id,
                entity_generation: 1,
                revision,
                recipe: tbg_world_core::CharacterAppearance::default().encode(),
            })
        };
        // A crowd larger than the reliable queue arrives without closing the connection.
        for id in 0..(RELIABLE_CAPACITY as u64 * 3) {
            inbox.push(notice(id, 1)).unwrap();
        }
        inbox.push(notice(5, 3)).unwrap();
        inbox.push(notice(5, 2)).unwrap();
        let mut seen = 0;
        while let Some(Event::Message(ServerMsg::Appearance(held))) = inbox.poll() {
            seen += 1;
            if held.entity_id == 5 {
                assert_eq!(held.revision, 3, "the newest revision wins");
            }
        }
        assert_eq!(seen, RELIABLE_CAPACITY * 3);
    }
}
