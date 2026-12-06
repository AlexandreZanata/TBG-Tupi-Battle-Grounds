//! Authoritative expedition parties and chat moderation (blocks, mutes, reports) for ADR-0057.

use std::collections::BTreeSet;

use tbg_world_backend::ids::Uuid128;
use tbg_world_protocol::{
    ChatChannel, ChatStatus, MAX_PARTY_INVITES, MAX_PARTY_MEMBERS, PartyAction, PartyInviteRow,
    PartyMemberRow, PartyResult, PartyView,
};
use tokio_postgres::{Client, Transaction};

use crate::persistence::{StorageError, commit_failure, statement_failure};

#[derive(Clone, Debug)]
pub(crate) struct PartyRequest {
    pub epoch: u64,
    pub who: i64,
    pub action: PartyAction,
}

#[derive(Clone, Debug)]
pub(crate) struct PartyOutcome {
    pub view: PartyView,
    pub party_numeric_id: Option<u64>,
    pub member_ids: Vec<i64>,
}

/// Lightweight social metadata loaded once on session admission for O(1) chat routing & cargo tier.
#[derive(Clone, Debug, Default)]
pub(crate) struct SocialMeta {
    pub account_id: Option<i64>,
    pub muted_seconds_left: u32,
    pub blocked_characters: BTreeSet<i64>,
    pub guild_id: Option<u64>,
    pub guild_tag: String,
    pub party_id: Option<u64>,
    pub cargo_tier: u8,
}

