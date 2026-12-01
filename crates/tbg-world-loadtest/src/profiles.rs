//! Extended Backend Lab bot profiles (10 archetypes) and progressive 10..1000 qualification ladder (`BE026`).

/// Ten realistic player archetypes covering the complete persistent MMORPG loop (§42).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BotProfile {
    Explorer,
    Farmer,
    Fighter,
    Trader,
    Merchant,
    Crafter,
    QuestPlayer,
    SocialPlayer,
    Reconnector,
    SlowClient,
}

impl BotProfile {
    pub const ALL: [Self; 10] = [
        Self::Explorer,
        Self::Farmer,
        Self::Fighter,
        Self::Trader,
        Self::Merchant,
        Self::Crafter,
        Self::QuestPlayer,
        Self::SocialPlayer,
        Self::Reconnector,
        Self::SlowClient,
    ];

    /// Assigns a deterministic profile matching the §42 reference single-VPS workload mix:
    /// 45% Farmer/Fighter, 20% Explorer, 15% Merchant, 10% Trader, 5% Crafter, 5% Quest/Social/Reconnect/Slow.
    pub const fn for_bot_index(index: usize) -> Self {
        match index % 100 {
            0..=29 => Self::Farmer,
            30..=44 => Self::Fighter,
            45..=64 => Self::Explorer,
            65..=79 => Self::Merchant,
            80..=89 => Self::Trader,
            90..=94 => Self::Crafter,
            95 => Self::QuestPlayer,
            96 => Self::SocialPlayer,
            97 => Self::Reconnector,
            _ => Self::SlowClient,
        }
    }
}

/// Progressive capacity qualification ladder (`10 -> 1000` CCU, never extrapolated linearly).
pub const PROGRESSIVE_LADDER_TIERS: [usize; 8] = [10, 25, 50, 100, 200, 500, 750, 1_000];

/// Isolated qualification run specification (separate from closed preview `Config` limits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QualificationStage {
    pub clients: usize,
    pub regions: usize,
    pub duration_seconds: u64,
}

impl QualificationStage {
    /// Builds the canonical 8-step ladder targeting 20 regions x 50 players = 1,000 CCU.
    pub fn progressive_ladder() -> [Self; 8] {
        [
            Self {
                clients: 10,
                regions: 2,
                duration_seconds: 60,
            },
            Self {
                clients: 25,
                regions: 2,
                duration_seconds: 60,
            },
            Self {
                clients: 50,
                regions: 4,
                duration_seconds: 120,
            },
            Self {
                clients: 100,
                regions: 4,
                duration_seconds: 180,
            },
            Self {
                clients: 200,
                regions: 8,
                duration_seconds: 180,
            },
            Self {
                clients: 500,
                regions: 10,
                duration_seconds: 300,
            },
            Self {
                clients: 750,
                regions: 15,
                duration_seconds: 300,
            },
            Self {
                clients: 1_000,
                regions: 20,
                duration_seconds: 600,
            },
        ]
    }
}
