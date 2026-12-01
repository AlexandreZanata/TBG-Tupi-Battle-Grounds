//! Dual-slot worker, headroom, ownership, and deployment journal types (`BE018`, `BE020`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};
use crate::ids::{DeploymentId, OwnerGeneration, TimestampMs};

/// Dual worker slots alternating as Active and Candidate on a single VPS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum WorkerSlot {
    A,
    B,
}

impl WorkerSlot {
    pub const fn other(self) -> Self {
        match self {
            Self::A => Self::B,
            Self::B => Self::A,
        }
    }

    pub const fn worker_id(self) -> &'static str {
        match self {
            Self::A => "worker-a",
            Self::B => "worker-b",
        }
    }
}

/// Compatibility classification for a candidate server release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReleaseCompatibility {
    CompatibleRolling,
    MaintenanceWindowRequired,
}

/// Measured host headroom checked before spawning Candidate Worker B alongside Active Worker A.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostHeadroom {
    pub free_ram_mib: u64,
    pub free_disk_gib: u64,
    pub cpu_utilization_pct: u8,
}

impl HostHeadroom {
    pub const MIN_FREE_RAM_MIB: u64 = 2_048;
    pub const MIN_FREE_DISK_GIB: u64 = 10;
    pub const MAX_CPU_PCT: u8 = 85;

    pub fn check_rolling_safe(&self) -> BackendResult<()> {
        if self.free_ram_mib < Self::MIN_FREE_RAM_MIB {
            return Err(BackendError::DeploymentRejected(format!(
                "insufficient free RAM {} MiB < {} MiB for dual-slot overlap",
                self.free_ram_mib,
                Self::MIN_FREE_RAM_MIB
            )));
        }
        if self.free_disk_gib < Self::MIN_FREE_DISK_GIB {
            return Err(BackendError::DeploymentRejected(format!(
                "insufficient free disk {} GiB < {} GiB",
                self.free_disk_gib,
                Self::MIN_FREE_DISK_GIB
            )));
        }
        if self.cpu_utilization_pct > Self::MAX_CPU_PCT {
            return Err(BackendError::DeploymentRejected(format!(
                "host CPU utilization {}% exceeds {}% rolling deploy ceiling",
                self.cpu_utilization_pct,
                Self::MAX_CPU_PCT
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionOwnershipState {
    Active,
    Draining,
    Transferring,
    Fenced,
}

/// Authoritative region lease & monotonic `owner_generation` row (`tbg_origins.region_ownership`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionOwnership {
    pub region_id: String,
    pub owner_slot: WorkerSlot,
    pub owner_generation: OwnerGeneration,
    pub state: RegionOwnershipState,
    pub updated_at_ms: TimestampMs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeploymentPhase {
    Preflight,
    CandidateReady,
    HandingOff,
    Completed,
    Aborted,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegionHandoffStep {
    Pending,
    DrainingSource,
    SnapshotLoadedOnCandidate,
    CutoverCommitted,
    RolledBackForward,
}

/// Durable journal record (`tbg_origins.deployment_journal`) enabling deterministic crash recovery.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeploymentJournalEntry {
    pub deployment_id: DeploymentId,
    pub from_slot: WorkerSlot,
    pub to_slot: WorkerSlot,
    pub phase: DeploymentPhase,
    pub region_steps: BTreeMap<String, RegionHandoffStep>,
    /// Source `owner_generation` G recorded when a region starts draining. Commit and recovery act
    /// only on an ownership row still at exactly `(from_slot, G)`, so they never touch a row that
    /// another transition already moved.
    pub drain_generations: BTreeMap<String, OwnerGeneration>,
    pub started_at_ms: TimestampMs,
    pub updated_at_ms: TimestampMs,
    pub completed_at_ms: Option<TimestampMs>,
}
