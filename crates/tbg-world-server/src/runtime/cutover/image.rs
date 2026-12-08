//! Runtime state coupled to the verified world image. Channel endpoints are rebound, never persisted.

use super::super::{
    CredentialExpiry, Owner, Resident, appearance::AppearanceState, checkpoint::Location,
    progress::Progress, session::SessionState,
};
use super::{Peer, Ready};
use crate::persistence::{StoredCharacter, VersionedIdentity, Wallet, accounts::StoredIdentity};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tbg_world_core::{
    CharacterAppearance, CharacterId, CharacterRevision, ControlLease, EntityHandle, MountLedger,
    PlayerIdentity, Tick, content::Catalog,
};
use tokio::time::Instant;

/// 2: residents carry each mount's own experience (ADR-0031). 4: residents carry their
/// permanent custom look (ADR-0047). 5: experience is per individual (ADR-0052). 6: the image
/// carries the climate clock floor and each session's last climate revision (ADR-0053). 7:
/// residents carry per-individual cosmetic mount styles (ADR-0055). An authority that writes
/// another version hands off through the cold path.
const VERSION: u8 = 7;

/// Each ledger's experience as the region holds it, the selected individual first.
fn mount_experience(
    region: &tbg_world_core::RegionState,
    handle: EntityHandle,
) -> Option<Vec<(MountLedger, u32)>> {
    region.character_mount_experience(handle).ok()
}

/// ADR-0047: the custom look as its revision and recipe hex; the image is JSON and serde
/// arrays stop at 32 bytes.
fn custom_image(custom: Option<StoredIdentity>) -> Option<(u32, String)> {
    custom.map(|look| (look.revision, look.recipe.to_hex()))
}

/// The custom look an image carried, checked against the catalog it was sealed with.
fn custom_restored(
    catalog: &Catalog,
    saved: Option<(u32, String)>,
) -> Option<Option<StoredIdentity>> {
    let Some((revision, recipe)) = saved else {
        return Some(None);
    };
    let limits = catalog.appearance()?.limits();
    let recipe = CharacterAppearance::from_hex(&recipe, &limits).ok()?;
    (revision > 0).then_some(Some(StoredIdentity { recipe, revision }))
}

