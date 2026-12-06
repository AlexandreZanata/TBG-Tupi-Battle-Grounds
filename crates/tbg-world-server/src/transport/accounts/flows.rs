//! Orchestrate Argon2 jobs, transactional account operations, delivery and public replies.

use super::{
    Accounts, Database, Failure,
    input::{self, Form},
    json,
    mail::Letter,
};
use crate::persistence::accounts::{Reply, Request};
use crate::runtime::WorldHandle;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use tbg_world_backend::accounts::AuthConfig;

pub(super) async fn submit(
    state: &Accounts,
    db: &Database,
    world: &WorldHandle,
    form: Form,
) -> Result<Response, Failure> {
    let params = AuthConfig::production().argon2_params();
    match form {
        Form::CheckSession { session } => {
            // Read-only admission check, including previously issued preview credentials.
            // Do not attach a lease, renew expiry, or replace an active connection.
            db.authenticate(&input::decode(&session)?)
                .await
                .map_err(|error| match error {
                    crate::persistence::StorageError::RejectedCredential => Failure::Denied,
                    _ => Failure::Unavailable,
                })?;
            Ok(StatusCode::NO_CONTENT.into_response())
        }
        Form::Register {
            email,
            password,
            appearance,
            display_name,
            player_id,
        } => {
            let identity =
                input::registration_identity(display_name.as_deref(), player_id.as_deref())?;
            let mail = state.mail.reserve()?;
            let phc = state
                .hashes
                .hash_password(params, password)
                .await
                .map_err(|_| Failure::Unavailable)?;
            let token = input::fresh()?;
            let reply = run(
                db,
                Request::Register {
                    appearance,
                    email: email.clone(),
                    phc,
                    proof: input::proof(&token)?,
                    identity,
                },
            )
            .await?;
            send(mail, email, token, "verify", reply)
        }
        Form::Verify { token, password } => {
            let proof = input::proof(&token)?;
            let phc = password_check(state, db, Request::PendingHash(proof), password).await?;
            finish(state, run(db, Request::Verify { proof, phc }).await?, None)
        }
        Form::Confirm { token } => {
            let proof = input::proof(&token)?;
            finish(state, run(db, Request::Confirm { proof }).await?, None)
        }
        Form::Forgot { email } => {
            let mail = state.mail.reserve()?;
            let token = input::fresh()?;
            let reply = run(
                db,
                Request::Forgot {
                    email: email.clone(),
                    proof: input::proof(&token)?,
                },
            )
            .await?;
            send(mail, email, token, "reset", reply)
        }
        Form::Reset { token, password } => {
            let phc = state
                .hashes
                .hash_password(params, password)
                .await
                .map_err(|_| Failure::Unavailable)?;
            finish(
                state,
                run(
                    db,
                    Request::Reset {
                        proof: input::proof(&token)?,
                        phc,
                    },
                )
                .await?,
                None,
            )
        }
        Form::Login { email, password } => {
            let phc =
                password_check(state, db, Request::LoginHash(email.clone()), password).await?;
            let token = input::fresh()?;
            let reply = run(
                db,
                Request::Login {
                    email,
                    phc,
                    session: input::session_hash(&token)?,
                },
            )
            .await?;
            finish(state, reply, Some(token))
        }
        Form::SetIdentity {
            session,
            character,
            display_name,
            player_id,
        } => {
            let identity = input::player_identity(&display_name, &player_id)?;
            let reply = run(
                db,
                Request::SetIdentity {
                    session: input::session_hash(&session)?,
                    character: optional_id(character)?,
                    identity,
                },
            )
            .await?;
            if let Reply::Identity {
                identity: Some(identity),
                character,
                revision,
            } = &reply
            {
                let character = u64::try_from(*character)
                    .ok()
                    .and_then(tbg_world_core::CharacterId::new)
                    .ok_or(Failure::Unavailable)?;
                world
                    .update_player_identity(character, identity.clone(), *revision)
                    .await;
            }
            finish(state, reply, None)
        }
        other => key_or_session(state, db, other).await,
    }
}
async fn key_or_session(state: &Accounts, db: &Database, form: Form) -> Result<Response, Failure> {
    let mut secret = None;
    let request = match form {
        Form::KeyRegister {
            key,
            appearance,
            display_name,
            player_id,
        } => {
            let identity =
                input::registration_identity(display_name.as_deref(), player_id.as_deref())?;
            let token = input::fresh()?;
            let session = input::session_hash(&token)?;
            secret = Some(token);
            Request::KeyRegister {
                appearance,
                key: input::key_hash(&key)?,
                session,
                identity,
            }
        }
        Form::KeyLogin { key } => {
            let token = input::fresh()?;
            let session = input::session_hash(&token)?;
            secret = Some(token);
            Request::KeyLogin {
                key: input::key_hash(&key)?,
                session,
            }
        }
        Form::KeyRotate { session, key } => Request::KeyRotate {
            session: input::session_hash(&session)?,
            key: input::key_hash(&key)?,
        },
        Form::KeyRevoke { session } => Request::KeyRevoke(input::session_hash(&session)?),
        Form::Logout { session } => Request::Logout(input::session_hash(&session)?),
        Form::Appearance {
            session,
            character,
            appearance,
        } => Request::Appearance {
            session: input::session_hash(&session)?,
            character: character.parse().map_err(|_| Failure::Invalid)?,
            appearance,
        },
        Form::Onboarding { session, character } => Request::Onboarding {
            session: input::session_hash(&session)?,
            character: optional_id(character)?,
        },
        Form::GetIdentity { session, character } => Request::GetIdentity {
            session: input::session_hash(&session)?,
            character: optional_id(character)?,
        },
        Form::Onboard {
            session,
            character,
            appearance,
            mount,
            weapon,
            identity,
        } => Request::Onboard {
            session: input::session_hash(&session)?,
            character: optional_id(character)?,
            choice: crate::persistence::accounts::Choice {
                appearance,
                mount,
                weapon,
                identity,
            },
        },
        Form::Identity {
            session,
            character,
            identity,
        } => Request::Identity {
            session: input::session_hash(&session)?,
            character: optional_id(character)?,
            identity,
        },
        _ => return Err(Failure::Invalid),
    };
    finish(state, run(db, request).await?, secret)
}
async fn run(db: &Database, operation: Request) -> Result<Reply, Failure> {
    db.account(operation)
        .await
        .map_err(|_| Failure::Unavailable)
}
async fn password_check(
    state: &Accounts,
    db: &Database,
    operation: Request,
    password: String,
) -> Result<String, Failure> {
    let Reply::Password(phc) = run(db, operation).await? else {
        return Err(Failure::Unavailable);
    };
    let valid = state
        .hashes
        .verify_password(
            AuthConfig::production().argon2_params(),
            password,
            phc.clone(),
        )
        .await
        .map_err(|_| Failure::Unavailable)?;
    phc.filter(|_| valid).ok_or(Failure::Denied)
}
fn send(
    mail: tokio::sync::mpsc::OwnedPermit<Letter>,
    email: String,
    token: String,
    kind: &'static str,
    reply: Reply,
) -> Result<Response, Failure> {
    if matches!(reply, Reply::PlayerIdTaken) {
        return Err(Failure::PlayerIdTaken);
    }
    let Reply::Mail(send) = reply else {
        return Err(Failure::Unavailable);
    };
    mail.send(Letter {
        email,
        token,
        kind,
        send,
    });
    Ok(StatusCode::ACCEPTED.into_response())
}
fn finish(state: &Accounts, reply: Reply, session: Option<String>) -> Result<Response, Failure> {
    let (response, previous) = match reply {
        Reply::Done => (StatusCode::NO_CONTENT.into_response(), None),
        Reply::Revoked(old) => (StatusCode::NO_CONTENT.into_response(), old),
        Reply::SignedIn {
            character,
            appearance,
            custom_look,
            previous,
        } => {
            let session = session.ok_or(Failure::Unavailable)?;
            (
                json(
                    StatusCode::OK,
                    serde_json::json!({"session":session,"appearance":appearance,
                        "character":character.to_string(),"custom_look":custom_look}),
                ),
                previous,
            )
        }
        Reply::Onboarding(onboarding) => (json(StatusCode::OK, onboarding_json(&onboarding)), None),
        Reply::Identity { identity, .. } => (
            json(
                StatusCode::OK,
                serde_json::json!({"state":"identity", "identity":identity.map(|identity| {
                    serde_json::json!({"display_name":identity.display_name, "player_id":identity.player_id})
                })}),
            ),
            None,
        ),
        Reply::PlayerIdTaken => return Err(Failure::PlayerIdTaken),
        Reply::Denied => return Err(Failure::Denied),
        _ => return Err(Failure::Unavailable),
    };
    if let Some(hash) = previous {
        let _ = state.revocations.send(hash);
    }
    Ok(response)
}

