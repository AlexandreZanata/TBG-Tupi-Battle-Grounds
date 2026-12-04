//! Bounded public identity data for the players in one recipient's area of interest.

use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

/// This optional extension keeps the base v1.19 envelopes available to existing clients.
pub const PLAYER_IDENTITY_QUERY: &str = "player_identity=1";

const MAX_NAME_BYTES: usize = 128;
const MAX_ID_BYTES: usize = 24;
/// The authority caps a region at 64 player characters, independently of wildlife and props.
pub const MAX_PLAYER_IDENTITIES: usize = 64;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerIdentities {
    pub epoch: u64,
    pub rows: Vec<PlayerIdentityRow>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlayerIdentityRow {
    pub entity_id: u64,
    pub generation: u64,
    pub display_name: String,
    pub player_id: String,
}

impl PlayerIdentities {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.epoch])?;
        if self.rows.len() > MAX_PLAYER_IDENTITIES {
            return Err(WireError::InvalidCount);
        }
        let mut previous = 0;
        for row in &self.rows {
            require_nonzero(&[row.entity_id, row.generation])?;
            if row.entity_id <= previous {
                return Err(WireError::UnorderedEntities);
            }
            if row.display_name.len() > MAX_NAME_BYTES
                || !(2..=32).contains(&row.display_name.chars().count())
                || row.display_name.chars().any(char::is_control)
                || !valid_id(&row.player_id)
            {
                return Err(WireError::Malformed);
            }
            previous = row.entity_id;
        }
        Ok(())
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(self.epoch, self.rows.len() as u8))?;
        for row in &self.rows {
            writer.append(&(row.entity_id, row.generation))?;
            writer.text(&row.display_name)?;
            writer.text(&row.player_id)?;
        }
        Ok(())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, count): (u64, u8) = reader.take()?;
        if usize::from(count) > MAX_PLAYER_IDENTITIES {
            return Err(WireError::InvalidCount);
        }
        let mut rows = Vec::with_capacity(usize::from(count));
        for _ in 0..count {
            let (entity_id, generation) = reader.take()?;
            rows.push(PlayerIdentityRow {
                entity_id,
                generation,
                display_name: reader.text(MAX_NAME_BYTES)?,
                player_id: reader.text(MAX_ID_BYTES)?,
            });
        }
        Ok(Self { epoch, rows })
    }
}

fn valid_id(id: &str) -> bool {
    (3..=MAX_ID_BYTES).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ServerMsg, decode_server, encode_server};

    #[test]
    fn identities_round_trip_even_at_the_view_limit() {
        let rows = (0..MAX_PLAYER_IDENTITIES)
            .map(|index| PlayerIdentityRow {
                entity_id: u64::MAX - MAX_PLAYER_IDENTITIES as u64 + index as u64,
                generation: u64::MAX,
                display_name: "🦕".repeat(32),
                player_id: format!("explorador-{index:013}"),
            })
            .collect();
        let message = ServerMsg::PlayerIdentities(PlayerIdentities { epoch: 1, rows });
        let frame = encode_server(&message).unwrap();
        assert_eq!(decode_server(&frame).unwrap(), message);
    }
}
