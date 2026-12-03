//! Bounded clan command and projection types for the preview storage lane.

use serde::{Deserialize, Serialize};
use tbg_world_backend::ids::Uuid128;
use tbg_world_backend::social::GuildRole;

use crate::persistence::StorageError;

pub(crate) struct Request {
    pub world: i64,
    pub actor: i64,
    pub command: Command,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Command {
    View {
        #[serde(default)]
        page: u16,
    },
    Search {
        #[serde(default)]
        query: String,
        #[serde(default)]
        page: u16,
    },
    Invites {
        #[serde(default)]
        page: u16,
    },
    Requests {
        #[serde(default)]
        page: u16,
    },
    Outgoing {
        #[serde(default)]
        page: u16,
    },
    History {
        #[serde(default)]
        page: u16,
    },
    Tags {
        characters: Vec<i64>,
    },
    Change {
        operation: u64,
        revision: u64,
        #[serde(default)]
        clan: Option<String>,
        change: Change,
    },
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Change {
    Create {
        name: String,
        tag: String,
        #[serde(default)]
        description: String,
        #[serde(default = "default_emblem")]
        emblem: String,
        #[serde(default)]
        applications: bool,
    },
    Invite {
        target: i64,
    },
    Accept {
        ticket: String,
    },
    Decline {
        ticket: String,
    },
    Revoke {
        ticket: String,
    },
    Apply {
        clan: String,
    },
    Approve {
        ticket: String,
    },
    Reject {
        ticket: String,
    },
    Remove {
        target: i64,
    },
    Transfer {
        target: i64,
    },
    SetRole {
        target: i64,
        role: String,
    },
    Settings {
        description: String,
        #[serde(default = "default_emblem")]
        emblem: String,
        applications: bool,
        #[serde(default)]
        tag: Option<String>,
    },
    Leave,
    Dissolve,
}

fn default_emblem() -> String {
    "default".to_owned()
}

impl Change {
    pub(super) fn member_bound(&self) -> bool {
        !matches!(
            self,
            Self::Create { .. } | Self::Apply { .. } | Self::Accept { .. } | Self::Decline { .. }
        )
    }

    pub(super) fn ticket(&self) -> Option<&str> {
        match self {
            Self::Accept { ticket }
            | Self::Decline { ticket }
            | Self::Revoke { ticket }
            | Self::Approve { ticket }
            | Self::Reject { ticket } => Some(ticket),
            _ => None,
        }
    }

    pub(super) fn target(&self) -> Option<i64> {
        match self {
            Self::Invite { target }
            | Self::Remove { target }
            | Self::Transfer { target }
            | Self::SetRole { target, .. } => Some(*target),
            _ => None,
        }
    }

    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Create { .. } => "create",
            Self::Invite { .. } => "invite",
            Self::Accept { .. } => "accept",
            Self::Decline { .. } => "decline",
            Self::Revoke { .. } => "revoke",
            Self::Apply { .. } => "apply",
            Self::Approve { .. } => "approve",
            Self::Reject { .. } => "reject",
            Self::Remove { .. } => "remove",
            Self::Transfer { .. } => "transfer",
            Self::SetRole { .. } => "set_role",
            Self::Settings { .. } => "settings",
            Self::Leave => "leave",
            Self::Dissolve => "dissolve",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
    Ok,
    Invalid,
    Conflict,
    Forbidden,
    NotFound,
    Stale,
    Full,
    AlreadyMember,
    InsufficientFunds,
    Expired,
    Closed,
}

#[derive(Serialize)]
pub(crate) struct Reply {
    pub status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clan: Option<Clan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallet_revision: Option<u64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub members: Vec<Member>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub clans: Vec<PublicClan>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tickets: Vec<TicketView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<TagView>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<HistoryView>,
    #[serde(skip_serializing_if = "is_false")]
    pub more: bool,
}

fn is_false(value: &bool) -> bool {
    !value
}

impl Reply {
    pub(crate) fn with_status(status: Status) -> Self {
        Self {
            status,
            clan: None,
            balance: None,
            wallet_revision: None,
            members: Vec::new(),
            clans: Vec::new(),
            tickets: Vec::new(),
            tags: Vec::new(),
            history: Vec::new(),
            more: false,
        }
    }
}

#[derive(Serialize)]
pub(crate) struct Clan {
    #[serde(flatten)]
    pub public: PublicClan,
    pub description: String,
    pub emblem: String,
    pub created_at: i64,
    pub founder: i64,
    pub leader: i64,
    pub role: &'static str,
    pub experience: i64,
}

#[derive(Serialize)]
pub(crate) struct PublicClan {
    pub id: String,
    pub name: String,
    pub tag: String,
    pub score: i64,
    pub member_limit: i16,
    pub applications: bool,
    pub revision: i64,
}

#[derive(Serialize)]
pub(crate) struct Member {
    pub character: i64,
    pub name: String,
    pub role: &'static str,
}

#[derive(Serialize)]
pub(crate) struct TicketView {
    pub id: String,
    pub clan: String,
    pub name: String,
    pub tag: String,
    pub character: i64,
    pub expires: i64,
    pub revision: i64,
}

#[derive(Serialize)]
pub(crate) struct TagView {
    pub character: i64,
    pub tag: String,
}

#[derive(Serialize)]
pub(crate) struct HistoryView {
    pub actor: i64,
    pub target: Option<i64>,
    pub action: String,
    pub created_at: i64,
}

#[derive(Clone, Copy)]
pub(super) struct Scope {
    pub world: i64,
    pub actor: i64,
}

pub(super) fn uuid(value: &str) -> Option<String> {
    if value.len() != 36 {
        return None;
    }
    let canonical = Uuid128::parse_hyphenated(value).ok()?.to_hyphenated();
    value.eq_ignore_ascii_case(&canonical).then_some(canonical)
}

pub(super) fn role_from_sql(role: &str) -> Result<GuildRole, StorageError> {
    match role {
        "Leader" => Ok(GuildRole::Leader),
        "Officer" => Ok(GuildRole::Officer),
        "Member" => Ok(GuildRole::Member),
        "Recruit" => Ok(GuildRole::Recruit),
        _ => Err(StorageError::Incompatible),
    }
}

pub(super) fn role_on_wire(role: &str) -> Result<&'static str, StorageError> {
    match role_from_sql(role)? {
        GuildRole::Leader => Ok("leader"),
        GuildRole::Officer => Ok("officer"),
        GuildRole::Member => Ok("member"),
        GuildRole::Recruit => Ok("recruit"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largest_authored_clan_roster_page_fits_the_expansion_notice() {
        let mut reply = Reply::with_status(Status::Ok);
        reply.clan = Some(Clan {
            public: PublicClan {
                id: "11111111-1111-1111-1111-111111111111".into(),
                name: "a".repeat(32),
                tag: "ABCDE".into(),
                score: i64::MAX,
                member_limit: 100,
                applications: false,
                revision: i64::MAX,
            },
            description: "\\".repeat(140),
            emblem: "a".repeat(16),
            created_at: i64::MAX,
            founder: i64::MAX,
            leader: i64::MAX,
            role: "officer",
            experience: i64::MAX,
        });
        reply.more = true;
        reply.members = (0..3)
            .map(|_| Member {
                character: i64::MAX,
                name: format!("Character {}", i64::MAX),
                role: "officer",
            })
            .collect();
        let notice = tbg_world_protocol::ExpansionNotice {
            client_seq: 1,
            panel: tbg_world_protocol::ExpansionPanel::Clan,
            body: serde_json::to_string(&reply).unwrap(),
        };
        assert!(
            tbg_world_protocol::encode_server(&tbg_world_protocol::ServerMsg::Expansion(notice))
                .is_ok()
        );
    }
}