/// The onboarding state; the receipt carries only authority-computed values, never a seed.
fn onboarding_json(onboarding: &crate::persistence::accounts::Onboarding) -> serde_json::Value {
    let receipt = onboarding.receipt.as_ref().map(|receipt| {
        let genes = receipt.genetics;
        let stats = receipt.preview.stats;
        serde_json::json!({
            "instance": receipt.instance.to_string(),
            "mount": receipt.mount,
            "weapon": receipt.weapon,
            "appearance": receipt.appearance,
            "genes": [genes.vitality, genes.strength, genes.resistance, genes.agility],
            "quality_bps": receipt.preview.quality_bps,
            "rarity": receipt.preview.rarity.key(),
            "level": receipt.preview.level,
            "max_hp": stats.max_hp,
            "damage": stats.damage,
            "defense": stats.defense,
            "step_cm": stats.step_cm,
        })
    });
    // ADR-0047: the stored recipe and revision, never a new choice the request carried.
    let identity = onboarding.identity.map(|identity| {
        serde_json::json!({"recipe": identity.recipe.to_hex(), "revision": identity.revision})
    });
    serde_json::json!({
        "state": if onboarding.required { "required" } else { "completed" },
        "character": onboarding.character.to_string(),
        "receipt": receipt,
        "identity": identity,
        "identity_setup": onboarding.identity_setup.key(),
    })
}

fn optional_id(character: Option<String>) -> Result<Option<i64>, Failure> {
    character
        .map(|id| id.parse().map_err(|_| Failure::Invalid))
        .transpose()
}
