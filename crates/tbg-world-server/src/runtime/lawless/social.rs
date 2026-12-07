//! Runtime clan/alliance/party orchestration and AOI/Clan/Party scoped chat with rate limiting.

use std::time::Duration;

use tbg_world_core::CharacterId;
use tbg_world_protocol::{
    ChatAction, ChatChannel, ChatNotice, ChatStatus, ClanAction, PartyAction, ResultCode, ServerMsg,
};
use tokio::sync::oneshot::error::TryRecvError;
use tokio::time::Instant;

use super::PendingOp;
use crate::persistence::{
    clan::ClanRequest,
    social::{ChatModAction, ChatModRequest, PartyRequest},
};
use crate::runtime::Owner;

impl Owner {
    pub(crate) fn start_clan(
        &mut self,
        character: CharacterId,
        revision: u64,
        action: ClanAction,
    ) -> ResultCode {
        let enabled = self.catalog.lawless_or_default().flags.clans_enabled;
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::Busy;
        };
        if resident.lawless.pending_clan.is_some() {
            return ResultCode::Busy;
        }
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::Busy;
        };
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        let req = ClanRequest {
            epoch: session.epoch().get(),
            revision,
            who,
            action,
            enabled,
        };
        let Ok(rx) = self.db.try_clan(req) else {
            return ResultCode::Busy;
        };
        resident.lawless.pending_clan = Some(PendingOp { slot, rx });
        ResultCode::Accepted
    }

    pub(crate) fn start_party(
        &mut self,
        character: CharacterId,
        action: PartyAction,
    ) -> ResultCode {
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::Busy;
        };
        if resident.lawless.pending_party.is_some() {
            return ResultCode::Busy;
        }
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::Busy;
        };
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        let req = PartyRequest {
            epoch: session.epoch().get(),
            who,
            action,
        };
        let Ok(rx) = self.db.try_party(req) else {
            return ResultCode::Busy;
        };
        resident.lawless.pending_party = Some(PendingOp { slot, rx });
        ResultCode::Accepted
    }

    pub(crate) fn handle_chat(
        &mut self,
        character: CharacterId,
        action: ChatAction,
        now: Instant,
    ) -> ResultCode {
        let lawless_cfg = self.catalog.lawless_or_default().clone();
        match action {
            ChatAction::Block {
                target_character_id,
            } => {
                let Ok(target) = i64::try_from(target_character_id) else {
                    return ResultCode::InvalidIntent;
                };
                self.dispatch_chat_mod(
                    character,
                    ChatModAction::Block {
                        target_character_id: target,
                    },
                )
            }
            ChatAction::Unblock {
                target_character_id,
            } => {
                let Ok(target) = i64::try_from(target_character_id) else {
                    return ResultCode::InvalidIntent;
                };
                self.dispatch_chat_mod(
                    character,
                    ChatModAction::Unblock {
                        target_character_id: target,
                    },
                )
            }
            ChatAction::Report {
                target_character_id,
                channel,
                excerpt,
                reason,
            } => {
                let Ok(target) = i64::try_from(target_character_id) else {
                    return ResultCode::InvalidIntent;
                };
                self.dispatch_chat_mod(
                    character,
                    ChatModAction::Report {
                        target_character_id: target,
                        channel,
                        excerpt,
                        reason,
                    },
                )
            }
            ChatAction::Send { channel, text } => {
                if !lawless_cfg.flags.local_chat_enabled && channel == ChatChannel::Local {
                    return ResultCode::RuleRejected;
                }
                let (epoch, sender_name, clan_tag, guild_id, party_id, handle) = {
                    let Some(resident) = self.residents.get_mut(&character) else {
                        return ResultCode::Busy;
                    };
                    let Some(session) = resident.session.as_ref() else {
                        return ResultCode::Busy;
                    };
                    let epoch = session.epoch().get();
                    // Check account mute.
                    if resident
                        .lawless
                        .muted_until
                        .is_some_and(|until| now < until)
                    {
                        if let Some(slot) = session.reserve_control() {
                            let _ = session.send(
                                ServerMsg::Chat(ChatNotice {
                                    epoch,
                                    status: ChatStatus::Muted,
                                    channel,
                                    sender_character_id: character.get(),
                                    sender_name: String::new(),
                                    clan_tag: String::new(),
                                    text: String::new(),
                                }),
                                slot,
                                now,
                            );
                        }
                        return ResultCode::Accepted;
                    }
                    // Sliding-window rate limit (default 5 messages / 10s).
                    let window =
                        Duration::from_secs(u64::from(lawless_cfg.chat.rate_limit_window_s));
                    while resident
                        .lawless
                        .chat_stamps
                        .front()
                        .is_some_and(|t| now.saturating_duration_since(*t) >= window)
                    {
                        resident.lawless.chat_stamps.pop_front();
                    }
                    if resident.lawless.chat_stamps.len()
                        >= usize::from(lawless_cfg.chat.rate_limit_count)
                    {
                        if let Some(slot) = session.reserve_control() {
                            let _ = session.send(
                                ServerMsg::Chat(ChatNotice {
                                    epoch,
                                    status: ChatStatus::RateLimited,
                                    channel,
                                    sender_character_id: character.get(),
                                    sender_name: String::new(),
                                    clan_tag: String::new(),
                                    text: String::new(),
                                }),
                                slot,
                                now,
                            );
                        }
                        return ResultCode::Accepted;
                    }
                    resident.lawless.chat_stamps.push_back(now);
                    let name = resident
                        .public_identity
                        .as_ref()
                        .map(|p| p.profile.display_name.clone())
                        .unwrap_or_else(|| format!("Explorador {}", character.get()));
                    (
                        epoch,
                        name,
                        resident.lawless.guild_tag.clone(),
                        resident.lawless.guild_id,
                        resident.lawless.party_id,
                        resident.handle,
                    )
                };

                let sender_i64 = character.get() as i64;
                let recipients: Vec<CharacterId> = match channel {
                    ChatChannel::Local => {
                        let Some(region) = self.world.region(handle.region) else {
                            return ResultCode::RuleRejected;
                        };
                        let Ok(view) = region.entity_view(handle) else {
                            return ResultCode::RuleRejected;
                        };
                        region
                            .nearby_characters(view.pose.position, lawless_cfg.chat.local_radius_cm)
                    }
                    ChatChannel::Clan => {
                        let Some(gid) = guild_id else {
                            if let Some(resident) = self.residents.get(&character)
                                && let Some(session) = resident.session.as_ref()
                                && let Some(slot) = session.reserve_control()
                            {
                                let _ = session.send(
                                    ServerMsg::Chat(ChatNotice {
                                        epoch,
                                        status: ChatStatus::NoChannel,
                                        channel,
                                        sender_character_id: character.get(),
                                        sender_name,
                                        clan_tag,
                                        text: String::new(),
                                    }),
                                    slot,
                                    now,
                                );
                            }
                            return ResultCode::Accepted;
                        };
                        self.residents
                            .iter()
                            .filter(|(_, r)| r.session.is_some() && r.lawless.guild_id == Some(gid))
                            .map(|(&id, _)| id)
                            .collect()
                    }
                    ChatChannel::Party => {
                        let Some(pid) = party_id else {
                            if let Some(resident) = self.residents.get(&character)
                                && let Some(session) = resident.session.as_ref()
                                && let Some(slot) = session.reserve_control()
                            {
                                let _ = session.send(
                                    ServerMsg::Chat(ChatNotice {
                                        epoch,
                                        status: ChatStatus::NoChannel,
                                        channel,
                                        sender_character_id: character.get(),
                                        sender_name,
                                        clan_tag,
                                        text: String::new(),
                                    }),
                                    slot,
                                    now,
                                );
                            }
                            return ResultCode::Accepted;
                        };
                        self.residents
                            .iter()
                            .filter(|(_, r)| r.session.is_some() && r.lawless.party_id == Some(pid))
                            .map(|(&id, _)| id)
                            .collect()
                    }
                    ChatChannel::System => return ResultCode::InvalidIntent,
                };

                for target_id in recipients {
                    let Some(target) = self.residents.get(&target_id) else {
                        continue;
                    };
                    if target_id != character && target.lawless.blocked.contains(&sender_i64) {
                        continue;
                    }
                    let Some(session) = target.session.as_ref() else {
                        continue;
                    };
                    if let Some(slot) = session.reserve_control() {
                        let _ = session.send(
                            ServerMsg::Chat(ChatNotice {
                                epoch: session.epoch().get(),
                                status: ChatStatus::Delivered,
                                channel,
                                sender_character_id: character.get(),
                                sender_name: sender_name.clone(),
                                clan_tag: clan_tag.clone(),
                                text: text.clone(),
                            }),
                            slot,
                            now,
                        );
                    }
                }
                ResultCode::Accepted
            }
        }
    }

    fn dispatch_chat_mod(&mut self, character: CharacterId, action: ChatModAction) -> ResultCode {
        let Some(resident) = self.residents.get_mut(&character) else {
            return ResultCode::Busy;
        };
        if resident.lawless.pending_chat_mod.is_some() {
            return ResultCode::Busy;
        }
        let Some(session) = resident.session.as_ref() else {
            return ResultCode::Busy;
        };
        let Ok(who) = i64::try_from(character.get()) else {
            return ResultCode::InvalidIntent;
        };
        let Some(slot) = session.reserve_control() else {
            return ResultCode::Busy;
        };
        let Ok(rx) = self.db.try_chat_mod(ChatModRequest {
            epoch: session.epoch().get(),
            who,
            action,
        }) else {
            return ResultCode::Busy;
        };
        resident.lawless.pending_chat_mod = Some(PendingOp { slot, rx });
        ResultCode::Accepted
    }

    pub(super) fn advance_clans_parties_chat(&mut self, now: Instant) {
        let ids: Vec<CharacterId> = self.residents.keys().copied().collect();
        for cid in ids {
            let mut completed_clan = None;
            let mut completed_party = None;
            {
                let Some(resident) = self.residents.get_mut(&cid) else {
                    continue;
                };
                if let Some(pending) = &mut resident.lawless.pending_clan {
                    match pending.rx.try_recv() {
                        Ok(Ok(outcome)) => {
                            let pending = resident.lawless.pending_clan.take().unwrap();
                            completed_clan = Some((pending, outcome));
                        }
                        Ok(Err(_)) | Err(TryRecvError::Closed) => {
                            resident.lawless.pending_clan = None;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                }
                if let Some(pending) = &mut resident.lawless.pending_party {
                    match pending.rx.try_recv() {
                        Ok(Ok(outcome)) => {
                            let pending = resident.lawless.pending_party.take().unwrap();
                            completed_party = Some((pending, outcome));
                        }
                        Ok(Err(_)) | Err(TryRecvError::Closed) => {
                            resident.lawless.pending_party = None;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                }
                if let Some(pending) = &mut resident.lawless.pending_chat_mod {
                    match pending.rx.try_recv() {
                        Ok(Ok(outcome)) => {
                            let pending = resident.lawless.pending_chat_mod.take().unwrap();
                            if let Some((target, blocked)) = outcome.blocked_updated {
                                if blocked {
                                    resident.lawless.blocked.insert(target);
                                } else {
                                    resident.lawless.blocked.remove(&target);
                                }
                            }
                            if let Some(session) = resident.session.as_ref() {
                                let _ = session.send(
                                    ServerMsg::Chat(ChatNotice {
                                        epoch: outcome.epoch,
                                        status: outcome.status,
                                        channel: ChatChannel::Local,
                                        sender_character_id: cid.get(),
                                        sender_name: String::new(),
                                        clan_tag: String::new(),
                                        text: String::new(),
                                    }),
                                    pending.slot,
                                    now,
                                );
                            }
                        }
                        Ok(Err(_)) | Err(TryRecvError::Closed) => {
                            resident.lawless.pending_chat_mod = None;
                        }
                        Err(TryRecvError::Empty) => {}
                    }
                }
            }

            if let Some((pending, mut outcome)) = completed_clan {
                // Stamp live online flags and region_id from self.residents!
                if let Some(clan) = &mut outcome.view.clan {
                    for member in &mut clan.members {
                        if let Some(mcid) = CharacterId::new(member.character_id)
                            && let Some(r) = self.residents.get(&mcid)
                            && r.session.is_some()
                        {
                            member.online = true;
                            member.region_id = u16::try_from(r.handle.region.get()).unwrap_or(1);
                        }
                    }
                }
                if let Some(resident) = self.residents.get_mut(&cid) {
                    resident.lawless.guild_id = outcome.guild_numeric_id;
                    resident.lawless.guild_tag = outcome.guild_tag.clone();
                    if let Some(session) = resident.session.as_ref() {
                        let _ = session.send(ServerMsg::Clan(outcome.view), pending.slot, now);
                    }
                }
                // Sync cached guild_id for online clan members so Clan Chat stays immediate.
                for mid in outcome.member_ids {
                    if let Some(mcid) = u64::try_from(mid).ok().and_then(CharacterId::new)
                        && let Some(r) = self.residents.get_mut(&mcid)
                    {
                        r.lawless.guild_id = outcome.guild_numeric_id;
                        r.lawless.guild_tag = outcome.guild_tag.clone();
                    }
                }
            }

            if let Some((pending, mut outcome)) = completed_party {
                for member in &mut outcome.view.members {
                    if let Some(mcid) = CharacterId::new(member.character_id)
                        && let Some(r) = self.residents.get(&mcid)
                        && r.session.is_some()
                    {
                        member.online = true;
                        member.region_id = u16::try_from(r.handle.region.get()).unwrap_or(1);
                        if let Some(view) = self
                            .world
                            .region(r.handle.region)
                            .and_then(|reg| reg.entity_view(r.handle).ok())
                        {
                            member.hp_pct = if view.max_hp > 0 {
                                ((u32::from(view.hp) * 100) / u32::from(view.max_hp)).min(100) as u8
                            } else {
                                0
                            };
                        }
                    }
                }
                if let Some(resident) = self.residents.get_mut(&cid) {
                    resident.lawless.party_id = outcome.party_numeric_id;
                    if let Some(session) = resident.session.as_ref() {
                        let _ = session.send(ServerMsg::Party(outcome.view), pending.slot, now);
                    }
                }
                for mid in outcome.member_ids {
                    if let Some(mcid) = u64::try_from(mid).ok().and_then(CharacterId::new)
                        && let Some(r) = self.residents.get_mut(&mcid)
                    {
                        r.lawless.party_id = outcome.party_numeric_id;
                    }
                }
            }
        }
    }
}
