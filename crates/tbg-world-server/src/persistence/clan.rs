//! Authoritative clans (guilds), roles, invites, bilateral alliances, and activity logs (ADR-0057).

use tbg_world_backend::ids::Uuid128;
use tbg_world_protocol::{
    CLAN_ROLE_LEADER, CLAN_ROLE_MEMBER, CLAN_ROLE_OFFICER, CLAN_ROLE_RECRUIT, ClanAction,
    ClanAllianceRow, ClanInfo, ClanInviteRow, ClanLogRow, ClanMemberRow, ClanResult, ClanView,
    MAX_CLAN_ALLIANCES, MAX_CLAN_INVITES, MAX_CLAN_LOG, MAX_CLAN_MEMBERS,
};
use tokio_postgres::{Client, Transaction};

use crate::persistence::{StorageError, commit_failure, statement_failure};

#[derive(Clone, Debug)]
pub(crate) struct ClanRequest {
    pub epoch: u64,
    pub revision: u64,
    pub who: i64,
    pub action: ClanAction,
    pub enabled: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ClanOutcome {
    pub view: ClanView,
    pub guild_numeric_id: Option<u64>,
    pub guild_tag: String,
    pub member_ids: Vec<i64>,
}

fn role_to_code(role: &str) -> u8 {
    match role {
        "Leader" => CLAN_ROLE_LEADER,
        "Officer" => CLAN_ROLE_OFFICER,
        "Member" => CLAN_ROLE_MEMBER,
        _ => CLAN_ROLE_RECRUIT,
    }
}

fn code_to_role(code: u8) -> &'static str {
    match code {
        CLAN_ROLE_LEADER => "Leader",
        CLAN_ROLE_OFFICER => "Officer",
        CLAN_ROLE_MEMBER => "Member",
        _ => "Recruit",
    }
}

async fn log_event(
    tx: &Transaction<'_>,
    guild_uuid: &str,
    actor: i64,
    event_type: &str,
    summary: &str,
) -> Result<(), StorageError> {
    tx.execute(
        "INSERT INTO tbg_origins.guild_activity_log (
             world_id, guild_id, actor_character_id, event_type, summary
         )
         VALUES (1, $1::text::uuid, $2, $3, $4)",
        &[&guild_uuid, &actor, &event_type, &summary],
    )
    .await
    .map_err(statement_failure)?;
    Ok(())
}

async fn find_character_by_name(
    tx: &Transaction<'_>,
    name: &str,
) -> Result<Option<i64>, StorageError> {
    if let Some(row) = tx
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
        return Ok(Some(row.get(0)));
    }
    if let Some(row) = tx
        .query_opt(
            "SELECT character_id FROM tbg_origins.account_characters
             WHERE world_id = 1 AND lower(display_name) = lower($1)
             LIMIT 1",
            &[&name],
        )
        .await
        .map_err(statement_failure)?
    {
        return Ok(Some(row.get(0)));
    }
    if let Some(rest) = name
        .strip_prefix("Explorador ")
        .or_else(|| name.strip_prefix("explorador "))
        && let Ok(cid) = rest.trim().parse::<i64>()
    {
        let exists: bool = tx
            .query_one(
                "SELECT EXISTS(SELECT 1 FROM tbg_origins.characters WHERE world_id = 1 AND character_id = $1)",
                &[&cid],
            )
            .await
            .map_err(statement_failure)?
            .get(0);
        if exists {
            return Ok(Some(cid));
        }
    }
    Ok(None)
}

async fn membership(
    tx: &Transaction<'_>,
    who: i64,
) -> Result<Option<(String, i64, String, String, i16, String, String, i64)>, StorageError> {
    Ok(tx
        .query_opt(
            "SELECT g.guild_id::text, g.numeric_id, g.name, g.tag, g.emblem_id,
                    g.description, m.role, g.revision
             FROM tbg_origins.guild_members m
             JOIN tbg_origins.guilds g ON g.world_id = m.world_id AND g.guild_id = m.guild_id
             WHERE m.world_id = 1 AND m.character_id = $1 AND g.state = 'active'",
            &[&who],
        )
        .await
        .map_err(statement_failure)?
        .map(|r| {
            (
                r.get(0),
                r.get(1),
                r.get(2),
                r.get(3),
                r.get(4),
                r.get(5),
                r.get(6),
                r.get(7),
            )
        }))
}

