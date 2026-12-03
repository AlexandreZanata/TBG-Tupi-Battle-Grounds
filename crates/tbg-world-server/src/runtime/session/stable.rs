//! The recipient's private stable ledger: each of its mounts' own experience (ADR-0031, wire 1.12).

use tbg_world_core::{
    RegionState,
    content::{Catalog, ContentId, DefinitionKind},
};
use tbg_world_protocol::{MAX_STABLE_ROWS, MountExperience, ServerMsg, StableView};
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
        let rows = ledger(catalog, mounts.into_iter());
        if self.stable_sent == rows {
            return;
        }
        let Some(slot) = self.reserve_control() else {
            return;
        };
        let view = StableView {
            mounts: rows.clone(),
        };
        if self.send(ServerMsg::Stable(view), slot, now) {
            self.stable_sent = rows;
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
        let frame =
            tbg_world_protocol::encode_server(&ServerMsg::Stable(StableView { mounts: rows }));
        assert!(frame.is_ok());
    }
}
