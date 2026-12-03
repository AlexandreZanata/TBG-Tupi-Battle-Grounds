//! Bounded, sequenced private controls for the Origins expansion panels.

use serde::{Deserialize, Serialize};

use crate::{
    WireError,
    codec::{Reader, Writer, require_nonzero},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExpansionPanel {
    Clan,
    Commerce,
    Events,
    Boss,
    ClanTags,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionRequest {
    pub client_seq: u64,
    pub region_epoch: u64,
    pub panel: ExpansionPanel,
    /// Panel-specific JSON with authority supplied by the session.
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionNotice {
    pub client_seq: u64,
    pub panel: ExpansionPanel,
    /// Panel-specific JSON containing one bounded page of private results.
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonalEvent {
    pub id: String,
    pub name: String,
    pub description: String,
    pub occurrence: i64,
    pub revision: u64,
    pub state: String,
    pub seconds_to_start: u32,
    pub seconds_to_end: u32,
    pub boss: Option<String>,
    pub lighting: Option<[u8; 3]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decorations: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonalView {
    pub active: Option<SeasonalEvent>,
    pub next: Option<SeasonalEvent>,
}

impl ExpansionRequest {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.client_seq, self.region_epoch])?;
        validate_body(&self.body, 460)
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(self.client_seq, self.region_epoch, self.panel))?;
        writer.append_bytes(self.body.as_bytes())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (client_seq, region_epoch, panel) = reader.take()?;
        Ok(Self {
            client_seq,
            region_epoch,
            panel,
            body: reader.take_text()?,
        })
    }
}

impl ExpansionNotice {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        require_nonzero(&[self.client_seq])?;
        validate_body(&self.body, 990)
    }

    pub(crate) fn encode(&self, writer: &mut Writer) -> Result<(), WireError> {
        writer.append(&(self.client_seq, self.panel))?;
        writer.append_bytes(self.body.as_bytes())
    }

    pub(crate) fn decode(reader: &mut Reader<'_>) -> Result<Self, WireError> {
        let (client_seq, panel) = reader.take()?;
        Ok(Self {
            client_seq,
            panel,
            body: reader.take_text()?,
        })
    }
}

fn validate_body(body: &str, limit: usize) -> Result<(), WireError> {
    if body.len() > limit {
        return Err(WireError::Oversized);
    }
    if !body.starts_with('{') || !body.ends_with('}') || body.chars().any(char::is_control) {
        return Err(WireError::Malformed);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ClientMsg, ServerMsg, decode_client, decode_server, encode_client, encode_server};

    #[test]
    fn c007_expansion_frames_preserve_sequences_and_bounds() {
        let mut request = ExpansionRequest {
            client_seq: 1,
            region_epoch: 3,
            panel: ExpansionPanel::Clan,
            body: r#"{"action":"view","page":0}"#.into(),
        };
        let message = ClientMsg::Expansion(request.clone());
        assert_eq!(
            decode_client(&encode_client(&message).unwrap()),
            Ok(message)
        );

        request.body = format!("{{\"name\":\"{}\"}}", "x".repeat(460));
        assert_eq!(
            encode_client(&ClientMsg::Expansion(request)),
            Err(WireError::Oversized)
        );

        let message = ServerMsg::Expansion(ExpansionNotice {
            client_seq: 1,
            panel: ExpansionPanel::Boss,
            body: r#"{"hp":500000}"#.into(),
        });
        assert_eq!(
            decode_server(&encode_server(&message).unwrap()),
            Ok(message)
        );
    }
}