/// ADR-0055: validate saved per-individual mount styles against the sealed catalog.
fn styles_restored(
    catalog: &Catalog,
    saved: Vec<(u64, tbg_world_protocol::MountStyle)>,
) -> Option<BTreeMap<u64, tbg_world_protocol::MountStyle>> {
    let customization = catalog.mount().customization();
    let mut restored = BTreeMap::new();
    for (mount_id, style) in saved {
        if mount_id == 0 || style.revision == 0 {
            return None;
        }
        if style.skin != 0
            && customization
                .skin(style.skin)
                .is_none_or(|skin| skin.target != tbg_world_core::content::MountSkinTarget::Body)
        {
            return None;
        }
        if style.saddle_skin != 0
            && customization
                .skin(style.saddle_skin)
                .is_none_or(|skin| skin.target != tbg_world_core::content::MountSkinTarget::Saddle)
        {
            return None;
        }
        if restored.insert(mount_id, style).is_some() {
            return None;
        }
    }
    Some(restored)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Image {
    pub version: u8,
    nonce: [u8; 16],
    pub digest: [u8; 32],
    #[serde(default)]
    pub(super) climate_utc_floor_ms: Option<i64>,
    residents: Vec<ResidentImage>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ResidentImage {
    character: CharacterId,
    entity: EntityHandle,
    revision: CharacterRevision,
    /// ADR-0031, ADR-0052: every ledger's experience, the selected individual first.
    mounts: Vec<(MountLedger, u32)>,
    balance: u64,
    wallet_revision: u64,
    carriage_revision: u64,
    appearance: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    public_identity: Option<(u64, String, String)>,
    account: Option<[u8; 32]>,
    appearance_cooldown_ms: u64,
    /// ADR-0047: the permanent look as (revision, recipe hex).
    custom_look: Option<(u32, String)>,
    /// ADR-0055: per-individual cosmetic mount styles as (mount_instance_id, style).
    #[serde(default)]
    customization: Vec<(u64, tbg_world_protocol::MountStyle)>,
    retired_ms: Option<u64>,
    combat_ms: Option<u64>,
    session: Option<SessionImage>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::runtime) struct SessionImage {
    pub peer: Peer,
    pub generation: u64,
    pub expires_unix_ms: u64,
    pub epoch: u64,
    pub view_seq: u64,
    #[serde(default)]
    pub climate_revision: u64,
    pub applied: u64,
    pub resolved: u64,
    pub previous: Vec<EntityHandle>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wants_player_identities: bool,
}

impl Owner {
    pub(super) fn snapshot_sessions(&self, now: Instant) -> Option<Image> {
        let mut residents = Vec::with_capacity(self.residents.len());
        for (&character, r) in &self.residents {
            let region = self.world.region(r.handle.region)?;
            let actor = region.entity_view(r.handle).ok()?;
            let revision = r.location.settled_revision()?;
            let mounts = mount_experience(region, r.handle)?;
            if r.location.unconfirmed(actor.pose.position)
                || !r.progress.settled(mounts.iter())
                || !r.armory.settled(region, r.handle)
                || region.character_revision(r.handle).ok()? != revision
            {
                return None;
            }
            let (appearance, account, appearance_cooldown_ms) = r.appearance.snapshot(now);
            let remaining =
                |t: Instant| u64::try_from(t.saturating_duration_since(now).as_millis()).ok();
            let session = match &r.session {
                Some(s) => Some(s.hot_image()?),
                None => None,
            };
            residents.push(ResidentImage {
                character,
                entity: r.handle,
                revision,
                mounts,
                balance: r.wallet.balance,
                wallet_revision: r.wallet.revision,
                carriage_revision: r.carriage_revision,
                appearance,
                public_identity: r.public_identity.as_ref().map(|identity| {
                    (
                        identity.revision,
                        identity.profile.display_name.clone(),
                        identity.profile.player_id.clone(),
                    )
                }),
                account,
                appearance_cooldown_ms,
                custom_look: custom_image(r.appearance.custom()),
                customization: r
                    .customization
                    .iter()
                    .map(|(&mount_id, &style)| (mount_id, style))
                    .collect(),
                retired_ms: r.retired_at.and_then(remaining),
                combat_ms: r.combat_retained_until.and_then(remaining),
                session,
            });
        }
        let mut nonce = [0; 16];
        getrandom::fill(&mut nonce).ok()?;
        Some(Image {
            version: VERSION,
            nonce,
            digest: self.world.catalog_digest(),
            climate_utc_floor_ms: self.climate.as_ref().map(|climate| climate.utc_at(now)),
            residents,
        })
    }

    fn rebound_session(
        &self,
        saved: SessionImage,
        lease: ControlLease,
        wallet: Wallet,
        tick: Tick,
        now: Instant,
    ) -> Option<(SessionState, Ready)> {
        let wall = UNIX_EPOCH.checked_add(Duration::from_millis(saved.expires_unix_ms))?;
        let until = wall.duration_since(SystemTime::now()).unwrap_or_default();
        let expires = CredentialExpiry {
            wall,
            monotonic: now.checked_add(until)?,
        };
        let (mut state, mut socket) = SessionState::open(
            lease,
            wallet,
            expires,
            tick,
            Arc::clone(&self.gate),
            self.ingress.clone(),
        );
        let processed = saved.resolved;
        let credential = saved.peer.credential;
        state.continue_hot(saved, &mut socket)?;
        state.publish_climate(self.climate.as_ref());
        let ready = Ready {
            session: socket,
            credential,
            processed,
            attached: Arc::clone(&state.hot_attached),
        };
        Some((state, ready))
    }

    /// Only a closed endpoint can be claimed again while the same simulation tick is held.
    pub(super) fn retry_closed_peer(
        &mut self,
        ticket: [u8; 32],
        generation: u64,
        now: Instant,
    ) -> Option<Ready> {
        let (&character, resident) = self.residents.iter().find(|(_, r)| {
            r.session.as_ref().is_some_and(|s| {
                s.hot_peer.is_some_and(|peer| peer.ticket == ticket)
                    && s.lease.generation().get() == generation
            })
        })?;
        let old = resident.session.as_ref()?;
        if old.close_reason(now) != Some(super::super::session::CloseReason::Detached) {
            return None;
        }
        let tick = self.world.region(resident.handle.region)?.tick();
        let (state, ready) =
            self.rebound_session(old.hot_image()?, old.lease, resident.wallet, tick, now)?;
        self.residents.get_mut(&character)?.session = Some(state);
        Some(ready)
    }

    pub(super) fn rebuild_sessions(&mut self, image: Image, now: Instant) -> Option<()> {
        if image.version != VERSION
            || image.digest != self.world.catalog_digest()
            || image.residents.len()
                != self
                    .world
                    .regions()
                    .map(|region| region.resident_character_count())
                    .sum::<usize>()
        {
            return None;
        }
        let mut residents = BTreeMap::new();
        let mut awaiting = BTreeMap::new();
        let mut tickets = BTreeSet::new();
        for row in image.residents {
            let handle = row.entity;
            let region = self.world.region(handle.region)?;
            if self.world.resident_handle(row.character) != Some(handle)
                || region.character_revision(handle).ok()? != row.revision
                || mount_experience(region, handle)? != row.mounts
            {
                return None;
            }
            let stored = StoredCharacter {
                world: handle.world,
                character: row.character,
                region: handle.region,
                revision: row.revision,
                position: region.entity_view(handle).ok()?.pose.position,
                experience: region.character_experience(handle).ok()?,
            };
            let wallet = Wallet {
                balance: row.balance,
                revision: row.wallet_revision,
            };
            let lease = region.character_control(handle).ok()?;
            let session = match (row.session, lease) {
                (None, None) => None,
                (Some(saved), Some(lease)) => {
                    if saved.generation != lease.generation().get()
                        || saved.applied > saved.resolved
                        || saved.previous.len() > tbg_world_protocol::MAX_SNAPSHOT_ROWS
                        || !tickets.insert(saved.peer.ticket)
                    {
                        return None;
                    }
                    let ticket = saved.peer.ticket;
                    let (state, ready) =
                        self.rebound_session(saved, lease, wallet, region.tick(), now)?;
                    awaiting.insert(ticket, ready);
                    Some(state)
                }
                _ => return None,
            };
            let time = |ms: Option<u64>| -> Option<Option<Instant>> {
                match ms {
                    Some(val) if val <= 60_000 => Some(Some(now + Duration::from_millis(val))),
                    None => Some(None),
                    _ => None,
                }
            };
            let r = Resident {
                appearance: AppearanceState::restored(
                    row.appearance,
                    row.account,
                    row.appearance_cooldown_ms,
                    custom_restored(&self.catalog, row.custom_look)?,
                    now,
                )?,
                public_identity: match row.public_identity {
                    Some((revision, display_name, player_id)) if revision != 0 => {
                        Some(Arc::new(VersionedIdentity {
                            profile: PlayerIdentity::new(&display_name, &player_id).ok()?,
                            revision,
                        }))
                    }
                    Some(_) => return None,
                    None => None,
                },
                farm: None,
                vault: None,
                market: None,
                ranch: None,
                ranch_board: None,
                workshop: None,
                carriage_revision: row.carriage_revision,
                handle,
                location: Location::new(&stored, now),
                session,
                retired_at: time(row.retired_ms)?,
                passage: None,
                transfer: None,
                wallet,
                combat_retained_until: time(row.combat_ms)?,
                respawn_reservation: None,
                respawn_control: None,
                progress: Progress::new(row.mounts, now),
                // ECO04: the actor kept its belt; provenance is reread on the next tick.
                armory: Default::default(),
                gear: Default::default(),
                customization: styles_restored(&self.catalog, row.customization)?,
                customization_pending: None,
                life: Default::default(),
                outfit: Default::default(),
                lawless: Default::default(),
                discovery: Default::default(),
                chronicles: Default::default(),
                arena: Default::default(),
            };
            if residents.insert(row.character, r).is_some() {
                return None;
            }
        }
        self.residents = residents;
        self.hot.awaiting = awaiting;
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tbg_world_core::{EntityGeneration, EntityId, RegionId, WorldId};

    fn sealed() -> Image {
        Image {
            version: VERSION,
            nonce: [3; 16],
            digest: [9; 32],
            climate_utc_floor_ms: None,
            residents: vec![ResidentImage {
                character: CharacterId::FIRST,
                entity: EntityHandle {
                    world: WorldId::FIRST,
                    region: RegionId::FIRST,
                    id: EntityId::FIRST,
                    generation: EntityGeneration::FIRST,
                },
                revision: CharacterRevision::FIRST,
                mounts: vec![
                    (MountLedger::Coat("carnotaurus-forest".to_owned()), 45),
                    (
                        MountLedger::Instance {
                            id: 7,
                            coat: "starter-mount".to_owned(),
                            primary: true,
                        },
                        120,
                    ),
                ],
                balance: 12,
                wallet_revision: 1,
                carriage_revision: 1,
                appearance: 0,
                public_identity: None,
                account: None,
                appearance_cooldown_ms: 0,
                custom_look: None,
                customization: Vec::new(),
                retired_ms: None,
                combat_ms: None,
                session: None,
            }],
        }
    }

    #[test]
    fn adr0031_image_carries_every_mount_and_refuses_the_shared_value_shape() {
        assert_eq!(
            VERSION, 7,
            "residents carry per-individual mount customization styles (ADR-0055)"
        );
        let text = serde_json::to_string(&sealed()).unwrap();
        let mounts = r#""mounts":[[{"Coat":"carnotaurus-forest"},45],[{"Instance":{"id":7,"coat":"starter-mount","primary":true}},120]]"#;
        assert!(text.contains(mounts), "{text}");
        let restored: Image = serde_json::from_str(&text).expect("the current shape decodes");
        assert_eq!(restored.version, VERSION);
        assert_eq!(restored.residents[0].mounts, sealed().residents[0].mounts);

        // A version 1 resident held one shared `experience`; it must not decode.
        let shared = text.replace(mounts, r#""experience":120"#);
        assert_ne!(shared, text);
        assert!(serde_json::from_str::<Image>(&shared).is_err());
    }
    #[test]
    fn adr0047_image_carries_the_custom_look_and_refuses_one_the_catalog_does_not_know() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let catalog = crate::load_catalog(&root).unwrap();
        let look = StoredIdentity {
            recipe: CharacterAppearance {
                skin_tone: 3,
                hair_style: 7,
                ..CharacterAppearance::default()
            },
            revision: 1,
        };
        let mut image = sealed();
        image.residents[0].custom_look = custom_image(Some(look));
        let text = serde_json::to_string(&image).unwrap();
        let restored: Image = serde_json::from_str(&text).expect("the current shape decodes");
        let saved = restored.residents[0].custom_look.clone();
        assert_eq!(custom_restored(&catalog, saved), Some(Some(look)));
        assert_eq!(custom_restored(&catalog, None), Some(None));
        // A recipe outside the catalog, or a zero revision, sends the resident down the cold path.
        let unknown = CharacterAppearance {
            skin_tone: 200,
            ..CharacterAppearance::default()
        };
        assert_eq!(custom_restored(&catalog, Some((1, unknown.to_hex()))), None);
        assert_eq!(
            custom_restored(&catalog, Some((0, look.recipe.to_hex()))),
            None
        );
    }

    #[test]
    fn adr0055_image_carries_per_individual_mount_styles_and_rejects_unknown_skins() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let catalog = crate::load_catalog(&root).unwrap();
        let body = catalog
            .mount()
            .customization()
            .skins
            .iter()
            .find(|s| s.id == "raptor_ember")
            .unwrap()
            .ordinal;
        let saddle = catalog
            .mount()
            .customization()
            .skins
            .iter()
            .find(|s| s.id == "raptor_saddle_sun")
            .unwrap()
            .ordinal;
        let style = tbg_world_protocol::MountStyle {
            skin: body,
            saddle_skin: saddle,
            revision: 3,
        };
        let mut image = sealed();
        image.residents[0].customization = vec![(7, style)];
        let text = serde_json::to_string(&image).unwrap();
        let restored: Image = serde_json::from_str(&text).expect("version 7 image decodes");
        let map = styles_restored(&catalog, restored.residents[0].customization.clone()).unwrap();
        assert_eq!(map.get(&7), Some(&style));
        // Wrong target (saddle ordinal in body slot) or unknown ordinal forces cold path.
        assert!(
            styles_restored(
                &catalog,
                vec![(
                    7,
                    tbg_world_protocol::MountStyle {
                        skin: saddle,
                        saddle_skin: 0,
                        revision: 2,
                    }
                )]
            )
            .is_none()
        );
        assert!(
            styles_restored(
                &catalog,
                vec![(
                    7,
                    tbg_world_protocol::MountStyle {
                        skin: 999,
                        saddle_skin: 0,
                        revision: 2,
                    }
                )]
            )
            .is_none()
        );
    }
}
