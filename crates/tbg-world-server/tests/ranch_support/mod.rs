//! ADR-0051/0052 PostgreSQL assertions for the new titan paddocks and their rideable purchases.

use std::time::Duration;

use serde_json::Value;
use sha2::{Digest, Sha256};
use tbg_world_core::content::{Catalog, SHIPPED_DEFINITIONS, SHIPPED_MANIFEST};
use tbg_world_protocol::{
    CraftAction, CraftResult, CraftView, GEAR_INSTALLED, GearAction, GearResult, GearView,
    INSTANCE_ACTIVE, IntentKind, RanchAction, RanchOffer, RanchPayment, RanchResult, ResultCode,
    ServerMsg,
};
use tbg_world_server::persistence::{Database, StorageError};
use tokio::time::{sleep, timeout};

use super::{Fixture, WireClient, board_until, buy, family_offers, stored};

const PENS: [&str; 2] = [
    "city-ranch-pen-tyrannosaurus",
    "city-ranch-pen-brontosaurus",
];
const TITANS: [(&str, &str); 2] = [
    ("tyrannosaurus", "tyrannosaurus_saddle"),
    ("brontosaurus", "brontosaurus_saddle"),
];

/// Reconstruct the old collision envelope of the capital by suppressing only the two titan pens.
fn without_titan_enclosures() -> Catalog {
    let mut files = SHIPPED_DEFINITIONS.to_vec();
    let source = files
        .iter_mut()
        .find(|file| file.path == "regions/capital.json")
        .unwrap();
    let mut capital: Value = serde_json::from_slice(source.bytes).unwrap();
    let footprints: Vec<_> = capital["structures"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["id"].as_str().is_some_and(|id| PENS.contains(&id)))
        .map(|entry| entry["footprint"].clone())
        .collect();
    assert_eq!(footprints.len(), PENS.len());
    capital["structures"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| entry["id"].as_str().is_some_and(|id| !PENS.contains(&id)));
    capital["obstacles"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| !footprints.contains(entry));
    capital["ranch"]["pens"]
        .as_array_mut()
        .unwrap()
        .retain(|entry| {
            entry["structure_id"]
                .as_str()
                .is_some_and(|id| !PENS.contains(&id))
        });

    let bytes = serde_json::to_vec(&capital).unwrap();
    let mut manifest: Value = serde_json::from_slice(SHIPPED_MANIFEST).unwrap();
    let entry = manifest["entries"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|entry| entry["path"] == source.path)
        .unwrap();
    entry["sha256"] = format!("{:x}", Sha256::digest(&bytes)).into();
    source.bytes = &bytes;
    Catalog::load(&serde_json::to_vec(&manifest).unwrap(), &files).unwrap()
}

pub(super) async fn reject_occupied_titan_enclosures(fx: &Fixture, catalog: &Catalog, who: i64) {
    let before = without_titan_enclosures();
    Database::rebind_catalog(&fx.migrator, catalog.digest(), &before)
        .await
        .unwrap();
    let old_capital = before.region("capital").unwrap();
    let capital = catalog.region("capital").unwrap();
    for key in PENS {
        let at = capital
            .structures()
            .iter()
            .find(|structure| structure.key() == key)
            .unwrap()
            .position();
        assert!(old_capital.is_walkable(at, 150), "{key} was an open plot");
        assert!(!capital.is_walkable(at, 1), "RANCH-A3: {key} is solid");
        fx.place(who, at).await;
        assert_eq!(
            Database::rebind_catalog(&fx.migrator, before.digest(), catalog).await,
            Err(StorageError::InvalidPlacement),
            "RANCH-A3: a saved explorer in {key} blocks the catalog rebind"
        );
        let digest: Vec<u8> = fx
            .sql
            .query_one(
                "SELECT catalog_digest FROM tbg_origins.worlds WHERE world_id = 1",
                &[],
            )
            .await
            .unwrap()
            .get(0);
        assert_eq!(digest.as_slice(), before.digest().as_slice());
    }
    fx.place(who, capital.default_spawn_position()).await;
    Database::rebind_catalog(&fx.migrator, before.digest(), catalog)
        .await
        .unwrap();
}

pub(super) async fn buy_titans(fx: &Fixture, client: &mut WireClient, who: i64) -> Vec<RanchOffer> {
    let board = board_until(client, |board| {
        TITANS.iter().all(|(family, _)| {
            board
                .families
                .iter()
                .any(|entry| entry.key == *family && entry.open)
        })
    })
    .await;
    let (code, view) = client.ranch(0, RanchAction::Inspect).await;
    assert_eq!(
        (code, view.result),
        (ResultCode::Accepted, RanchResult::Ready)
    );
    let mut revision = view.revision;
    let mut bought = Vec::with_capacity(TITANS.len());
    for (family, _) in TITANS {
        let [offer] = family_offers(&board, family)[..] else {
            panic!("ADR-0052: {family} seeds one initial offer");
        };
        assert!(offer.slot.starts_with(family));
        let before = stored(fx, offer.instance).await;
        let action = buy(offer.instance, offer.price, RanchPayment::Coins);
        let (code, view) = client.ranch(revision, action).await;
        assert_eq!(
            (code, view.result),
            (ResultCode::Accepted, RanchResult::Applied)
        );
        let receipt = view.receipt.as_ref().unwrap();
        assert_eq!(
            (receipt.instance, &receipt.coat),
            (offer.instance, &offer.coat)
        );
        assert_eq!(client.ranch(revision, action).await.1.receipt, view.receipt);
        revision = view.revision;
        let after = stored(fx, offer.instance).await;
        assert_eq!((before.owner, after.owner), (None, Some(who)));
        assert_eq!(after.ownership, "owned");
        assert_eq!(
            (after.genes, after.experience),
            (before.genes, before.experience)
        );
        bought.push(offer.clone());
    }
    bought
}

