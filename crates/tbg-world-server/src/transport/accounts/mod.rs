//! Same-origin account portal for the live gameplay listener and bounded identity operations.

mod flows;
mod input;
mod limits;
mod mail;

use super::{Transport, admitted_client};
use crate::{config::Admission, persistence::Database};
use axum::{
    Router,
    body::Bytes,
    extract::{ConnectInfo, DefaultBodyLimit, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use input::{Form, Hash};
use limits::Window;
use std::{
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
};
use tbg_world_backend::auth_pool::Argon2Pool;
use tokio::{
    sync::{Semaphore, broadcast},
    time::Instant,
};

pub(super) struct Accounts {
    hashes: Argon2Pool,
    active: Arc<Semaphore>,
    ip: Mutex<Window<IpAddr>>,
    identity: Mutex<Window<Hash>>,
    origin: Option<String>,
    mail: mail::Mail,
    pub(super) revocations: broadcast::Sender<Hash>,
}
impl Accounts {
    pub(super) fn new(admission: Admission) -> Self {
        let origin = std::env::var("TBG_ORIGINS_ACCOUNT_ORIGIN")
            .ok()
            .or_else(|| (admission == Admission::Preview).then(|| "https://api.tupibg.com".into()))
            .filter(|s| valid_origin(s, admission));
        Self {
            mail: mail::Mail::configure(origin.as_deref()),
            origin,
            hashes: Argon2Pool::new(2),
            active: Arc::new(Semaphore::new(8)),
            ip: Mutex::new(Window::new(30)),
            identity: Mutex::new(Window::new(10)),
            revocations: broadcast::channel(128).0,
        }
    }
}
fn valid_origin(s: &str, admission: Admission) -> bool {
    let Ok(uri) = s.parse::<axum::http::Uri>() else {
        return false;
    };
    let Some(authority) = uri.authority() else {
        return false;
    };
    if authority.as_str().contains('@')
        || uri.query().is_some()
        || s.ends_with('/')
        || uri.path() != "/"
    {
        return false;
    }
    uri.scheme_str() == Some("https")
        || (admission == Admission::Development
            && uri.scheme_str() == Some("http")
            && matches!(uri.host(), Some("127.0.0.1" | "localhost" | "[::1]")))
}
pub(super) fn routes() -> Router<Transport> {
    Router::new()
        .route(
            "/account",
            get(|| async { axum::response::Redirect::permanent("/account/") }),
        )
        .route(
            "/account/",
            get(|| async {
                asset(
                    "text/html; charset=utf-8",
                    include_str!("../../account_portal/index.html"),
                )
            }),
        )
        .route(
            "/account/portal.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("../../account_portal/portal.js"),
                )
            }),
        )
        .route("/account/options", get(portal_options))
        .route(
            "/account/portrait.png",
            get(|| async { portrait("relic_scout") }),
        )
        .route(
            "/account/portraits/{id}",
            get(
                |axum::extract::Path(id): axum::extract::Path<String>| async move { portrait(&id) },
            ),
        )
        .route(
            "/account/portal.css",
            get(|| async {
                asset(
                    "text/css; charset=utf-8",
                    include_str!("../../account_portal/portal.css"),
                )
            }),
        )
        .route("/account/api", post(api))
        .layer(DefaultBodyLimit::max(2048))
}
async fn portal_options(State(transport): State<Transport>) -> Response {
    let mut r = json(
        StatusCode::OK,
        serde_json::json!({"mail_available":transport.state.accounts.mail.available(),
        "appearances":crate::persistence::accounts::portal_roster()}),
    );
    secure(&mut r);
    r
}
fn portrait(id: &str) -> Response {
    let bytes: &'static [u8] = match id {
        "human_base" => include_bytes!("../../../../../assets/ui/roster/human_base_portrait.png"),
        "frontier_soldier" => {
            include_bytes!("../../../../../assets/ui/roster/frontier_soldier_portrait.png")
        }
        "relic_scout" => include_bytes!("../../../../../assets/ui/roster/relic_scout_portrait.png"),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let mut r = ([(header::CONTENT_TYPE, "image/png")], bytes).into_response();
    secure(&mut r);
    r
}
fn asset(mime: &'static str, body: &'static str) -> Response {
    let mut r = ([(header::CONTENT_TYPE, mime)], body).into_response();
    r.headers_mut().insert(header::CONTENT_SECURITY_POLICY,HeaderValue::from_static("default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; img-src 'self' data:; font-src 'self'; form-action 'none'; frame-ancestors 'none'; base-uri 'none'"));
    secure(&mut r);
    r
}
fn secure(response: &mut Response) {
    let h = response.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
}
#[derive(Debug)]
pub(super) enum Failure {
    Invalid,
    Identity(tbg_world_core::PlayerIdentityError),
    PlayerIdTaken,
    Denied,
    Rate,
    Unavailable,
}
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Invalid => (StatusCode::BAD_REQUEST, "invalid"),
            Self::Identity(tbg_world_core::PlayerIdentityError::DisplayName) => {
                (StatusCode::BAD_REQUEST, "invalid_display_name")
            }
            Self::Identity(tbg_world_core::PlayerIdentityError::PlayerId) => {
                (StatusCode::BAD_REQUEST, "invalid_player_id")
            }
            Self::PlayerIdTaken => (StatusCode::CONFLICT, "player_id_taken"),
            Self::Denied => (StatusCode::UNAUTHORIZED, "denied"),
            Self::Rate => (StatusCode::TOO_MANY_REQUESTS, "rate"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        };
        let mut r = json(status, serde_json::json!({"error":message}));
        if status == StatusCode::TOO_MANY_REQUESTS {
            r.headers_mut()
                .insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        }
        r
    }
}
fn json(status: StatusCode, value: serde_json::Value) -> Response {
    (
        status,
        [(header::CONTENT_TYPE, "application/json")],
        value.to_string(),
    )
        .into_response()
}
async fn api(
    State(transport): State<Transport>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut result = handle(&transport, peer, &headers, &body)
        .await
        .unwrap_or_else(IntoResponse::into_response);
    secure(&mut result);
    result
}
async fn handle(
    t: &Transport,
    peer: SocketAddr,
    headers: &HeaderMap,
    body: &Bytes,
) -> Result<Response, Failure> {
    let state = &t.state;
    let client = admitted_client(state.admission, peer.ip().to_canonical(), headers)
        .map_err(|_| Failure::Denied)?;
    if !state
        .accounts
        .ip
        .lock()
        .map_err(|_| Failure::Unavailable)?
        .allow(client, Instant::now())
    {
        return Err(Failure::Rate);
    }
    if *state.shutdown.borrow() {
        return Err(Failure::Unavailable);
    }
    if headers.get_all(header::ORIGIN).iter().count() > 1 {
        return Err(Failure::Denied);
    }
    if let Some(value) = headers.get(header::ORIGIN) {
        let origin = value.to_str().map_err(|_| Failure::Denied)?;
        let local = state.admission == Admission::Development
            && valid_origin(origin, Admission::Development)
            && origin.strip_prefix("http://").is_some_and(|authority| {
                headers
                    .get(header::HOST)
                    .is_some_and(|host| host.as_bytes() == authority.as_bytes())
            });
        if !local && state.accounts.origin.as_deref() != Some(origin) {
            return Err(Failure::Denied);
        }
    }
    if headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(';').next())
        != Some("application/json")
    {
        return Err(Failure::Invalid);
    }
    let mut form: Form = serde_json::from_slice(body).map_err(|_| Failure::Invalid)?;
    let identity = form.validate()?;
    if !state
        .accounts
        .identity
        .lock()
        .map_err(|_| Failure::Unavailable)?
        .allow(identity, Instant::now())
    {
        return Err(Failure::Rate);
    }
    let permit = state
        .accounts
        .active
        .clone()
        .try_acquire_owned()
        .map_err(|_| Failure::Rate)?;
    let transport = t.clone();
    // A disconnect after committing a logout must still fence the matching game socket.
    tokio::spawn(async move {
        let _permit = permit;
        flows::submit(
            &transport.state.accounts,
            &transport.state.database,
            &transport.state.world,
            form,
        )
        .await
    })
    .await
    .map_err(|_| Failure::Unavailable)?
}
