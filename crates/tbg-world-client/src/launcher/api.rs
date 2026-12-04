//! Bounded, same-origin desktop requests to the account service. Bearer values never enter URLs or logs.

use bevy::prelude::Resource;
use serde_json::Value;
use std::{
    sync::{Mutex, mpsc},
    time::Duration,
};
use tbg_world_core::PlayerIdentity;
use ureq::http::Uri;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Problem {
    Invalid,
    Denied,
    Rate,
    Timeout,
    Offline,
    Storage,
    Key,
    Proof,
    Email,
    Password,
    Confirm,
    Backup,
    DisplayName,
    PlayerId,
    PlayerIdTaken,
}

pub(super) fn origin(endpoint: &str) -> Option<String> {
    let uri = endpoint.parse::<Uri>().ok()?;
    let authority = uri.authority()?;
    if authority.as_str().contains('@') || uri.path_and_query()?.as_str() != "/ws" {
        return None;
    }
    let scheme = match uri.scheme_str()? {
        "wss" => "https",
        "ws" if matches!(authority.host(), "127.0.0.1" | "localhost" | "[::1]") => "http",
        _ => return None,
    };
    Some(format!("{scheme}://{authority}"))
}

pub(super) enum Reply {
    Options(bool),
    /// Session token, appearance index and the signed-in character id.
    Session(String, Option<usize>, Option<String>),
    PublicIdentity(Option<PlayerIdentity>),
    /// ADR-0035: whether onboarding is still required, with the receipt once completed.
    Onboarding(super::onboarding::Status),
    Done,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Job {
    Options,
    Check,
    Login,
    Register,
    Verify,
    Forgot,
    Reset,
    KeyRegister,
    GetIdentity,
    SetIdentity,
    Logout,
    Onboarding,
    Onboard,
}
pub(super) type Result = std::result::Result<Reply, Problem>;
type Response = (Job, Result);
#[derive(Resource, Default)]
pub(super) struct Requests(Option<Mutex<mpsc::Receiver<Response>>>);
impl Requests {
    pub fn busy(&self) -> bool {
        self.0.is_some()
    }
    pub fn submit(&mut self, endpoint: &str, job: Job, payload: Value) {
        if self.busy() {
            return;
        }
        let endpoint = origin(endpoint);
        let (tx, rx) = mpsc::sync_channel(1);
        self.0 = Some(Mutex::new(rx));
        // A closed launcher drops the receiver; no detached worker writes tokens or modifies the UI.
        std::thread::spawn(move || {
            let result = endpoint
                .ok_or(Problem::Offline)
                .and_then(|base| request(&base, job, payload));
            let _ = tx.send((job, result));
        });
    }
    pub fn poll(&mut self) -> Option<Response> {
        let result = self.0.as_mut()?.get_mut().ok()?.try_recv();
        let response = match result {
            Ok(response) => response,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => (Job::Options, Err(Problem::Offline)),
        };
        self.0 = None;
        Some(response)
    }
}
fn network(err: ureq::Error) -> Problem {
    if matches!(err, ureq::Error::Timeout(_)) {
        Problem::Timeout
    } else {
        Problem::Offline
    }
}
fn request(base: &str, job: Job, payload: Value) -> Result {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(12)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = if job == Job::Options {
        agent.get(format!("{base}/account/options")).call()
    } else {
        agent
            .post(format!("{base}/account/api"))
            .header("Content-Type", "application/json")
            .send(payload.to_string().as_bytes())
    }
    .map_err(network)?;
    let status = response.status().as_u16();
    if status == 400
        && let Some(reply) = legacy(job)
    {
        return Ok(reply);
    }
    if !response.status().is_success() {
        if matches!(job, Job::Register | Job::KeyRegister | Job::SetIdentity)
            && matches!(status, 400 | 409)
            && let Some(problem) = identity_problem(status, &mut response)
        {
            return Err(problem);
        }
        return Err(match status {
            400 => Problem::Invalid,
            401 | 403 => Problem::Denied,
            429 => Problem::Rate,
            _ => Problem::Offline,
        });
    }
    match job {
        Job::Options => Ok(Reply::Options(
            body(&mut response)?["mail_available"]
                .as_bool()
                .ok_or(Problem::Offline)?,
        )),
        Job::Login | Job::KeyRegister => session(&body(&mut response)?),
        Job::GetIdentity | Job::SetIdentity => public_identity(&body(&mut response)?),
        Job::Onboarding | Job::Onboard => super::onboarding::status(&body(&mut response)?)
            .map(Reply::Onboarding)
            .ok_or(Problem::Offline),
        _ => Ok(Reply::Done),
    }
}

fn identity_problem(
    status: u16,
    response: &mut ureq::http::Response<ureq::Body>,
) -> Option<Problem> {
    let error = body(response).ok()?;
    match (status, error["error"].as_str()?) {
        (400, "invalid_display_name") => Some(Problem::DisplayName),
        (400, "invalid_player_id") => Some(Problem::PlayerId),
        (409, "player_id_taken") => Some(Problem::PlayerIdTaken),
        _ => None,
    }
}

fn public_identity(data: &Value) -> Result {
    if data["state"].as_str() != Some("identity") {
        return Err(Problem::Offline);
    }
    let identity = data.get("identity").ok_or(Problem::Offline)?;
    if identity.is_null() {
        return Ok(Reply::PublicIdentity(None));
    }
    let name = identity["display_name"].as_str().ok_or(Problem::Offline)?;
    let player_id = identity["player_id"].as_str().ok_or(Problem::Offline)?;
    PlayerIdentity::new(name, player_id)
        .map(|identity| Reply::PublicIdentity(Some(identity)))
        .map_err(|_| Problem::Offline)
}
/// Older servers lack these read-only operations: they still verify the session on the
/// WebSocket and do not gate the world on onboarding.
fn legacy(job: Job) -> Option<Reply> {
    match job {
        Job::Check => Some(Reply::Done),
        Job::Onboarding => Some(Reply::Onboarding(super::onboarding::Status::Completed(
            None,
        ))),
        _ => None,
    }
}
fn body(response: &mut ureq::http::Response<ureq::Body>) -> std::result::Result<Value, Problem> {
    let bytes = response
        .body_mut()
        .with_config()
        .limit(8192)
        .read_to_vec()
        .map_err(network)?;
    serde_json::from_slice(&bytes).map_err(|_| Problem::Offline)
}
fn session(data: &Value) -> Result {
    let token = data["session"]
        .as_str()
        .filter(|s| super::account::valid_token(s))
        .ok_or(Problem::Offline)?;
    let appearance = data["appearance"]
        .as_str()
        .and_then(super::form::look_index);
    let character = data["character"]
        .as_str()
        .filter(|id| super::onboarding::character::valid(id))
        .map(str::to_owned);
    Ok(Reply::Session(token.to_owned(), appearance, character))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn account_origin_requires_tls_or_a_local_loopback_and_never_forwards_secrets() {
        assert_eq!(
            origin("wss://api.example.test/ws").as_deref(),
            Some("https://api.example.test")
        );
        assert_eq!(
            origin("ws://127.0.0.1:81/ws").as_deref(),
            Some("http://127.0.0.1:81")
        );
        for bad in [
            "ws://example.test/ws",
            "wss://test@other.example/ws",
            "wss://example.test/ws?x",
            "wss://example.test/other",
            "file:///ws",
        ] {
            assert!(origin(bad).is_none());
        }
    }
}