#[derive(Clone, Debug)]
pub(crate) enum ChatModAction {
    Block {
        target_character_id: i64,
    },
    Unblock {
        target_character_id: i64,
    },
    Report {
        target_character_id: i64,
        channel: ChatChannel,
        excerpt: String,
        reason: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct ChatModRequest {
    pub epoch: u64,
    pub who: i64,
    pub action: ChatModAction,
}

#[derive(Clone, Debug)]
pub(crate) struct ChatModOutcome {
    pub epoch: u64,
    pub status: ChatStatus,
    pub blocked_updated: Option<(i64, bool)>,
}

async fn find_party(
    tx: &Transaction<'_>,
    who: i64,
) -> Result<Option<(String, i64, i64, Vec<i64>)>, StorageError> {
    let needle = serde_json::json!([who]);
    let Some(r) = tx
        .query_opt(
            "SELECT party_id::text, numeric_id, leader_id, member_ids_json::text
             FROM tbg_origins.parties
             WHERE member_ids_json @> $1::text::jsonb
             LIMIT 1
             FOR UPDATE",
            &[&needle.to_string()],
        )
        .await
        .map_err(statement_failure)?
    else {
        return Ok(None);
    };
    let members: Vec<i64> =
        serde_json::from_str(r.get::<_, &str>(3)).unwrap_or_else(|_| vec![r.get(2)]);
    Ok(Some((r.get(0), r.get(1), r.get(2), members)))
}

async fn find_character(tx: &Transaction<'_>, name: &str) -> Result<Option<i64>, StorageError> {
    if let Some(r) = tx
        .query_opt(
            "SELECT character_id FROM tbg_origins.player_identities
             WHERE world_id = 1 AND character_id IS NOT NULL
               AND (lower(display_name) = lower($1) OR lower(player_id) = lower($1))
             LIMIT 1",
            &[&name],
        )
        .await
        .map_err(statement_failure)?
    {
        return Ok(Some(r.get(0)));
    }
    if let Some(r) = tx
        .query_opt(
            "SELECT character_id FROM tbg_origins.account_characters
             WHERE world_id = 1 AND lower(display_name) = lower($1)
             LIMIT 1",
            &[&name],
        )
        .await
        .map_err(statement_failure)?
    {
        return Ok(Some(r.get(0)));
    }
    if let Some(rest) = name
        .strip_prefix("Explorador ")
        .or_else(|| name.strip_prefix("explorador "))
        && let Ok(cid) = rest.trim().parse::<i64>()
    {
        let ok: bool = tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM tbg_origins.characters WHERE world_id = 1 AND character_id = $1)",
                &[&cid],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        if ok {
            return Ok(Some(cid));
        }
    }
    Ok(None)
}

async fn build_party_view(
    tx: &Transaction<'_>,
    epoch: u64,
    who: i64,
    result: PartyResult,
) -> Result<PartyOutcome, StorageError> {
    let invite_rows = tx
        .query(
            "SELECT p.numeric_id,
                    COALESCE(a.display_name, 'Explorador ' || i.inviter_character_id),
                    GREATEST(0, EXTRACT(EPOCH FROM i.expires_at - clock_timestamp()))::float8
             FROM tbg_origins.party_invites i
             JOIN tbg_origins.parties p ON p.party_id = i.party_id
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = 1 AND a.character_id = i.inviter_character_id
             WHERE i.world_id = 1 AND i.target_character_id = $1
               AND i.status = 'pending' AND i.expires_at > clock_timestamp()
             ORDER BY i.invite_id DESC
             LIMIT $2",
            &[&who, &(MAX_PARTY_INVITES as i64)],
        )
        .await
        .map_err(statement_failure)?;
    let invites: Vec<PartyInviteRow> = invite_rows
        .into_iter()
        .map(|r| PartyInviteRow {
            party_id: u64::try_from(r.get::<_, i64>(0)).unwrap_or(1),
            inviter_name: r.get(1),
            expires_in_s: r.get::<_, f64>(2).ceil().clamp(0.0, 65535.0) as u16,
        })
        .collect();

    let Some((_, numeric_id, leader_id, member_ids)) = find_party(tx, who).await? else {
        return Ok(PartyOutcome {
            view: PartyView {
                epoch,
                result,
                party_id: 0,
                self_leader: false,
                members: Vec::new(),
                invites,
            },
            party_numeric_id: None,
            member_ids: Vec::new(),
        });
    };

    let name_rows = tx
        .query(
            "SELECT c.character_id,
                    COALESCE(a.display_name, 'Explorador ' || c.character_id),
                    COALESCE(l.region_id, 1)
             FROM tbg_origins.characters c
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = c.world_id AND a.character_id = c.character_id
             LEFT JOIN tbg_origins.character_locations l
               ON l.world_id = c.world_id AND l.character_id = c.character_id
             WHERE c.world_id = 1 AND c.character_id = ANY($1)",
            &[&member_ids],
        )
        .await
        .map_err(statement_failure)?;
    let mut meta: std::collections::BTreeMap<i64, (String, u16)> =
        std::collections::BTreeMap::new();
    for r in name_rows {
        meta.insert(
            r.get(0),
            (r.get(1), u16::try_from(r.get::<_, i64>(2)).unwrap_or(1)),
        );
    }
    let members: Vec<PartyMemberRow> = member_ids
        .iter()
        .take(MAX_PARTY_MEMBERS)
        .map(|&cid| {
            let (name, region_id) = meta
                .get(&cid)
                .cloned()
                .unwrap_or_else(|| (format!("Explorador {cid}"), 1));
            PartyMemberRow {
                character_id: u64::try_from(cid).unwrap_or(1),
                name,
                leader: cid == leader_id,
                online: false, // Stamped live by runtime Owner.
                region_id,
                hp_pct: 100,
            }
        })
        .collect();

    let pid = u64::try_from(numeric_id).unwrap_or(1);
    Ok(PartyOutcome {
        view: PartyView {
            epoch,
            result,
            party_id: pid,
            self_leader: leader_id == who,
            members,
            invites,
        },
        party_numeric_id: Some(pid),
        member_ids,
    })
}

pub(crate) async fn perform_party(
    client: &mut Client,
    req: PartyRequest,
) -> Result<PartyOutcome, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    let mut result = PartyResult::Ready;

