//! Wire 1.29 clans (guilds), role governance, activity log, and bilateral alliances.

use serde::{Deserialize, Serialize};

use super::{MAX_LABEL_BYTES, valid_clan_tag, valid_optional_text, valid_text};
use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

pub const MAX_CLAN_NAME: usize = 32;
pub const MAX_CLAN_TAG: usize = 5;
pub const MAX_CLAN_DESC: usize = 160;
pub const MAX_CLAN_MEMBERS: usize = 40;
pub const MAX_CLAN_INVITES: usize = 8;
pub const MAX_CLAN_ALLIANCES: usize = 12;
pub const MAX_CLAN_LOG: usize = 16;

pub const CLAN_ROLE_LEADER: u8 = 1;
pub const CLAN_ROLE_OFFICER: u8 = 2;
pub const CLAN_ROLE_MEMBER: u8 = 3;
pub const CLAN_ROLE_RECRUIT: u8 = 4;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ClanAction {
    Inspect,
    Create {
        name: String,
        tag: String,
        emblem: u8,
        description: String,
    },
    Invite {
        target_name: String,
    },
    RespondInvite {
        guild_id: u64,
        accept: bool,
    },
    Leave,
    Kick {
        member_character_id: u64,
    },
    SetRole {
        member_character_id: u64,
        role: u8,
    },
    TransferLeadership {
        member_character_id: u64,
    },
    ProposeAlliance {
        target_tag: String,
    },
    RespondAlliance {
        other_guild_id: u64,
        accept: bool,
    },
    BreakAlliance {
        other_guild_id: u64,
    },
}