async fn build_view(
    tx: &Transaction<'_>,
    epoch: u64,
    who: i64,
    result: ClanResult,
) -> Result<ClanOutcome, StorageError> {
    let invites_rows = tx
        .query(
            "SELECT g.numeric_id, g.name, g.tag,
                    COALESCE(a.display_name, 'Explorador ' || i.inviter_character_id),
                    GREATEST(0, EXTRACT(EPOCH FROM i.expires_at - clock_timestamp()))::float8
             FROM tbg_origins.guild_invites i
             JOIN tbg_origins.guilds g ON g.world_id = i.world_id AND g.guild_id = i.guild_id
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = 1 AND a.character_id = i.inviter_character_id
             WHERE i.world_id = 1 AND i.target_character_id = $1
               AND i.status = 'pending' AND i.expires_at > clock_timestamp()
               AND g.state = 'active'
             ORDER BY i.invite_id DESC
             LIMIT $2",
            &[&who, &(MAX_CLAN_INVITES as i64)],
        )
        .await
        .map_err(statement_failure)?;
    let invites: Vec<ClanInviteRow> = invites_rows
        .into_iter()
        .map(|r| ClanInviteRow {
            guild_id: u64::try_from(r.get::<_, i64>(0)).unwrap_or(1),
            guild_name: r.get(1),
            guild_tag: r.get(2),
            inviter_name: r.get(3),
            expires_in_s: r.get::<_, f64>(4).ceil().clamp(0.0, u32::MAX as f64) as u32,
        })
        .collect();

    let Some((guild_uuid, numeric_id, name, tag, emblem, description, self_role_str, rev)) =
        membership(tx, who).await?
    else {
        return Ok(ClanOutcome {
            view: ClanView {
                epoch,
                revision: 1,
                result,
                clan: None,
                invites,
            },
            guild_numeric_id: None,
            guild_tag: String::new(),
            member_ids: Vec::new(),
        });
    };

    let member_rows = tx
        .query(
            "SELECT m.character_id,
                    COALESCE(a.display_name, 'Explorador ' || m.character_id),
                    m.role,
                    COALESCE(l.region_id, 1)
             FROM tbg_origins.guild_members m
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = 1 AND a.character_id = m.character_id
             LEFT JOIN tbg_origins.character_locations l
               ON l.world_id = 1 AND l.character_id = m.character_id
             WHERE m.world_id = 1 AND m.guild_id = $1::text::uuid
             ORDER BY CASE m.role WHEN 'Leader' THEN 1 WHEN 'Officer' THEN 2 WHEN 'Member' THEN 3 ELSE 4 END,
                      m.joined_at
             LIMIT $2",
            &[&guild_uuid, &(MAX_CLAN_MEMBERS as i64)],
        )
        .await
        .map_err(statement_failure)?;
    let mut members = Vec::with_capacity(member_rows.len());
    let mut member_ids = Vec::with_capacity(member_rows.len());
    for r in member_rows {
        let cid: i64 = r.get(0);
        member_ids.push(cid);
        members.push(ClanMemberRow {
            character_id: u64::try_from(cid).unwrap_or(1),
            name: r.get(1),
            role: role_to_code(r.get(2)),
            online: false, // Stamped live by runtime Owner from self.residents!
            region_id: u16::try_from(r.get::<_, i64>(3)).unwrap_or(1),
        });
    }

    let alliance_rows = tx
        .query(
            "SELECT other.numeric_id, other.name, other.tag, a.state,
                    a.proposed_by_guild_id::text = $1
             FROM tbg_origins.guild_alliances a
             JOIN tbg_origins.guilds other
               ON other.world_id = a.world_id
              AND other.guild_id = CASE WHEN a.guild_a_id = $1::text::uuid THEN a.guild_b_id ELSE a.guild_a_id END
             WHERE a.world_id = 1
               AND (a.guild_a_id = $1::text::uuid OR a.guild_b_id = $1::text::uuid)
               AND a.state IN ('pending', 'active')
               AND other.state = 'active'
             ORDER BY a.alliance_id DESC
             LIMIT $2",
            &[&guild_uuid, &(MAX_CLAN_ALLIANCES as i64)],
        )
        .await
        .map_err(statement_failure)?;
    let alliances: Vec<ClanAllianceRow> = alliance_rows
        .into_iter()
        .map(|r| {
            let st: String = r.get(3);
            let proposed_by_self: bool = r.get(4);
            let status = if st == "active" {
                3
            } else if proposed_by_self {
                2
            } else {
                1
            };
            ClanAllianceRow {
                other_guild_id: u64::try_from(r.get::<_, i64>(0)).unwrap_or(1),
                other_name: r.get(1),
                other_tag: r.get(2),
                status,
            }
        })
        .collect();

    let log_rows = tx
        .query(
            "SELECT l.event_type,
                    COALESCE(a.display_name, COALESCE('Explorador ' || l.actor_character_id, 'Sistema')),
                    l.summary,
                    GREATEST(0, EXTRACT(EPOCH FROM clock_timestamp() - l.created_at))::float8
             FROM tbg_origins.guild_activity_log l
             LEFT JOIN tbg_origins.account_characters a
               ON a.world_id = 1 AND a.character_id = l.actor_character_id
             WHERE l.world_id = 1 AND l.guild_id = $1::text::uuid
             ORDER BY l.log_id DESC
             LIMIT $2",
            &[&guild_uuid, &(MAX_CLAN_LOG as i64)],
        )
        .await
        .map_err(statement_failure)?;
    let log: Vec<ClanLogRow> = log_rows
        .into_iter()
        .map(|r| ClanLogRow {
            action: r.get(0),
            actor: r.get(1),
            detail: r.get(2),
            age_s: r.get::<_, f64>(3).clamp(0.0, u32::MAX as f64) as u32,
        })
        .collect();

    let gid = u64::try_from(numeric_id).unwrap_or(1);
    Ok(ClanOutcome {
        view: ClanView {
            epoch,
            revision: u64::try_from(rev).unwrap_or(1),
            result,
            clan: Some(ClanInfo {
                guild_id: gid,
                name,
                tag: tag.clone(),
                emblem: u8::try_from(emblem).unwrap_or(0),
                description,
                self_role: role_to_code(&self_role_str),
                members,
                alliances,
                log,
            }),
            invites,
        },
        guild_numeric_id: Some(gid),
        guild_tag: tag,
        member_ids,
    })
}

