//! Translates committed authoritative outcomes into Chronicles events (`ADR-0067` §2). Every
//! hook runs after its own commit or simulation step and only queues events: kills (with the
//! guaranteed objective drop, C-O05), merchant and workshop receipts, vault, life, rides,
//! loadouts, world events and caravans. Targets are catalog ids normalised by the engine.

use tbg_world_backend::content::{BackendCatalog, QuestObjectiveKind as K, RecipeCategory};
use tbg_world_backend::quests::ANY;
use tbg_world_core::{CharacterId, DefeatEvent, RegionId, content::BanditOrg};
use tbg_world_protocol::{CraftAction, CraftView, MarketAction, MarketView, VaultAction};

use super::super::{Owner, session::Operation};

/// `(kind, target, qty)` before the region is attached.
pub(crate) type Event = (K, String, u32);

fn org_label(org: BanditOrg) -> &'static str {
    match org {
        BanditOrg::AshClaw => "ash_claw",
        BanditOrg::IronFang => "iron_fang",
        BanditOrg::FrostCrown => "frost_crown",
    }
}

/// `kill_creature`, `kill_alpha` (mini-bosses) and `kill_bandit` (species and organisation).
pub(crate) fn kill_events(
    catalog: &BackendCatalog,
    species: &str,
    org: Option<BanditOrg>,
) -> Vec<Event> {
    let id = species.replace('-', "_");
    let mut out = vec![(K::KillCreature, id.clone(), 1)];
    if catalog.creatures.get(&id).is_some_and(|c| c.is_mini_boss) {
        out.push((K::KillAlpha, id.clone(), 1));
    }
    if id.starts_with("bandit_") || org.is_some() {
        out.push((K::KillBandit, id, 1));
        if let Some(org) = org {
            out.push((K::KillBandit, org_label(org).to_string(), 1));
        }
    }
    out
}

/// A committed merchant receipt: buys and barters also count as items entering the bag.
pub(crate) fn market_events(action: MarketAction, view: &MarketView) -> Vec<Event> {
    match action {
        MarketAction::Buy {
            offer, quantity, ..
        } => view
            .offers
            .get(usize::from(offer))
            .map(|o| {
                let qty = u32::from(quantity);
                vec![
                    (K::BuyItem, o.item_id.clone(), qty),
                    (K::CollectItem, o.item_id.clone(), qty),
                ]
            })
            .unwrap_or_default(),
        MarketAction::Sell {
            offer, quantity, ..
        } => view
            .offers
            .get(usize::from(offer))
            .map(|o| vec![(K::SellItem, o.item_id.clone(), u32::from(quantity))])
            .unwrap_or_default(),
        MarketAction::Barter { offer, times } => view
            .barters
            .get(usize::from(offer))
            .map(|b| {
                let times = u32::from(times);
                let mut out = Vec::new();
                for good in &b.outputs {
                    let qty = u32::from(good.quantity) * times;
                    out.push((K::Barter, good.item_id.clone(), times));
                    out.push((K::CollectItem, good.item_id.clone(), qty));
                }
                if out.is_empty() {
                    out.push((K::Barter, ANY.to_string(), times));
                }
                out
            })
            .unwrap_or_default(),
        MarketAction::Deliver { lots, .. } => {
            vec![(K::SupplyOrder, view.merchant.clone(), u32::from(lots))]
        }
        MarketAction::Inspect | MarketAction::History { .. } => Vec::new(),
    }
}

/// A committed workshop receipt, classified by the backend recipe's category.
pub(crate) fn workshop_events(
    catalog: &BackendCatalog,
    action: CraftAction,
    view: &CraftView,
) -> Vec<Event> {
    match action {
        CraftAction::Craft { recipe, batch } => {
            let Some(output) = view.recipes.get(usize::from(recipe)).map(|r| &r.output) else {
                return Vec::new();
            };
            let refine = catalog
                .recipes
                .values()
                .find(|r| r.output_item_id == output.item_id)
                .and_then(|r| r.category)
                .is_some_and(|c| {
                    matches!(c, RecipeCategory::Refinement | RecipeCategory::Components)
                });
            let kind = if refine { K::RefineItem } else { K::CraftItem };
            let times = u32::from(batch.max(1));
            vec![
                (kind, output.item_id.clone(), times),
                (
                    K::CollectItem,
                    output.item_id.clone(),
                    u32::from(output.quantity.max(1)) * times,
                ),
            ]
        }
        CraftAction::Upgrade { .. } => vec![(K::UpgradeItem, ANY.to_string(), 1)],
        CraftAction::Repair { .. } => vec![(K::RepairItem, ANY.to_string(), 1)],
        CraftAction::Inspect | CraftAction::History { .. } | CraftAction::Receipt { .. } => {
            Vec::new()
        }
    }
}

