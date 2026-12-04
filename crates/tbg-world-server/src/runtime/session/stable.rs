//! The recipient's private stable ledger: each of its mounts' own experience (ADR-0031, wire 1.12).

use tbg_world_core::{
    RegionState,
    content::{Catalog, ContentId, DefinitionKind},
};
use tbg_world_protocol::{
    INSTANCE_ACTIVE, INSTANCE_SADDLED, MAX_STABLE_ROWS, MountExperience, MountInstanceRow,
    ServerMsg, StableView,
};
use tokio::time::Instant;

use super::SessionState;

/// Every owned mount, including a zero-experience grant, in public ordinal order. A mount the
/// catalog does not publish has no ordinal to name it and is left out.
fn ledger<'a>(
    catalog: &Catalog,
    mounts: impl Iterator<Item = (&'a str, u32)>,
) -> Vec<MountExperience> {
    let mut rows: Vec<MountExperience> = mounts
        .filter_map(|(key, experience)| {
            let mount_ref = catalog.content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key,
            })?;
            Some(MountExperience {
                mount_ref,
                experience,
            })
        })
        .collect();
    rows.sort_unstable_by_key(|row| row.mount_ref);
    rows.truncate(MAX_STABLE_ROWS);
    rows
}

/// Each owned dinosaur as an individual (ADR-0035, wire 1.14), in instance order.
fn individuals(
    catalog: &Catalog,
    owned: &[tbg_world_core::OwnedMountView],
) -> Vec<MountInstanceRow> {
    let mut rows: Vec<MountInstanceRow> = owned
        .iter()
        .filter_map(|view| {
            let mount_ref = catalog.content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: &view.mount_key,
            })?;
            let genes = view.individual.genetics;
            let narrow = |value: u64| u32::try_from(value).unwrap_or(u32::MAX);
            Some(MountInstanceRow {
                instance_id: view.individual.instance,
                mount_ref,
                level: view.level,
                earned: narrow(view.progress.0),
                to_next: narrow(view.progress.1),
                genes: [
                    genes.vitality,
                    genes.strength,
                    genes.resistance,
                    genes.agility,
                ],
                quality_bps: view.quality_bps,
                rarity: view.rarity.ordinal(),
                max_hp: view.stats.max_hp,
                damage: view.stats.damage,
                defense: view.stats.defense,
                step_cm: u8::try_from(view.stats.step_cm).ok()?,
                flags: if view.active { INSTANCE_ACTIVE } else { 0 }
                    | if view.individual.saddled {
                        INSTANCE_SADDLED
                    } else {
                        0
                    },
            })
        })
        .collect();
    rows.sort_unstable_by_key(|row| row.instance_id);
    rows.truncate(MAX_STABLE_ROWS);
    rows
}

impl SessionState {
    /// Send the ledger whenever it differs from the one this connection last
    /// received. A full control
    /// reserve leaves it for the next projection.
    pub(in crate::runtime) fn publish_stable(
        &mut self,
        region: &RegionState,
        catalog: &Catalog,
        now: Instant,
    ) {
        let Ok(mounts) = region.owned_stable(self.lease.entity()) else {
            return;
        };
        let owned = region.owned_mounts(self.lease.entity()).unwrap_or_default();
        let view = StableView {
            mounts: ledger(catalog, mounts.into_iter()),
            individuals: individuals(catalog, &owned),
        };
        if self.stable_sent == view {
            return;
        }
        let Some(slot) = self.reserve_control() else {
            return;
        };
        if self.send(ServerMsg::Stable(view.clone()), slot, now) {
            self.stable_sent = view;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn adr0031_ledger_names_mounts_by_public_ordinal_and_includes_zero_xp_and_omits_unknown_ones() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        let catalog = crate::load_catalog(&root).unwrap();
        let mounts = [
            ("carnotaurus-forest", 45),
            ("ankylosaurus-moss", 0),
            ("retired-mount", 9),
            ("starter-mount", 120),
        ];
        let rows = ledger(&catalog, mounts.into_iter());
        let starter = catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: "starter-mount",
            })
            .unwrap();
        let carnotaurus = catalog
            .content_ref(ContentId {
                kind: DefinitionKind::Mount,
                key: "carnotaurus-forest",
            })
            .unwrap();
        assert!(starter < carnotaurus);
        assert_eq!(
            rows,
            [
                MountExperience {
                    mount_ref: starter,
                    experience: 120
                },
                MountExperience {
                    mount_ref: carnotaurus,
                    experience: 45
                },
                MountExperience {
                    mount_ref: catalog
                        .content_ref(ContentId {
                            kind: DefinitionKind::Mount,
                            key: "ankylosaurus-moss"
                        })
                        .unwrap(),
                    experience: 0
                },
            ]
        );
        // The projected ledger is exactly what the wire accepts.
        let frame = tbg_world_protocol::encode_server(&ServerMsg::Stable(StableView {
            mounts: rows,
            individuals: Vec::new(),
        }));
        assert!(frame.is_ok());
    }
}