impl ClanAction {
    pub(crate) fn validate(&self, revision: u64) -> Result<(), WireError> {
        if revision > i64::MAX as u64 {
            return Err(WireError::InvalidEconomy);
        }
        match self {
            Self::Inspect | Self::Leave => Ok(()),
            Self::Create {
                name,
                tag,
                emblem,
                description,
            } => {
                if !valid_text(name, 3, MAX_CLAN_NAME)
                    || !valid_clan_tag(tag)
                    || *emblem > 15
                    || !valid_optional_text(description, MAX_CLAN_DESC)
                {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::Invite { target_name } => {
                if !valid_text(target_name, 2, MAX_LABEL_BYTES) {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::RespondInvite { guild_id, .. } => require_nonzero(&[*guild_id]),
            Self::Kick {
                member_character_id,
            }
            | Self::TransferLeadership {
                member_character_id,
            } => require_nonzero(&[*member_character_id]),
            Self::SetRole {
                member_character_id,
                role,
            } => {
                require_nonzero(&[*member_character_id])?;
                if !(CLAN_ROLE_OFFICER..=CLAN_ROLE_RECRUIT).contains(role) {
                    return Err(WireError::InvalidOrdinal);
                }
                Ok(())
            }
            Self::ProposeAlliance { target_tag } => {
                if !valid_clan_tag(target_tag) {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::RespondAlliance { other_guild_id, .. }
            | Self::BreakAlliance { other_guild_id } => require_nonzero(&[*other_guild_id]),
        }
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        match self {
            Self::Inspect => writer.append(&1u8),
            Self::Create {
                name,
                tag,
                emblem,
                description,
            } => {
                writer.append(&(2u8, *emblem))?;
                writer.text(name)?;
                writer.text(tag)?;
                writer.text(description)
            }
            Self::Invite { target_name } => {
                writer.append(&3u8)?;
                writer.text(target_name)
            }
            Self::RespondInvite { guild_id, accept } => writer.append(&(4u8, *guild_id, *accept)),
            Self::Leave => writer.append(&5u8),
            Self::Kick {
                member_character_id,
            } => writer.append(&(6u8, *member_character_id)),
            Self::SetRole {
                member_character_id,
                role,
            } => writer.append(&(7u8, *member_character_id, *role)),
            Self::TransferLeadership {
                member_character_id,
            } => writer.append(&(8u8, *member_character_id)),
            Self::ProposeAlliance { target_tag } => {
                writer.append(&9u8)?;
                writer.text(target_tag)
            }
            Self::RespondAlliance {
                other_guild_id,
                accept,
            } => writer.append(&(10u8, *other_guild_id, *accept)),
            Self::BreakAlliance { other_guild_id } => writer.append(&(11u8, *other_guild_id)),
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match reader.take::<u8>()? {
            1 => Ok(Self::Inspect),
            2 => {
                let emblem = reader.take()?;
                let name = reader.text(MAX_CLAN_NAME)?;
                let tag = reader.text(MAX_CLAN_TAG)?;
                let description = reader.text(MAX_CLAN_DESC)?;
                Ok(Self::Create {
                    name,
                    tag,
                    emblem,
                    description,
                })
            }
            3 => Ok(Self::Invite {
                target_name: reader.text(MAX_LABEL_BYTES)?,
            }),
            4 => {
                let (guild_id, accept) = reader.take()?;
                Ok(Self::RespondInvite { guild_id, accept })
            }
            5 => Ok(Self::Leave),
            6 => Ok(Self::Kick {
                member_character_id: reader.take()?,
            }),
            7 => {
                let (member_character_id, role) = reader.take()?;
                Ok(Self::SetRole {
                    member_character_id,
                    role,
                })
            }
            8 => Ok(Self::TransferLeadership {
                member_character_id: reader.take()?,
            }),
            9 => Ok(Self::ProposeAlliance {
                target_tag: reader.text(MAX_CLAN_TAG)?,
            }),
            10 => {
                let (other_guild_id, accept) = reader.take()?;
                Ok(Self::RespondAlliance {
                    other_guild_id,
                    accept,
                })
            }
            11 => Ok(Self::BreakAlliance {
                other_guild_id: reader.take()?,
            }),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ClanResult {
    Ready,
    Applied,
    AlreadyInClan,
    NotInClan,
    PermissionDenied,
    NameTaken,
    TagTaken,
    TargetNotFound,
    TargetAlreadyInClan,
    ClanFull,
    InvalidInput,
    NotAtHall,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClanMemberRow {
    pub character_id: u64,
    pub name: String,
    pub role: u8,
    pub online: bool,
    pub region_id: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClanInviteRow {
    pub guild_id: u64,
    pub guild_name: String,
    pub guild_tag: String,
    pub inviter_name: String,
    pub expires_in_s: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClanAllianceRow {
    pub other_guild_id: u64,
    pub other_name: String,
    pub other_tag: String,
    /// 1 = PendingIn, 2 = PendingOut, 3 = Active.
    pub status: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClanLogRow {
    pub action: String,
    pub actor: String,
    pub detail: String,
    pub age_s: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClanInfo {
    pub guild_id: u64,
    pub name: String,
    pub tag: String,
    pub emblem: u8,
    pub description: String,
    pub self_role: u8,
    pub members: Vec<ClanMemberRow>,
    pub alliances: Vec<ClanAllianceRow>,
    pub log: Vec<ClanLogRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClanView {
    pub epoch: u64,
    pub revision: u64,
    pub result: ClanResult,
    pub clan: Option<ClanInfo>,
    pub invites: Vec<ClanInviteRow>,
}

impl ClanView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.invites.len() > MAX_CLAN_INVITES {
            return Err(WireError::InvalidCount);
        }
        if let Some(c) = &self.clan {
            require_nonzero(&[c.guild_id])?;
            if !valid_text(&c.name, 1, MAX_CLAN_NAME)
                || !valid_clan_tag(&c.tag)
                || !valid_optional_text(&c.description, MAX_CLAN_DESC)
                || !(CLAN_ROLE_LEADER..=CLAN_ROLE_RECRUIT).contains(&c.self_role)
                || c.members.len() > MAX_CLAN_MEMBERS
                || c.alliances.len() > MAX_CLAN_ALLIANCES
                || c.log.len() > MAX_CLAN_LOG
            {
                return Err(WireError::Malformed);
            }
            for m in &c.members {
                require_nonzero(&[m.character_id])?;
                if !valid_optional_text(&m.name, MAX_LABEL_BYTES)
                    || !(CLAN_ROLE_LEADER..=CLAN_ROLE_RECRUIT).contains(&m.role)
                {
                    return Err(WireError::Malformed);
                }
            }
            for a in &c.alliances {
                require_nonzero(&[a.other_guild_id])?;
                if !valid_text(&a.other_name, 1, MAX_CLAN_NAME)
                    || !valid_clan_tag(&a.other_tag)
                    || !(1..=3).contains(&a.status)
                {
                    return Err(WireError::Malformed);
                }
            }
            for l in &c.log {
                if !valid_optional_text(&l.action, 32)
                    || !valid_optional_text(&l.actor, MAX_LABEL_BYTES)
                    || !valid_optional_text(&l.detail, 96)
                {
                    return Err(WireError::Malformed);
                }
            }
        }
        for inv in &self.invites {
            require_nonzero(&[inv.guild_id])?;
            if !valid_text(&inv.guild_name, 1, MAX_CLAN_NAME)
                || !valid_clan_tag(&inv.guild_tag)
                || !valid_optional_text(&inv.inviter_name, MAX_LABEL_BYTES)
            {
                return Err(WireError::Malformed);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.epoch,
            self.revision,
            self.result,
            self.clan.is_some(),
            self.invites.len() as u8,
        ))?;
        if let Some(c) = &self.clan {
            writer.append(&(
                c.guild_id,
                c.emblem,
                c.self_role,
                c.members.len() as u8,
                c.alliances.len() as u8,
                c.log.len() as u8,
            ))?;
            writer.text(&c.name)?;
            writer.text(&c.tag)?;
            writer.text(&c.description)?;
            for m in &c.members {
                writer.append(&(m.character_id, m.role, m.online, m.region_id))?;
                writer.text(&m.name)?;
            }
            for a in &c.alliances {
                writer.append(&(a.other_guild_id, a.status))?;
                writer.text(&a.other_name)?;
                writer.text(&a.other_tag)?;
            }
            for l in &c.log {
                writer.append(&l.age_s)?;
                writer.text(&l.action)?;
                writer.text(&l.actor)?;
                writer.text(&l.detail)?;
            }
        }
        for inv in &self.invites {
            writer.append(&(inv.guild_id, inv.expires_in_s))?;
            writer.text(&inv.guild_name)?;
            writer.text(&inv.guild_tag)?;
            writer.text(&inv.inviter_name)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, revision, result, has_clan, inv_len): (u64, u64, ClanResult, bool, u8) =
            reader.take()?;
        if usize::from(inv_len) > MAX_CLAN_INVITES {
            return Err(WireError::InvalidCount);
        }
        let clan = if has_clan {
            let (guild_id, emblem, self_role, m_len, a_len, l_len): (u64, u8, u8, u8, u8, u8) =
                reader.take()?;
            if usize::from(m_len) > MAX_CLAN_MEMBERS
                || usize::from(a_len) > MAX_CLAN_ALLIANCES
                || usize::from(l_len) > MAX_CLAN_LOG
            {
                return Err(WireError::InvalidCount);
            }
            let name = reader.text(MAX_CLAN_NAME)?;
            let tag = reader.text(MAX_CLAN_TAG)?;
            let description = reader.text(MAX_CLAN_DESC)?;
            let mut members = Vec::with_capacity(usize::from(m_len));
            for _ in 0..m_len {
                let (character_id, role, online, region_id) = reader.take()?;
                let mname = reader.text(MAX_LABEL_BYTES)?;
                members.push(ClanMemberRow {
                    character_id,
                    name: mname,
                    role,
                    online,
                    region_id,
                });
            }
            let mut alliances = Vec::with_capacity(usize::from(a_len));
            for _ in 0..a_len {
                let (other_guild_id, status) = reader.take()?;
                let other_name = reader.text(MAX_CLAN_NAME)?;
                let other_tag = reader.text(MAX_CLAN_TAG)?;
                alliances.push(ClanAllianceRow {
                    other_guild_id,
                    other_name,
                    other_tag,
                    status,
                });
            }
            let mut log = Vec::with_capacity(usize::from(l_len));
            for _ in 0..l_len {
                let age_s = reader.take()?;
                let action = reader.text(32)?;
                let actor = reader.text(MAX_LABEL_BYTES)?;
                let detail = reader.text(96)?;
                log.push(ClanLogRow {
                    action,
                    actor,
                    detail,
                    age_s,
                });
            }
            Some(ClanInfo {
                guild_id,
                name,
                tag,
                emblem,
                description,
                self_role,
                members,
                alliances,
                log,
            })
        } else {
            None
        };
        let mut invites = Vec::with_capacity(usize::from(inv_len));
        for _ in 0..inv_len {
            let (guild_id, expires_in_s) = reader.take()?;
            let guild_name = reader.text(MAX_CLAN_NAME)?;
            let guild_tag = reader.text(MAX_CLAN_TAG)?;
            let inviter_name = reader.text(MAX_LABEL_BYTES)?;
            invites.push(ClanInviteRow {
                guild_id,
                guild_name,
                guild_tag,
                inviter_name,
                expires_in_s,
            });
        }
        Ok(Self {
            epoch,
            revision,
            result,
            clan,
            invites,
        })
    }
}
