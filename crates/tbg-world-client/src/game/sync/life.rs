//! ECO06 life intents and the standing facts the client reads before an attack: the owner's
//! reputation from its private life view and whether the selected player is a citizen the
//! owner would strike unprovoked (ADR-0041 §7).

use std::time::Duration;

use tbg_world_core::{
    Position, Reputation,
    content::{Catalog, DefinitionKind},
};
use tbg_world_protocol::{ClientMsg, Intent, IntentKind, LifeAction, ResultCode};

use super::ClientSync;
use super::types::EntityKey;
use crate::game::life::standing;

impl ClientSync {
    /// Inspect, recover, consume, claim or page the wanted board at the view's revision.
    pub(in crate::game) fn prepare_life(
        &self,
        revision: u64,
        action: LifeAction,
        now: Duration,
    ) -> Option<ClientMsg> {
        self.can_intend(now).then_some(())?;
        Some(ClientMsg::Intent(Intent {
            client_seq: self.sequence.next_expected(),
            region_epoch: self.view.region()?.region_epoch,
            kind: IntentKind::Life { revision, action },
        }))
    }

    /// The latest life request's receipt; cleared the moment another request is sent, so a
    /// panel never reads an older request's code as its own.
    pub(in crate::game) const fn life_receipt(&self) -> Option<ResultCode> {
        self.life_result
    }

    /// The owner's reputation by the authority; a citizen until the first view says otherwise.
    pub(in crate::game) fn own_reputation(&self) -> Reputation {
        self.life.as_ref().map_or(Reputation::Citizen, |view| {
            standing::reputation(view.record.reputation)
        })
    }

    /// The selected target when striking it would be an unprovoked attack on a lawful explorer
    /// (Citizen or Vigilante) inside a Yellow Mixed Area while the owner is lawful. Criminals
    /// are lawful prey, and an owner already outside the law needs no warning.
    pub(in crate::game) fn citizen_target(&self, catalog: &Catalog) -> Option<EntityKey> {
        let key = self.target?;
        let target = self.combat_row(key)?;
        let kind = catalog.definition_id(target.content_ref)?.kind;
        let explorer = matches!(kind, DefinitionKind::Mount | DefinitionKind::Rider);
        let local = self.local_row()?;
        let (region, _) = self.movement_context(catalog)?;
        let mixed = region.risk_tier(Position::new(local.x_cm, local.z_cm))
            == tbg_world_core::content::RiskTier::Yellow;
        let lawful_target = standing::decode(target.standing).reputation.is_lawful();
        (explorer && mixed && lawful_target && self.own_reputation().is_lawful()).then_some(key)
    }
}