    match &req.action {
        PartyAction::Inspect => {}
        PartyAction::Create => {
            if find_party(&tx, req.who).await?.is_some() {
                result = PartyResult::AlreadyInParty;
            } else {
                let pid = Uuid128::random_v4()
                    .map_err(|_| StorageError::Conflict)?
                    .to_hyphenated();
                let json = serde_json::json!([req.who]).to_string();
                tx.execute(
                    "INSERT INTO tbg_origins.parties (party_id, leader_id, member_ids_json, max_size)
                     VALUES ($1::text::uuid, $2, $3::text::jsonb, $4)",
                    &[&pid, &req.who, &json, &(MAX_PARTY_MEMBERS as i16)],
                )
                .await
                .map_err(statement_failure)?;
                result = PartyResult::Applied;
            }
        }
        PartyAction::Invite { target_name } => {
            let existing = find_party(&tx, req.who).await?;
            let (party_uuid, leader_id, members) = match existing {
                Some((u, _, l, m)) => (u, l, m),
                None => {
                    // Auto-create a party when inviting solo.
                    let pid = Uuid128::random_v4()
                        .map_err(|_| StorageError::Conflict)?
                        .to_hyphenated();
                    let json = serde_json::json!([req.who]).to_string();
                    tx.execute(
                        "INSERT INTO tbg_origins.parties (party_id, leader_id, member_ids_json, max_size)
                         VALUES ($1::text::uuid, $2, $3::text::jsonb, $4)",
                        &[&pid, &req.who, &json, &(MAX_PARTY_MEMBERS as i16)],
                    )
                    .await
                    .map_err(statement_failure)?;
                    (pid, req.who, vec![req.who])
                }
            };
            if leader_id != req.who {
                result = PartyResult::NotLeader;
            } else if members.len() >= MAX_PARTY_MEMBERS {
                result = PartyResult::PartyFull;
            } else if let Some(target_id) = find_character(&tx, target_name).await? {
                if find_party(&tx, target_id).await?.is_some() {
                    result = PartyResult::TargetInParty;
                } else {
                    tx.execute(
                        "INSERT INTO tbg_origins.party_invites (
                             world_id, party_id, target_character_id, inviter_character_id, expires_at
                         )
                         VALUES (1, $1::text::uuid, $2, $3, clock_timestamp() + interval '5 minutes')",
                        &[&party_uuid, &target_id, &req.who],
                    )
                    .await
                    .map_err(statement_failure)?;
                    result = PartyResult::Applied;
                }
            } else {
                result = PartyResult::TargetNotFound;
            }
        }
        PartyAction::RespondInvite { party_id, accept } => {
            let pnum = i64::try_from(*party_id).map_err(|_| StorageError::RejectedOperation)?;
            let row = tx
                .query_opt(
                    "SELECT i.invite_id, p.party_id::text, p.member_ids_json::text
                     FROM tbg_origins.party_invites i
                     JOIN tbg_origins.parties p ON p.party_id = i.party_id
                     WHERE i.world_id = 1 AND i.target_character_id = $1
                       AND p.numeric_id = $2 AND i.status = 'pending'
                       AND i.expires_at > clock_timestamp()
                     ORDER BY i.invite_id DESC LIMIT 1
                     FOR UPDATE OF p",
                    &[&req.who, &pnum],
                )
                .await
                .map_err(statement_failure)?;
            match row {
                None => result = PartyResult::Unavailable,
                Some(r) => {
                    let inv_id: i64 = r.get(0);
                    let puuid: String = r.get(1);
                    let mut members: Vec<i64> =
                        serde_json::from_str(r.get::<_, &str>(2)).unwrap_or_default();
                    if !*accept {
                        tx.execute(
                            "UPDATE tbg_origins.party_invites SET status = 'declined' WHERE invite_id = $1",
                            &[&inv_id],
                        )
                        .await
                        .map_err(statement_failure)?;
                        result = PartyResult::Applied;
                    } else if find_party(&tx, req.who).await?.is_some() {
                        result = PartyResult::AlreadyInParty;
                    } else if members.len() >= MAX_PARTY_MEMBERS {
                        result = PartyResult::PartyFull;
                    } else {
                        members.push(req.who);
                        let json = serde_json::json!(members).to_string();
                        tx.execute(
                            "UPDATE tbg_origins.parties
                             SET member_ids_json = $2::text::jsonb, updated_at = clock_timestamp()
                             WHERE party_id = $1::text::uuid",
                            &[&puuid, &json],
                        )
                        .await
                        .map_err(statement_failure)?;
                        tx.execute(
                            "UPDATE tbg_origins.party_invites SET status = 'accepted' WHERE invite_id = $1",
                            &[&inv_id],
                        )
                        .await
                        .map_err(statement_failure)?;
                        result = PartyResult::Applied;
                    }
                }
            }
        }
        PartyAction::Leave => {
            if let Some((puuid, _, leader_id, mut members)) = find_party(&tx, req.who).await? {
                members.retain(|&m| m != req.who);
                if members.is_empty() {
                    tx.execute(
                        "DELETE FROM tbg_origins.parties WHERE party_id = $1::text::uuid",
                        &[&puuid],
                    )
                    .await
                    .map_err(statement_failure)?;
                } else {
                    let next_leader = if leader_id == req.who {
                        members[0]
                    } else {
                        leader_id
                    };
                    let json = serde_json::json!(members).to_string();
                    tx.execute(
                        "UPDATE tbg_origins.parties
                         SET leader_id = $2, member_ids_json = $3::text::jsonb, updated_at = clock_timestamp()
                         WHERE party_id = $1::text::uuid",
                        &[&puuid, &next_leader, &json],
                    )
                    .await
                    .map_err(statement_failure)?;
                }
                result = PartyResult::Applied;
            } else {
                result = PartyResult::NotInParty;
            }
        }
        PartyAction::Kick {
            member_character_id,
        } => {
            let target =
                i64::try_from(*member_character_id).map_err(|_| StorageError::RejectedOperation)?;
            if let Some((puuid, _, leader_id, mut members)) = find_party(&tx, req.who).await? {
                if leader_id != req.who || target == req.who {
                    result = PartyResult::NotLeader;
                } else if members.contains(&target) {
                    members.retain(|&m| m != target);
                    let json = serde_json::json!(members).to_string();
                    tx.execute(
                        "UPDATE tbg_origins.parties
                         SET member_ids_json = $2::text::jsonb, updated_at = clock_timestamp()
                         WHERE party_id = $1::text::uuid",
                        &[&puuid, &json],
                    )
                    .await
                    .map_err(statement_failure)?;
                    result = PartyResult::Applied;
                } else {
                    result = PartyResult::TargetNotFound;
                }
            } else {
                result = PartyResult::NotInParty;
            }
        }
    }

    let out = build_party_view(&tx, req.epoch, req.who, result).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(out)
}

