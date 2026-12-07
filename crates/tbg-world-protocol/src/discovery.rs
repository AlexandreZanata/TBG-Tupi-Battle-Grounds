//! Wire 1.32 map discovery and regional survey chart commerce (`ADR-0064`, `C007`, `C016`).
//! Carries the recipient's per-region walked-cell bitsets, chart ownership, and Explorer City
//! Cartographer offers (payable in resources or Tupi Coins).

use serde::{Deserialize, Serialize};
use tbg_world_core::{MAX_DISCOVERY_BYTES, MAX_DISCOVERY_REGIONS};

use crate::{
    WireError,
    codec::{Reader, Writer},
};

/// Payment rail accepted at the Explorer City Cartographer counter (`ADR-0064`).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ChartPayment {
    Resources,
    Coins,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum DiscoveryAction {
    /// Request the recipient's full discovery grids and current chart offers.
    Inspect,
    /// Buy a region's survey chart at Explorer City's Cartographer counter (`explorer_lodge`).
    BuyChart {
        region_id: u16,
        payment: ChartPayment,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum DiscoveryResult {
    Ready,
    Applied,
    Stale,
    Conflict,
    AlreadyOwned,
    InsufficientFunds,
    MissingItems,
    Unavailable,
    InvalidRegion,
}

/// Walked-cell bitset and chart ownership for one region.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegionDiscovery {
    pub region_id: u16,
    pub cols: u16,
    pub rows: u16,
    /// True when the character purchased this region's survey chart.
    pub charted: bool,
    /// Row-major LSB-first bitset of walked cells; length `== (cols * rows).div_ceil(8)`.
    pub visited_bits: Vec<u8>,
}

/// One region's purchasable chart offer at Explorer City (`explorer_lodge`, Joana).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChartOffer {
    pub region_id: u16,
    pub tc_cost: u32,
    pub wood_cost: u16,
    pub fiber_cost: u16,
    pub owned: bool,
}

/// Private discovery snapshot pushed on login, on newly uncovered cells, and after chart purchase.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveryView {
    pub epoch: u64,
    /// Next revision required for `DiscoveryAction::BuyChart`.
    pub revision: u64,
    pub result: DiscoveryResult,
    pub reveal_radius_cm: u16,
    pub cell_size_cm: u16,
    /// Updated authoritative TC balance after a `ChartPayment::Coins` purchase, when applicable.
    pub wallet_balance: Option<u64>,
    pub regions: Vec<RegionDiscovery>,
    pub offers: Vec<ChartOffer>,
}

impl DiscoveryAction {
    pub(crate) fn validate(self, revision: u64) -> Result<(), WireError> {
        let ok = match self {
            Self::Inspect => true,
            Self::BuyChart { region_id, .. } => region_id > 0 && revision > 0,
        };
        (ok && revision <= i64::MAX as u64)
            .then_some(())
            .ok_or(WireError::InvalidEconomy)
    }
}

impl DiscoveryView {
    pub(crate) fn validate(&self) -> Result<(), WireError> {
        let regions_ok = self.regions.len() <= MAX_DISCOVERY_REGIONS
            && self.regions.iter().all(|r| {
                if r.region_id == 0 || !(1..=256).contains(&r.cols) || !(1..=256).contains(&r.rows)
                {
                    return false;
                }
                let expected = (usize::from(r.cols) * usize::from(r.rows)).div_ceil(8);
                expected <= MAX_DISCOVERY_BYTES && r.visited_bits.len() == expected
            });
        let offers_ok = self.offers.len() <= MAX_DISCOVERY_REGIONS
            && self
                .offers
                .iter()
                .all(|o| o.region_id > 0 && o.tc_cost > 0 && (o.wood_cost > 0 || o.fiber_cost > 0));
        let valid = self.epoch > 0
            && self.revision > 0
            && self.revision <= i64::MAX as u64
            && self.reveal_radius_cm > 0
            && self.cell_size_cm > 0
            && regions_ok
            && offers_ok;
        valid.then_some(()).ok_or(WireError::InvalidEconomy)
    }

    pub(crate) fn encode(&self, w: &mut Writer) -> Result<(), WireError> {
        w.append(&(
            self.epoch,
            self.revision,
            self.result,
            self.reveal_radius_cm,
            self.cell_size_cm,
            self.wallet_balance,
        ))?;
        w.append(&(self.regions.len() as u8))?;
        for r in &self.regions {
            w.append(&(r.region_id, r.cols, r.rows, r.charted))?;
            w.append(&(r.visited_bits.len() as u16))?;
            for &byte in &r.visited_bits {
                w.append(&byte)?;
            }
        }
        w.append(&(self.offers.len() as u8))?;
        for o in &self.offers {
            w.append(&(o.region_id, o.tc_cost, o.wood_cost, o.fiber_cost, o.owned))?;
        }
        Ok(())
    }

    pub(crate) fn decode(r: &mut Reader<'_>) -> Result<Self, WireError> {
        let (epoch, revision, result, reveal_radius_cm, cell_size_cm, wallet_balance) = r.take()?;
        let r_count = usize::from(r.take::<u8>()?);
        if r_count > MAX_DISCOVERY_REGIONS {
            return Err(WireError::InvalidCount);
        }
        let mut regions = Vec::with_capacity(r_count);
        for _ in 0..r_count {
            let (region_id, cols, rows, charted) = r.take()?;
            let byte_len = usize::from(r.take::<u16>()?);
            if byte_len > MAX_DISCOVERY_BYTES {
                return Err(WireError::InvalidCount);
            }
            let mut visited_bits = Vec::with_capacity(byte_len);
            for _ in 0..byte_len {
                visited_bits.push(r.take()?);
            }
            regions.push(RegionDiscovery {
                region_id,
                cols,
                rows,
                charted,
                visited_bits,
            });
        }
        let o_count = usize::from(r.take::<u8>()?);
        if o_count > MAX_DISCOVERY_REGIONS {
            return Err(WireError::InvalidCount);
        }
        let mut offers = Vec::with_capacity(o_count);
        for _ in 0..o_count {
            let (region_id, tc_cost, wood_cost, fiber_cost, owned) = r.take()?;
            offers.push(ChartOffer {
                region_id,
                tc_cost,
                wood_cost,
                fiber_cost,
                owned,
            });
        }
        Ok(Self {
            epoch,
            revision,
            result,
            reveal_radius_cm,
            cell_size_cm,
            wallet_balance,
            regions,
            offers,
        })
    }
}
