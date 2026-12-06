//! Wire 1.29 Lawless Frontier codecs for loot bags, world events, caravans, clans, parties, and chat.

mod caravan;
mod clan;
mod loot_bag;
mod social;
mod world_event;

pub use caravan::{
    ActiveContract, CaravanAction, CaravanResult, CaravanView, CargoStack, MAX_CARGO_STACKS,
    MAX_CONTRACT_OFFERS, TransportOffer,
};
pub use clan::{
    CLAN_ROLE_LEADER, CLAN_ROLE_MEMBER, CLAN_ROLE_OFFICER, CLAN_ROLE_RECRUIT, ClanAction,
    ClanAllianceRow, ClanInfo, ClanInviteRow, ClanLogRow, ClanMemberRow, ClanResult, ClanView,
    MAX_CLAN_ALLIANCES, MAX_CLAN_DESC, MAX_CLAN_INVITES, MAX_CLAN_LOG, MAX_CLAN_MEMBERS,
    MAX_CLAN_NAME, MAX_CLAN_TAG,
};
pub use loot_bag::{
    LootBagAction, LootBagDetail, LootBagInstance, LootBagMarker, LootBagResult, LootBagsView,
    MAX_LOOT_BAG_GOODS, MAX_LOOT_BAG_INSTANCES, MAX_LOOT_BAGS,
};
pub use social::{
    ChatAction, ChatChannel, ChatNotice, ChatStatus, MAX_CHAT_BYTES, MAX_PARTY_INVITES,
    MAX_PARTY_MEMBERS, PartyAction, PartyInviteRow, PartyMemberRow, PartyResult, PartyView,
};
pub use world_event::{
    MAX_WORLD_EVENTS, WorldEventAction, WorldEventKind, WorldEventResult, WorldEventRow,
    WorldEventsView,
};

/// ADR-0057: 2-bit visual cargo tier (`0..=3`) packed into bits 6..7 of `EntityRow.standing`.
pub const STANDING_CARGO_SHIFT: u8 = 6;
pub const STANDING_CARGO_MASK: u8 = 0b11 << STANDING_CARGO_SHIFT;

pub(crate) const MAX_KEY_BYTES: usize = 64;
pub(crate) const MAX_LABEL_BYTES: usize = 64;

pub(crate) fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY_BYTES
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
}

pub(crate) fn valid_text(text: &str, min_chars: usize, max_bytes: usize) -> bool {
    let trimmed = text.trim();
    text.len() <= max_bytes
        && trimmed.chars().count() >= min_chars
        && !text.chars().any(char::is_control)
}

pub(crate) fn valid_optional_text(text: &str, max_bytes: usize) -> bool {
    text.len() <= max_bytes && !text.chars().any(char::is_control)
}

pub(crate) fn valid_clan_tag(tag: &str) -> bool {
    (2..=MAX_CLAN_TAG).contains(&tag.len())
        && tag
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}