/// Fast single-pass admission loader for clan/party/blocks/mute/cargo tier.
pub(crate) async fn load_social_meta(
    client: &mut Client,
    who: i64,
    active_mount: Option<u64>,
    mount_capacity: u16,
) -> Result<SocialMeta, StorageError> {
    let mut meta = SocialMeta::default();
    if let Some(r) = client
        .query_opt(
            "SELECT g.numeric_id, g.tag
             FROM tbg_origins.guild_members m
             JOIN tbg_origins.guilds g ON g.world_id = m.world_id AND g.guild_id = m.guild_id
             WHERE m.world_id = 1 AND m.character_id = $1 AND g.state = 'active'",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    {
        meta.guild_id = u64::try_from(r.get::<_, i64>(0)).ok();
        meta.guild_tag = r.get(1);
    }

    let needle = serde_json::json!([who]).to_string();
    if let Some(r) = client
        .query_opt(
            "SELECT numeric_id FROM tbg_origins.parties WHERE member_ids_json @> $1::text::jsonb LIMIT 1",
            &[&needle],
        )
        .await
        .map_err(statement_failure)?
    {
        meta.party_id = u64::try_from(r.get::<_, i64>(0)).ok();
    }

    if let Some(r) = client
        .query_opt(
            "SELECT a.account_id,
                    GREATEST(0, COALESCE(EXTRACT(EPOCH FROM m.muted_until - clock_timestamp()), 0))::float8
             FROM tbg_origins.account_characters a
             LEFT JOIN tbg_origins.account_mutes m ON m.account_id = a.account_id
             WHERE a.world_id = 1 AND a.character_id = $1",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
    {
        let acct: i64 = r.get(0);
        meta.account_id = Some(acct);
        meta.muted_seconds_left = r.get::<_, f64>(1).ceil().clamp(0.0, u32::MAX as f64) as u32;
        let blocked = client
            .query(
                "SELECT ac.character_id
                 FROM tbg_origins.blocked_accounts b
                 JOIN tbg_origins.account_characters ac
                   ON ac.world_id = 1 AND ac.account_id = b.blocked_id
                 WHERE b.blocker_id = $1",
                &[&acct],
            )
            .await
            .map_err(statement_failure)?;
        for b in blocked {
            meta.blocked_characters.insert(b.get(0));
        }
    }

    if let Some(mid) = active_mount.and_then(|v| i64::try_from(v).ok()) {
        let used: i64 = client
            .query_one(
                "SELECT COALESCE(sum(quantity), 0)::bigint FROM tbg_origins.mount_cargo_items
                 WHERE world_id = 1 AND owner_character_id = $1 AND mount_instance_id = $2",
                &[&who, &mid],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        let used_u16 = used.clamp(0, i64::from(u16::MAX)) as u16;
        meta.cargo_tier =
            tbg_world_core::content::CaravanConfig::cargo_visual_tier(used_u16, mount_capacity);
    }

    Ok(meta)
}

pub(crate) async fn perform_chat_moderation(
    client: &mut Client,
    req: ChatModRequest,
) -> Result<ChatModOutcome, StorageError> {
    let tx = client.transaction().await.map_err(statement_failure)?;
    match req.action {
        ChatModAction::Block {
            target_character_id,
        } => {
            if target_character_id != req.who {
                tx.execute(
                    "INSERT INTO tbg_origins.blocked_accounts (blocker_id, blocked_id)
                     SELECT a1.account_id, a2.account_id
                     FROM tbg_origins.account_characters a1
                     JOIN tbg_origins.account_characters a2 ON a2.world_id = 1 AND a2.character_id = $2
                     WHERE a1.world_id = 1 AND a1.character_id = $1
                       AND a1.account_id <> a2.account_id
                     ON CONFLICT DO NOTHING",
                    &[&req.who, &target_character_id],
                )
                .await
                .map_err(statement_failure)?;
            }
            tx.commit().await.map_err(commit_failure)?;
            Ok(ChatModOutcome {
                epoch: req.epoch,
                status: ChatStatus::BlockedUpdated,
                blocked_updated: Some((target_character_id, true)),
            })
        }
        ChatModAction::Unblock {
            target_character_id,
        } => {
            tx.execute(
                "DELETE FROM tbg_origins.blocked_accounts b
                 USING tbg_origins.account_characters a1, tbg_origins.account_characters a2
                 WHERE a1.world_id = 1 AND a1.character_id = $1
                   AND a2.world_id = 1 AND a2.character_id = $2
                   AND b.blocker_id = a1.account_id AND b.blocked_id = a2.account_id",
                &[&req.who, &target_character_id],
            )
            .await
            .map_err(statement_failure)?;
            tx.commit().await.map_err(commit_failure)?;
            Ok(ChatModOutcome {
                epoch: req.epoch,
                status: ChatStatus::BlockedUpdated,
                blocked_updated: Some((target_character_id, false)),
            })
        }
        ChatModAction::Report {
            target_character_id,
            channel,
            excerpt,
            reason,
        } => {
            let chan = match channel {
                ChatChannel::Clan => "clan",
                ChatChannel::Party => "party",
                _ => "local",
            };
            tx.execute(
                "INSERT INTO tbg_origins.chat_reports (
                     world_id, reporter_character_id, target_character_id,
                     channel, message_excerpt, reason
                 )
                 VALUES (1, $1, $2, $3, $4, $5)",
                &[&req.who, &target_character_id, &chan, &excerpt, &reason],
            )
            .await
            .map_err(statement_failure)?;
            tx.commit().await.map_err(commit_failure)?;
            Ok(ChatModOutcome {
                epoch: req.epoch,
                status: ChatStatus::Reported,
                blocked_updated: None,
            })
        }
    }
}
