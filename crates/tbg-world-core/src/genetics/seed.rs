//! Server-keyed birth seeds and independent, unbiased draw streams for each generation domain.

use sha2::{Digest, Sha256};

use crate::SimulationRng;

/// The algorithm that turns a birth seed into a level and genes. Stored with every result so
/// later algorithm or catalog changes never reinterpret an existing individual.
pub const GENERATION_VERSION: u16 = 1;

/// A 256-bit secret that never leaves the server.
pub type BirthSeed = [u8; 32];

/// Draws that must not shift when another domain consumes more numbers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Domain {
    Level,
    Genetics,
}

impl Domain {
    fn tag(self) -> &'static [u8] {
        match self {
            Domain::Level => b"TBG-gen-level-v1",
            Domain::Genetics => b"TBG-gen-genetics-v1",
        }
    }
}

/// The per-region wildlife key, derived from the server's secret world seed.
pub fn wildlife_key(world_seed: u64, region: u64) -> BirthSeed {
    let mut hash = Sha256::new();
    hash.update(b"TBG-wildlife-birth-key-v1");
    hash.update(world_seed.to_be_bytes());
    hash.update(region.to_be_bytes());
    hash.finalize().into()
}

/// One wild lifetime's seed: the region key bound to the run and the entity handle, so a
/// returning, re-viewed or handed-off creature keeps it and a respawn gets a new one.
pub fn wildlife_seed(key: &BirthSeed, run: u128, entity: u64, generation: u64) -> BirthSeed {
    let mut hash = Sha256::new();
    hash.update(b"TBG-wildlife-birth-v1");
    hash.update(key);
    hash.update(run.to_be_bytes());
    hash.update(entity.to_be_bytes());
    hash.update(generation.to_be_bytes());
    hash.finalize().into()
}

/// A SplitMix64 stream private to one domain of one seed.
pub struct Stream(SimulationRng);

impl Stream {
    pub fn new(seed: &BirthSeed, domain: Domain) -> Self {
        let mut hash = Sha256::new();
        hash.update(domain.tag());
        hash.update(seed);
        let digest: [u8; 32] = hash.finalize().into();
        let mut head = [0; 8];
        head.copy_from_slice(&digest[..8]);
        Self(SimulationRng::new(u64::from_le_bytes(head)))
    }

    /// A uniform integer in `low..=high` by rejection, so no value is favoured.
    pub fn uniform(&mut self, low: u32, high: u32) -> u32 {
        if high <= low {
            return low;
        }
        let span = u64::from(high - low) + 1;
        // The largest multiple of `span` that fits in u64; draws above it are rejected.
        let zone = u64::MAX - (u64::MAX % span);
        loop {
            let draw = self.0.next_u64();
            if draw < zone {
                // span <= 2^32 so the remainder fits in u32.
                return low + u32::try_from(draw % span).unwrap_or(0);
            }
        }
    }
}
