//! Replayable randomness from explicitly provided state.

/// SplitMix64 state. A region may derive its seed from the world seed and ID.
/// Only the generator uses deliberate wrapping arithmetic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SimulationRng(u64);

impl SimulationRng {
    pub const fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub const fn state(self) -> u64 {
        self.0
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut bits = self.0;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        bits ^ (bits >> 31)
    }
}