/// A committed Explorer Bank operation; `coins` names coin transfers.
pub(crate) fn vault_events(action: VaultAction) -> Vec<Event> {
    match action {
        VaultAction::DepositCoins(_) => vec![(K::BankDeposit, "coins".into(), 1)],
        VaultAction::WithdrawCoins(_) => vec![(K::BankWithdraw, "coins".into(), 1)],
        VaultAction::DepositItem(_) | VaultAction::DepositWeapon(_) => {
            vec![(K::BankDeposit, ANY.to_string(), 1)]
        }
        VaultAction::WithdrawItem(_) | VaultAction::WithdrawWeapon(_) => {
            vec![(K::BankWithdraw, ANY.to_string(), 1)]
        }
        VaultAction::Inspect => Vec::new(),
    }
}

/// Rides, loadouts and strikes the simulation accepted (`mount`, `dismount`, `equip_item`,
/// `natural_attack`, `use_weapon`). The wire names slots, not catalog items, so only wildcard
/// objectives count them.
pub(crate) fn operation_events(operation: &Operation) -> Vec<Event> {
    use tbg_world_core::{LoadoutCommand, RideCommand};
    let one = |kind| vec![(kind, ANY.to_string(), 1)];
    match operation {
        Operation::Ride {
            command: RideCommand::Mount,
            ..
        } => one(K::Mount),
        Operation::Ride {
            command: RideCommand::Dismount,
            ..
        } => one(K::Dismount),
        Operation::Loadout {
            command: LoadoutCommand::SelectWeapon(_) | LoadoutCommand::Arm(_),
            ..
        } => one(K::EquipItem),
        Operation::Attack(_) => one(K::NaturalAttack),
        Operation::Shoot(_) => one(K::UseWeapon),
        _ => Vec::new(),
    }
}

impl Owner {
    /// Queues events for one explorer in one region.
    pub(in crate::runtime) fn chronicle_events(
        &mut self,
        character: CharacterId,
        region: Option<RegionId>,
        events: Vec<Event>,
    ) {
        for (kind, target, qty) in events {
            self.chronicles
                .emit_kind(character, kind, &target, qty, region);
        }
    }

    /// A creature defeat: the kill events, and the objective item a `guaranteed_drop_from`
    /// objective promises the killer (`C-O05`), reserved for that explorer only.
    pub(in crate::runtime) fn chronicle_defeat(&mut self, event: &DefeatEvent) {
        let killer = event.lease.character();
        let region = event.lease.entity().region;
        let org = self
            .world
            .region(region)
            .and_then(|r| r.definition().species_named(&event.species))
            .and_then(|s| s.bandit())
            .map(|b| b.org);
        let events = kill_events(&self.chronicles.hunting.catalog, &event.species, org);
        self.chronicle_events(killer, Some(region), events);
        let Some(resident) = self.residents.get(&killer) else {
            return;
        };
        if !resident.chronicles.ready() || resident.chronicles.quests.active.is_empty() {
            return;
        }
        let Ok(owner) = i64::try_from(killer.get()) else {
            return;
        };
        let drops = resident
            .chronicles
            .quests
            .guaranteed_drops(&self.chronicles.hunting.catalog, &event.species);
        for (part, (item, _remaining)) in drops.into_iter().enumerate() {
            // One unit per kill, never more than the objective still needs.
            if let Some(spawn) = self
                .ground
                .hunting
                .quest_drop(event, &item, part as i16, owner)
            {
                self.ground.queued.push(spawn);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> BackendCatalog {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/backend");
        BackendCatalog::load_from_dir(&root).unwrap()
    }

    #[test]
    fn kills_name_alphas_and_bandit_organisations() {
        let c = catalog();
        let plain = kill_events(&c, "capybara-juvenile", None);
        assert_eq!(
            plain,
            vec![(K::KillCreature, "capybara_juvenile".into(), 1)]
        );
        let alpha = kill_events(&c, "bandit-raider-alpha", Some(BanditOrg::AshClaw));
        assert!(alpha.contains(&(K::KillAlpha, "bandit_raider_alpha".into(), 1)));
        assert!(alpha.contains(&(K::KillBandit, "bandit_raider_alpha".into(), 1)));
        assert!(alpha.contains(&(K::KillBandit, "ash_claw".into(), 1)));
    }

    #[test]
    fn vault_operations_count_once_per_commit() {
        assert_eq!(
            vault_events(VaultAction::DepositCoins(500)),
            vec![(K::BankDeposit, "coins".into(), 1)]
        );
        assert!(vault_events(VaultAction::Inspect).is_empty());
    }
}
