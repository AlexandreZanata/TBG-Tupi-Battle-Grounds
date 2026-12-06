//! Wire 1.29 expedition parties and AOI/Clan/Party scoped text chat with block and report actions.

use serde::{Deserialize, Serialize};

use super::{MAX_CLAN_TAG, MAX_LABEL_BYTES, valid_optional_text, valid_text};
use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

pub const MAX_PARTY_MEMBERS: usize = 5;
pub const MAX_PARTY_INVITES: usize = 6;
pub const MAX_CHAT_BYTES: usize = 200;
const MAX_REPORT_REASON: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PartyAction {
    Inspect,
    Create,
    Invite { target_name: String },
    RespondInvite { party_id: u64, accept: bool },
    Leave,
    Kick { member_character_id: u64 },
}

impl PartyAction {
    pub(crate) fn validate(&self, revision: u64) -> Result<(), WireError> {
        if revision > i64::MAX as u64 {
            return Err(WireError::InvalidEconomy);
        }
        match self {
            Self::Inspect | Self::Create | Self::Leave => Ok(()),
            Self::Invite { target_name } => {
                if !valid_text(target_name, 2, MAX_LABEL_BYTES) {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::RespondInvite { party_id, .. } => require_nonzero(&[*party_id]),
            Self::Kick {
                member_character_id,
            } => require_nonzero(&[*member_character_id]),
        }
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        match self {
            Self::Inspect => writer.append(&1u8),
            Self::Create => writer.append(&2u8),
            Self::Invite { target_name } => {
                writer.append(&3u8)?;
                writer.text(target_name)
            }
            Self::RespondInvite { party_id, accept } => writer.append(&(4u8, *party_id, *accept)),
            Self::Leave => writer.append(&5u8),
            Self::Kick {
                member_character_id,
            } => writer.append(&(6u8, *member_character_id)),
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match reader.take::<u8>()? {
            1 => Ok(Self::Inspect),
            2 => Ok(Self::Create),
            3 => Ok(Self::Invite {
                target_name: reader.text(MAX_LABEL_BYTES)?,
            }),
            4 => {
                let (party_id, accept) = reader.take()?;
                Ok(Self::RespondInvite { party_id, accept })
            }
            5 => Ok(Self::Leave),
            6 => Ok(Self::Kick {
                member_character_id: reader.take()?,
            }),
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum PartyResult {
    Ready,
    Applied,
    AlreadyInParty,
    NotInParty,
    NotLeader,
    PartyFull,
    TargetNotFound,
    TargetInParty,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartyMemberRow {
    pub character_id: u64,
    pub name: String,
    pub leader: bool,
    pub online: bool,
    pub region_id: u16,
    pub hp_pct: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartyInviteRow {
    pub party_id: u64,
    pub inviter_name: String,
    pub expires_in_s: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartyView {
    pub epoch: u64,
    pub result: PartyResult,
    pub party_id: u64,
    pub self_leader: bool,
    pub members: Vec<PartyMemberRow>,
    pub invites: Vec<PartyInviteRow>,
}

impl PartyView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.members.len() > MAX_PARTY_MEMBERS || self.invites.len() > MAX_PARTY_INVITES {
            return Err(WireError::InvalidCount);
        }
        for m in &self.members {
            require_nonzero(&[m.character_id])?;
            if !valid_optional_text(&m.name, MAX_LABEL_BYTES) || m.hp_pct > 100 {
                return Err(WireError::Malformed);
            }
        }
        for inv in &self.invites {
            require_nonzero(&[inv.party_id])?;
            if !valid_optional_text(&inv.inviter_name, MAX_LABEL_BYTES) {
                return Err(WireError::Malformed);
            }
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.epoch,
            self.result,
            self.party_id,
            self.self_leader,
            self.members.len() as u8,
            self.invites.len() as u8,
        ))?;
        for m in &self.members {
            writer.append(&(m.character_id, m.leader, m.online, m.region_id, m.hp_pct))?;
            writer.text(&m.name)?;
        }
        for inv in &self.invites {
            writer.append(&(inv.party_id, inv.expires_in_s))?;
            writer.text(&inv.inviter_name)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, result, party_id, self_leader, m_len, i_len): (
            u64,
            PartyResult,
            u64,
            bool,
            u8,
            u8,
        ) = reader.take()?;
        if usize::from(m_len) > MAX_PARTY_MEMBERS || usize::from(i_len) > MAX_PARTY_INVITES {
            return Err(WireError::InvalidCount);
        }
        let mut members = Vec::with_capacity(usize::from(m_len));
        for _ in 0..m_len {
            let (character_id, leader, online, region_id, hp_pct) = reader.take()?;
            let name = reader.text(MAX_LABEL_BYTES)?;
            members.push(PartyMemberRow {
                character_id,
                name,
                leader,
                online,
                region_id,
                hp_pct,
            });
        }
        let mut invites = Vec::with_capacity(usize::from(i_len));
        for _ in 0..i_len {
            let (party_id, expires_in_s) = reader.take()?;
            let inviter_name = reader.text(MAX_LABEL_BYTES)?;
            invites.push(PartyInviteRow {
                party_id,
                inviter_name,
                expires_in_s,
            });
        }
        Ok(Self {
            epoch,
            result,
            party_id,
            self_leader,
            members,
            invites,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[repr(u8)]
pub enum ChatChannel {
    Local = 1,
    Clan = 2,
    Party = 3,
    System = 4,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChatAction {
    Send {
        channel: ChatChannel,
        text: String,
    },
    Block {
        target_character_id: u64,
    },
    Unblock {
        target_character_id: u64,
    },
    Report {
        target_character_id: u64,
        channel: ChatChannel,
        excerpt: String,
        reason: String,
    },
}

impl ChatAction {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        match self {
            Self::Send { channel, text } => {
                if *channel == ChatChannel::System || !valid_text(text, 1, MAX_CHAT_BYTES) {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
            Self::Block {
                target_character_id,
            }
            | Self::Unblock {
                target_character_id,
            } => require_nonzero(&[*target_character_id]),
            Self::Report {
                target_character_id,
                excerpt,
                reason,
                ..
            } => {
                require_nonzero(&[*target_character_id])?;
                if !valid_text(excerpt, 1, MAX_CHAT_BYTES)
                    || !valid_text(reason, 2, MAX_REPORT_REASON)
                {
                    return Err(WireError::Malformed);
                }
                Ok(())
            }
        }
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        match self {
            Self::Send { channel, text } => {
                writer.append(&(1u8, *channel))?;
                writer.text(text)
            }
            Self::Block {
                target_character_id,
            } => writer.append(&(2u8, *target_character_id)),
            Self::Unblock {
                target_character_id,
            } => writer.append(&(3u8, *target_character_id)),
            Self::Report {
                target_character_id,
                channel,
                excerpt,
                reason,
            } => {
                writer.append(&(4u8, *target_character_id, *channel))?;
                writer.text(excerpt)?;
                writer.text(reason)
            }
        }
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        match reader.take::<u8>()? {
            1 => {
                let channel = reader.take()?;
                let text = reader.text(MAX_CHAT_BYTES)?;
                Ok(Self::Send { channel, text })
            }
            2 => Ok(Self::Block {
                target_character_id: reader.take()?,
            }),
            3 => Ok(Self::Unblock {
                target_character_id: reader.take()?,
            }),
            4 => {
                let (target_character_id, channel) = reader.take()?;
                let excerpt = reader.text(MAX_CHAT_BYTES)?;
                let reason = reader.text(MAX_REPORT_REASON)?;
                Ok(Self::Report {
                    target_character_id,
                    channel,
                    excerpt,
                    reason,
                })
            }
            _ => Err(WireError::UnknownOpcode),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ChatStatus {
    Delivered,
    RateLimited,
    Muted,
    NoChannel,
    InvalidText,
    BlockedUpdated,
    Reported,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChatNotice {
    pub epoch: u64,
    pub status: ChatStatus,
    pub channel: ChatChannel,
    pub sender_character_id: u64,
    pub sender_name: String,
    pub clan_tag: String,
    pub text: String,
}

impl ChatNotice {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if !valid_optional_text(&self.sender_name, MAX_LABEL_BYTES)
            || !valid_optional_text(&self.clan_tag, MAX_CLAN_TAG)
            || !valid_optional_text(&self.text, MAX_CHAT_BYTES)
        {
            return Err(WireError::Malformed);
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(
            self.epoch,
            self.status,
            self.channel,
            self.sender_character_id,
        ))?;
        writer.text(&self.sender_name)?;
        writer.text(&self.clan_tag)?;
        writer.text(&self.text)
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, status, channel, sender_character_id) = reader.take()?;
        let sender_name = reader.text(MAX_LABEL_BYTES)?;
        let clan_tag = reader.text(MAX_CLAN_TAG)?;
        let text = reader.text(MAX_CHAT_BYTES)?;
        Ok(Self {
            epoch,
            status,
            channel,
            sender_character_id,
            sender_name,
            clan_tag,
            text,
        })
    }
}
