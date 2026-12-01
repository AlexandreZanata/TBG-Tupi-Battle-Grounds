//! Strongly typed identifiers, SHA-256 helpers, CSPRNG UUIDs, and seeded RNG.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{BackendError, BackendResult};

/// Millisecond Unix timestamp supplied deterministically or from wall clock.
pub type TimestampMs = u64;

/// 128-bit UUID value serialized compactly in binary and canonically in text.
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
pub struct Uuid128(pub [u8; 16]);

impl Uuid128 {
    /// Generates a cryptographically random v4 UUID using OS entropy.
    pub fn random_v4() -> BackendResult<Self> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| BackendError::InvalidState(format!("os entropy unavailable: {e}")))?;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Ok(Self(bytes))
    }

    /// Generates an RFC 9562 time-ordered UUIDv7 stamped with `timestamp_ms` (48-bit Unix ms).
    pub fn v7_at(timestamp_ms: TimestampMs) -> BackendResult<Self> {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes)
            .map_err(|e| BackendError::InvalidState(format!("os entropy unavailable: {e}")))?;
        let ts = timestamp_ms.to_be_bytes();
        bytes[0..6].copy_from_slice(&ts[2..8]);
        bytes[6] = (bytes[6] & 0x0f) | 0x70;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        Ok(Self(bytes))
    }

    /// Extracts the 48-bit millisecond Unix timestamp if this UUID is RFC 9562 version 7.
    pub const fn v7_timestamp_ms(self) -> Option<TimestampMs> {
        let is_v7 = (self.0[6] & 0xf0) == 0x70;
        let is_rfc_variant = (self.0[8] & 0xc0) == 0x80;
        if !is_v7 || !is_rfc_variant {
            return None;
        }
        Some(u64::from_be_bytes([
            0, 0, self.0[0], self.0[1], self.0[2], self.0[3], self.0[4], self.0[5],
        ]))
    }

    /// Creates a deterministic UUID from a seed integer (tests and benchmarks).
    pub const fn from_u128(v: u128) -> Self {
        Self(v.to_be_bytes())
    }

    /// Formats as lowercase hyphenated canonical UUID string.
    pub fn to_hyphenated(self) -> String {
        let b = self.0;
        format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            b[0],
            b[1],
            b[2],
            b[3],
            b[4],
            b[5],
            b[6],
            b[7],
            b[8],
            b[9],
            b[10],
            b[11],
            b[12],
            b[13],
            b[14],
            b[15]
        )
    }

    /// Parses a canonical 36-char hyphenated (or 32-char compact) hex UUID string.
    pub fn parse_hyphenated(text: &str) -> BackendResult<Self> {
        let compact: String = text.chars().filter(|&c| c != '-').collect();
        if compact.len() != 32 {
            return Err(BackendError::InvalidInput(format!("invalid uuid: {text}")));
        }
        let raw = hex_decode(&compact)?;
        let bytes: [u8; 16] = raw
            .try_into()
            .map_err(|_| BackendError::InvalidInput(format!("invalid uuid length: {text}")))?;
        Ok(Self(bytes))
    }
}

pub type AccountId = u64;
pub type CharacterId = u64;
pub type WorldId = u64;
pub type OperationId = Uuid128;
pub type ItemInstanceId = Uuid128;
pub type TradeId = Uuid128;
pub type ListingId = Uuid128;
pub type MailId = Uuid128;
pub type GuildId = Uuid128;
pub type PartyId = Uuid128;
pub type DeploymentId = Uuid128;
pub type SessionId = Uuid128;
pub type SessionGeneration = u64;
pub type OwnerGeneration = u64;

/// Computes SHA-256 digest bytes for arbitrary slice input.
pub fn sha256_bytes(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    let out = hasher.finalize();
    let mut digest = [0u8; 32];
    digest.copy_from_slice(&out);
    digest
}

/// Formats a byte slice as lowercase hex.
pub fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// Decodes an even-length ASCII hex string into raw bytes.
pub fn hex_decode(hex: &str) -> BackendResult<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return Err(BackendError::InvalidInput("odd-length hex string".into()));
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_bytes().chunks_exact(2) {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn hex_nibble(b: u8) -> BackendResult<u8> {
    match b {
        b'0'..=b'9' => Ok(b - b'0'),
        b'a'..=b'f' => Ok(b - b'a' + 10),
        b'A'..=b'F' => Ok(b - b'A' + 10),
        _ => Err(BackendError::InvalidInput("invalid hex digit".into())),
    }
}

/// Generates 32 random bytes from OS CSPRNG and encodes them as lowercase hex.
pub fn random_token_hex() -> BackendResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|e| BackendError::InvalidState(format!("os entropy unavailable: {e}")))?;
    Ok(hex_encode(&bytes))
}

/// Deterministic `SplitMix64` PRNG for reproducible loot tables and region ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// Initializes deterministic RNG from an explicit 64-bit seed.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Advances state and yields next pseudo-random `u64`.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Returns a deterministic value in `min..=max`.
    pub fn range_u32(&mut self, min: u32, max: u32) -> u32 {
        if max <= min {
            return min;
        }
        let span = u64::from(max - min) + 1;
        min + (self.next_u64() % span) as u32
    }

    /// Exposes internal state for `RegionSnapshot` serialization.
    pub const fn state(&self) -> u64 {
        self.state
    }
}