/// A cold login can briefly leave no free control slot while public views arrive.
async fn workshop(
    client: &mut WireClient,
    revision: u64,
    catalog: u32,
    action: CraftAction,
) -> CraftView {
    timeout(Duration::from_secs(15), async {
        loop {
            match client
                .request(IntentKind::Craft {
                    revision,
                    catalog,
                    action,
                })
                .await
            {
                (_, Some(ServerMsg::Workshop(view))) => return view,
                (ResultCode::Busy, None) => sleep(Duration::from_millis(150)).await,
                other => panic!("expected a workshop view, got {:?}", other.0),
            }
        }
    })
    .await
    .expect("the mount artisan answers")
}

async fn stable_gear(client: &mut WireClient, revision: u64, action: GearAction) -> GearView {
    timeout(Duration::from_secs(15), async {
        loop {
            match client
                .request(IntentKind::MountGear { revision, action })
                .await
            {
                (_, Some(ServerMsg::Gear(view))) => return view,
                (ResultCode::Busy, None) => sleep(Duration::from_millis(150)).await,
                other => panic!("expected a gear view, got {:?}", other.0),
            }
        }
    })
    .await
    .expect("Casa da Montaria answers")
}

pub(super) async fn craft_saddles(client: &mut WireClient) {
    let recipe_book = workshop(client, 0, 0, CraftAction::Inspect).await;
    assert_eq!(recipe_book.station, "capital_saddlery");
    let mut revision = recipe_book.revision;
    for (_, saddle) in TITANS {
        let recipe = recipe_book
            .recipes
            .iter()
            .position(|recipe| recipe.output.item_id == saddle)
            .unwrap();
        let crafted = workshop(
            client,
            revision,
            recipe_book.catalog,
            CraftAction::Craft {
                recipe: u8::try_from(recipe).unwrap(),
                batch: 1,
            },
        )
        .await;
        assert_eq!(crafted.result, CraftResult::Applied, "ECO05: {saddle}");
        revision = crafted.revision;
    }
}

pub(super) async fn equip_and_mount_titans(client: &mut WireClient, bought: &[RanchOffer]) {
    client.drain(Duration::from_millis(300)).await;
    if client.request(IntentKind::Dismount).await.0 == ResultCode::Accepted {
        client.drain(Duration::from_secs(2)).await;
    }
    let mut gear = stable_gear(client, 0, GearAction::Inspect).await;
    for (&(_, saddle), offer) in TITANS.iter().zip(bought) {
        let row = client
            .stable
            .as_ref()
            .unwrap()
            .individuals
            .iter()
            .find(|row| row.instance_id == offer.instance)
            .unwrap();
        assert_eq!((row.level, row.genes), (offer.level, offer.genes));
        let item = gear
            .bag
            .iter()
            .find(|item| item.item_id == saddle)
            .unwrap()
            .instance;
        let mount = offer.instance;
        gear = stable_gear(client, gear.revision, GearAction::Equip { mount, item }).await;
        assert_eq!(
            gear.result,
            GearResult::Applied,
            "ECO05: {saddle} fits {}",
            offer.coat
        );
        let loadout = gear
            .mounts
            .iter()
            .find(|entry| entry.instance == mount)
            .unwrap();
        assert!(loadout.pieces.iter().any(|piece| {
            piece.instance == item && piece.place == GEAR_INSTALLED && piece.mount == mount
        }));
        assert_eq!(
            client
                .request(IntentKind::SelectIndividual { instance_id: mount })
                .await
                .0,
            ResultCode::Accepted,
            "ADR-0052: the bought individual can be selected"
        );
        client.drain(Duration::from_millis(300)).await;
        assert!(
            client
                .stable
                .as_ref()
                .unwrap()
                .individuals
                .iter()
                .any(|row| { row.instance_id == mount && row.flags & INSTANCE_ACTIVE != 0 })
        );
        // Selecting at Casa da Montaria mounts the individual immediately.
        assert_eq!(
            client.request(IntentKind::Dismount).await.0,
            ResultCode::Accepted
        );
        client.drain(Duration::from_secs(2)).await;
        assert_eq!(
            client.request(IntentKind::Mount).await.0,
            ResultCode::Accepted
        );
        client.drain(Duration::from_secs(2)).await;
        assert_eq!(
            client.request(IntentKind::Dismount).await.0,
            ResultCode::Accepted
        );
        client.drain(Duration::from_secs(2)).await;
    }
}
