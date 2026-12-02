//! Domain identities and ordered counters for authoritative state.

use core::num::{NonZeroU64, NonZeroU128};

macro_rules! positive_id {
    ($($name:ident),+ $(,)?) => {$(
        #[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize)]
        pub struct $name(NonZeroU64);

        impl $name {
            pub const FIRST: Self = Self(NonZeroU64::MIN);

            pub const fn new(value: u64) -> Option<Self> {
                match NonZeroU64::new(value) {
                    Some(value) => Some(Self(value)),
                    None => None,
                }
            }

            pub const fn get(self) -> u64 {
                self.0.get()
            }
        }
    )+};
}

positive_id!(
    WorldId,
    RegionId,
    CharacterId,
    EntityId,
    EntityGeneration,
    SessionGeneration,
    RegionEpoch,
    CharacterRevision,
    SpawnOrdinal,
    ClientSeq,
    IngressOrder,
);

macro_rules! advance_id {
    ($($name:ident),+ $(,)?) => {$(
        impl $name {
            pub const fn checked_next(self) -> Option<Self> {
                match self.get().checked_add(1) {
                    Some(next) => Self::new(next),
                    None => None,
                }
            }
        }
    )+};
}

advance_id!(
    EntityId,
    EntityGeneration,
    SessionGeneration,
    RegionEpoch,
    CharacterRevision,
    SpawnOrdinal,
    ClientSeq,
    IngressOrder,
);

#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct RegionRunId(NonZeroU128);

impl RegionRunId {
    pub const fn new(value: u128) -> Option<Self> {
        match NonZeroU128::new(value) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    pub const fn get(self) -> u128 {
        self.0.get()
    }
}

#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct EntityHandle {
    pub world: WorldId,
    pub region: RegionId,
    pub id: EntityId,
    pub generation: EntityGeneration,
}

#[derive(
    Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub struct Tick(u64);

impl Tick {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub const fn checked_next(self) -> Option<Self> {
        match self.0.checked_add(1) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }
}