pub(crate) async fn perform(
    client: &mut Client,
    req: ClanRequest,
) -> Result<ClanOutcome, StorageError> {
    let _ = req.revision;
    let tx = client.transaction().await.map_err(statement_failure)?;
    let mut result = ClanResult::Ready;

    if !req.enabled && !matches!(req.action, ClanAction::Inspect) {
        result = ClanResult::Unavailable;
    } else {
        match &req.action {
            ClanAction::Inspect => {}
            ClanAction::Create {
                name,
                tag,
                emblem,
                description,
            } => {
                if membership(&tx, req.who).await?.is_some() {
                    result = ClanResult::AlreadyInClan;
                } else {
                    let name_taken: bool = tx
                        .query_one(
                            "SELECT EXISTS(SELECT 1 FROM tbg_origins.guilds
                                WHERE world_id = 1 AND lower(name) = lower($1) AND state = 'active')",
                            &[name],
                        )
                        .await
                        .map_err(statement_failure)?
                        .get(0);
                    let tag_taken: bool = tx
                        .query_one(
                            "SELECT EXISTS(SELECT 1 FROM tbg_origins.guilds
                                WHERE world_id = 1 AND lower(tag) = lower($1) AND state = 'active')",
                            &[tag],
                        )
                        .await
                        .map_err(statement_failure)?
                        .get(0);
                    if name_taken {
                        result = ClanResult::NameTaken;
                    } else if tag_taken {
                        result = ClanResult::TagTaken;
                    } else {
                        let gid = Uuid128::random_v4()
                            .map_err(|_| StorageError::Conflict)?
                            .to_hyphenated();
                        tx.execute(
                            "INSERT INTO tbg_origins.guilds (
                                 guild_id, world_id, name, leader_id, tag, emblem_id, description
                             )
                             VALUES ($1::text::uuid, 1, $2, $3, $4, $5, $6)",
                            &[&gid, name, &req.who, tag, &i16::from(*emblem), description],
                        )
                        .await
                        .map_err(statement_failure)?;
                        tx.execute(
                            "INSERT INTO tbg_origins.guild_members (guild_id, world_id, character_id, role)
                             VALUES ($1::text::uuid, 1, $2, 'Leader')",
                            &[&gid, &req.who],
                        )
                        .await
                        .map_err(statement_failure)?;
                        log_event(
                            &tx,
                            &gid,
                            req.who,
                            "create",
                            &format!("Fundou [{tag}] {name}"),
                        )
                        .await?;
                        result = ClanResult::Applied;
                    }
                }
            }
            ClanAction::Invite { target_name } => {
                let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                else {
                    result = ClanResult::NotInClan;
                    let out = build_view(&tx, req.epoch, req.who, result).await?;
                    tx.commit().await.map_err(commit_failure)?;
                    return Ok(out);
                };
                if !matches!(role.as_str(), "Leader" | "Officer") {
                    result = ClanResult::PermissionDenied;
                } else {
                    let count: i64 = tx
                        .query_one(
                            "SELECT count(*) FROM tbg_origins.guild_members
                             WHERE world_id = 1 AND guild_id = $1::text::uuid",
                            &[&guild_uuid],
                        )
                        .await
                        .map_err(statement_failure)?
                        .get(0);
                    if count >= MAX_CLAN_MEMBERS as i64 {
                        result = ClanResult::ClanFull;
                    } else if let Some(target_id) = find_character_by_name(&tx, target_name).await?
                    {
                        if membership(&tx, target_id).await?.is_some() {
                            result = ClanResult::TargetAlreadyInClan;
                        } else {
                            tx.execute(
                                "INSERT INTO tbg_origins.guild_invites (
                                     world_id, guild_id, target_character_id, inviter_character_id,
                                     expires_at
                                 )
                                 VALUES (1, $1::text::uuid, $2, $3, clock_timestamp() + interval '48 hours')",
                                &[&guild_uuid, &target_id, &req.who],
                            )
                            .await
                            .map_err(statement_failure)?;
                            log_event(
                                &tx,
                                &guild_uuid,
                                req.who,
                                "invite",
                                &format!("Convidou {target_name}"),
                            )
                            .await?;
                            result = ClanResult::Applied;
                        }
                    } else {
                        result = ClanResult::TargetNotFound;
                    }
                }
            }
            ClanAction::RespondInvite { guild_id, accept } => {
                let gnum = i64::try_from(*guild_id).map_err(|_| StorageError::RejectedOperation)?;
                let row = tx
                    .query_opt(
                        "SELECT i.invite_id, i.guild_id::text
                         FROM tbg_origins.guild_invites i
                         JOIN tbg_origins.guilds g ON g.world_id = i.world_id AND g.guild_id = i.guild_id
                         WHERE i.world_id = 1 AND i.target_character_id = $1
                           AND g.numeric_id = $2 AND i.status = 'pending'
                           AND i.expires_at > clock_timestamp() AND g.state = 'active'
                         ORDER BY i.invite_id DESC LIMIT 1
                         FOR UPDATE OF i",
                        &[&req.who, &gnum],
                    )
                    .await
                    .map_err(statement_failure)?;
                match row {
                    None => result = ClanResult::Unavailable,
                    Some(r) => {
                        let inv_id: i64 = r.get(0);
                        let guild_uuid: String = r.get(1);
                        if !*accept {
                            tx.execute(
                                "UPDATE tbg_origins.guild_invites SET status = 'declined' WHERE invite_id = $1",
                                &[&inv_id],
                            )
                            .await
                            .map_err(statement_failure)?;
                            result = ClanResult::Applied;
                        } else if membership(&tx, req.who).await?.is_some() {
                            result = ClanResult::AlreadyInClan;
                        } else {
                            let count: i64 = tx
                                .query_one(
                                    "SELECT count(*) FROM tbg_origins.guild_members
                                     WHERE world_id = 1 AND guild_id = $1::text::uuid",
                                    &[&guild_uuid],
                                )
                                .await
                                .map_err(statement_failure)?
                                .get(0);
                            if count >= MAX_CLAN_MEMBERS as i64 {
                                result = ClanResult::ClanFull;
                            } else {
                                tx.execute(
                                    "INSERT INTO tbg_origins.guild_members (guild_id, world_id, character_id, role)
                                     VALUES ($1::text::uuid, 1, $2, 'Recruit')",
                                    &[&guild_uuid, &req.who],
                                )
                                .await
                                .map_err(statement_failure)?;
                                tx.execute(
                                    "UPDATE tbg_origins.guild_invites SET status = 'accepted' WHERE invite_id = $1",
                                    &[&inv_id],
                                )
                                .await
                                .map_err(statement_failure)?;
                                tx.execute(
                                    "UPDATE tbg_origins.guilds SET revision = revision + 1
                                     WHERE world_id = 1 AND guild_id = $1::text::uuid",
                                    &[&guild_uuid],
                                )
                                .await
                                .map_err(statement_failure)?;
                                log_event(&tx, &guild_uuid, req.who, "join", "Entrou no clã")
                                    .await?;
                                result = ClanResult::Applied;
                            }
                        }
                    }
                }
            }
            ClanAction::Leave => {
                if let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                {
                    tx.execute(
                        "DELETE FROM tbg_origins.guild_members
                         WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                        &[&guild_uuid, &req.who],
                    )
                    .await
                    .map_err(statement_failure)?;
                    if role == "Leader" {
                        let successor: Option<i64> = tx
                            .query_opt(
                                "SELECT character_id FROM tbg_origins.guild_members
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid
                                 ORDER BY CASE role WHEN 'Officer' THEN 1 WHEN 'Member' THEN 2 ELSE 3 END, joined_at
                                 LIMIT 1",
                                &[&guild_uuid],
                            )
                            .await
                            .map_err(statement_failure)?
                            .map(|r| r.get(0));
                        if let Some(next_leader) = successor {
                            tx.execute(
                                "UPDATE tbg_origins.guild_members SET role = 'Leader'
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                                &[&guild_uuid, &next_leader],
                            )
                            .await
                            .map_err(statement_failure)?;
                            tx.execute(
                                "UPDATE tbg_origins.guilds SET leader_id = $2, revision = revision + 1
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid",
                                &[&guild_uuid, &next_leader],
                            )
                            .await
                            .map_err(statement_failure)?;
                        } else {
                            tx.execute(
                                "UPDATE tbg_origins.guilds SET state = 'disbanded', revision = revision + 1
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid",
                                &[&guild_uuid],
                            )
                            .await
                            .map_err(statement_failure)?;
                        }
                    } else {
                        log_event(&tx, &guild_uuid, req.who, "leave", "Saiu do clã").await?;
                    }
                    result = ClanResult::Applied;
                } else {
                    result = ClanResult::NotInClan;
                }
            }
            ClanAction::Kick {
                member_character_id,
            } => {
                let target = i64::try_from(*member_character_id)
                    .map_err(|_| StorageError::RejectedOperation)?;
                if let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                {
                    let target_role: Option<String> = tx
                        .query_opt(
                            "SELECT role FROM tbg_origins.guild_members
                             WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                            &[&guild_uuid, &target],
                        )
                        .await
                        .map_err(statement_failure)?
                        .map(|r| r.get(0));
                    let allowed = match (role.as_str(), target_role.as_deref()) {
                        ("Leader", Some("Officer" | "Member" | "Recruit")) => true,
                        ("Officer", Some("Member" | "Recruit")) => true,
                        _ => false,
                    };
                    if allowed && target != req.who {
                        tx.execute(
                            "DELETE FROM tbg_origins.guild_members
                             WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                            &[&guild_uuid, &target],
                        )
                        .await
                        .map_err(statement_failure)?;
                        tx.execute(
                            "UPDATE tbg_origins.guilds SET revision = revision + 1
                             WHERE world_id = 1 AND guild_id = $1::text::uuid",
                            &[&guild_uuid],
                        )
                        .await
                        .map_err(statement_failure)?;
                        log_event(
                            &tx,
                            &guild_uuid,
                            req.who,
                            "kick",
                            &format!("Removeu #{target}"),
                        )
                        .await?;
                        result = ClanResult::Applied;
                    } else {
                        result = ClanResult::PermissionDenied;
                    }
                } else {
                    result = ClanResult::NotInClan;
                }
            }
            ClanAction::SetRole {
                member_character_id,
                role: new_role_code,
            } => {
                let target = i64::try_from(*member_character_id)
                    .map_err(|_| StorageError::RejectedOperation)?;
                if let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                {
                    if role != "Leader" || target == req.who {
                        result = ClanResult::PermissionDenied;
                    } else {
                        let new_role = code_to_role(*new_role_code);
                        let updated = tx
                            .execute(
                                "UPDATE tbg_origins.guild_members SET role = $3
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                                &[&guild_uuid, &target, &new_role],
                            )
                            .await
                            .map_err(statement_failure)?;
                        if updated > 0 {
                            tx.execute(
                                "UPDATE tbg_origins.guilds SET revision = revision + 1
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid",
                                &[&guild_uuid],
                            )
                            .await
                            .map_err(statement_failure)?;
                            log_event(
                                &tx,
                                &guild_uuid,
                                req.who,
                                "role",
                                &format!("#{target} -> {new_role}"),
                            )
                            .await?;
                            result = ClanResult::Applied;
                        } else {
                            result = ClanResult::TargetNotFound;
                        }
                    }
                } else {
                    result = ClanResult::NotInClan;
                }
            }
            ClanAction::TransferLeadership {
                member_character_id,
            } => {
                let target = i64::try_from(*member_character_id)
                    .map_err(|_| StorageError::RejectedOperation)?;
                if let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                {
                    if role != "Leader" || target == req.who {
                        result = ClanResult::PermissionDenied;
                    } else {
                        let updated = tx
                            .execute(
                                "UPDATE tbg_origins.guild_members SET role = 'Leader'
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                                &[&guild_uuid, &target],
                            )
                            .await
                            .map_err(statement_failure)?;
                        if updated > 0 {
                            tx.execute(
                                "UPDATE tbg_origins.guild_members SET role = 'Officer'
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid AND character_id = $2",
                                &[&guild_uuid, &req.who],
                            )
                            .await
                            .map_err(statement_failure)?;
                            tx.execute(
                                "UPDATE tbg_origins.guilds SET leader_id = $2, revision = revision + 1
                                 WHERE world_id = 1 AND guild_id = $1::text::uuid",
                                &[&guild_uuid, &target],
                            )
                            .await
                            .map_err(statement_failure)?;
                            log_event(
                                &tx,
                                &guild_uuid,
                                req.who,
                                "leader",
                                &format!("Transferiu liderança para #{target}"),
                            )
                            .await?;
                            result = ClanResult::Applied;
                        } else {
                            result = ClanResult::TargetNotFound;
                        }
                    }
                } else {
                    result = ClanResult::NotInClan;
                }
            }
            ClanAction::ProposeAlliance { target_tag } => {
                if let Some((guild_uuid, _, _, self_tag, _, _, role, _)) =
                    membership(&tx, req.who).await?
                {
                    if !matches!(role.as_str(), "Leader" | "Officer") {
                        result = ClanResult::PermissionDenied;
                    } else if let Some(other_row) = tx
                        .query_opt(
                            "SELECT guild_id::text, tag FROM tbg_origins.guilds
                             WHERE world_id = 1 AND lower(tag) = lower($1) AND state = 'active'",
                            &[target_tag],
                        )
                        .await
                        .map_err(statement_failure)?
                    {
                        let other_uuid: String = other_row.get(0);
                        let other_tag: String = other_row.get(1);
                        if other_uuid == guild_uuid {
                            result = ClanResult::InvalidInput;
                        } else {
                            let (a, b) = if guild_uuid < other_uuid {
                                (guild_uuid.as_str(), other_uuid.as_str())
                            } else {
                                (other_uuid.as_str(), guild_uuid.as_str())
                            };
                            let exists: bool = tx
                                .query_one(
                                    "SELECT EXISTS(
                                         SELECT 1 FROM tbg_origins.guild_alliances
                                         WHERE world_id = 1 AND guild_a_id = $1::text::uuid
                                           AND guild_b_id = $2::text::uuid
                                           AND state IN ('pending', 'active')
                                     )",
                                    &[&a, &b],
                                )
                                .await
                                .map_err(statement_failure)?
                                .get(0);
                            if exists {
                                result = ClanResult::Unavailable;
                            } else {
                                tx.execute(
                                    "INSERT INTO tbg_origins.guild_alliances (
                                         world_id, guild_a_id, guild_b_id, proposed_by_guild_id, state
                                     )
                                     VALUES (1, $1::text::uuid, $2::text::uuid, $3::text::uuid, 'pending')",
                                    &[&a, &b, &guild_uuid],
                                )
                                .await
                                .map_err(statement_failure)?;
                                log_event(
                                    &tx,
                                    &guild_uuid,
                                    req.who,
                                    "ally_propose",
                                    &format!("Propôs aliança a [{other_tag}]"),
                                )
                                .await?;
                                log_event(
                                    &tx,
                                    &other_uuid,
                                    req.who,
                                    "ally_offer",
                                    &format!("Proposta de aliança de [{self_tag}]"),
                                )
                                .await?;
                                result = ClanResult::Applied;
                            }
                        }
                    } else {
                        result = ClanResult::TargetNotFound;
                    }
                } else {
                    result = ClanResult::NotInClan;
                }
            }
            ClanAction::RespondAlliance {
                other_guild_id,
                accept,
            } => {
                let onum =
                    i64::try_from(*other_guild_id).map_err(|_| StorageError::RejectedOperation)?;
                if let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                {
                    if !matches!(role.as_str(), "Leader" | "Officer") {
                        result = ClanResult::PermissionDenied;
                    } else if let Some(other_uuid) = tx
                        .query_opt(
                            "SELECT guild_id::text FROM tbg_origins.guilds
                             WHERE world_id = 1 AND numeric_id = $1 AND state = 'active'",
                            &[&onum],
                        )
                        .await
                        .map_err(statement_failure)?
                        .map(|r| r.get::<_, String>(0))
                    {
                        let (a, b) = if guild_uuid < other_uuid {
                            (guild_uuid.as_str(), other_uuid.as_str())
                        } else {
                            (other_uuid.as_str(), guild_uuid.as_str())
                        };
                        let next = if *accept { "active" } else { "broken" };
                        let updated = tx
                            .execute(
                                "UPDATE tbg_origins.guild_alliances
                                 SET state = $4, updated_at = clock_timestamp()
                                 WHERE world_id = 1 AND guild_a_id = $1::text::uuid
                                   AND guild_b_id = $2::text::uuid
                                   AND state = 'pending' AND proposed_by_guild_id <> $3::text::uuid",
                                &[&a, &b, &guild_uuid, &next],
                            )
                            .await
                            .map_err(statement_failure)?;
                        if updated > 0 {
                            let verb = if *accept {
                                "Aliança firmada"
                            } else {
                                "Aliança recusada"
                            };
                            log_event(&tx, &guild_uuid, req.who, "ally", verb).await?;
                            log_event(&tx, &other_uuid, req.who, "ally", verb).await?;
                            result = ClanResult::Applied;
                        } else {
                            result = ClanResult::Unavailable;
                        }
                    } else {
                        result = ClanResult::TargetNotFound;
                    }
                } else {
                    result = ClanResult::NotInClan;
                }
            }
            ClanAction::BreakAlliance { other_guild_id } => {
                let onum =
                    i64::try_from(*other_guild_id).map_err(|_| StorageError::RejectedOperation)?;
                if let Some((guild_uuid, _, _, _, _, _, role, _)) = membership(&tx, req.who).await?
                {
                    if !matches!(role.as_str(), "Leader" | "Officer") {
                        result = ClanResult::PermissionDenied;
                    } else if let Some(other_uuid) = tx
                        .query_opt(
                            "SELECT guild_id::text FROM tbg_origins.guilds
                             WHERE world_id = 1 AND numeric_id = $1",
                            &[&onum],
                        )
                        .await
                        .map_err(statement_failure)?
                        .map(|r| r.get::<_, String>(0))
                    {
                        let (a, b) = if guild_uuid < other_uuid {
                            (guild_uuid.as_str(), other_uuid.as_str())
                        } else {
                            (other_uuid.as_str(), guild_uuid.as_str())
                        };
                        let updated = tx
                            .execute(
                                "UPDATE tbg_origins.guild_alliances
                                 SET state = 'broken', updated_at = clock_timestamp()
                                 WHERE world_id = 1 AND guild_a_id = $1::text::uuid
                                   AND guild_b_id = $2::text::uuid
                                   AND state IN ('pending', 'active')",
                                &[&a, &b],
                            )
                            .await
                            .map_err(statement_failure)?;
                        if updated > 0 {
                            log_event(&tx, &guild_uuid, req.who, "ally_break", "Aliança rompida")
                                .await?;
                            log_event(&tx, &other_uuid, req.who, "ally_break", "Aliança rompida")
                                .await?;
                            result = ClanResult::Applied;
                        } else {
                            result = ClanResult::Unavailable;
                        }
                    } else {
                        result = ClanResult::TargetNotFound;
                    }
                } else {
                    result = ClanResult::NotInClan;
                }
            }
        }
    }

    let out = build_view(&tx, req.epoch, req.who, result).await?;
    tx.commit().await.map_err(commit_failure)?;
    Ok(out)
}
