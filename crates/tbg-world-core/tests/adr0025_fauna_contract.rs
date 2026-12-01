//! ADR-0025: species and territories, elite spawns, bodies that never
//! overlap, the toxodon's counterattack, the ancestral's telegraphed charge
//! and visible actions.

use std::{fs, path::Path};

use serde_json::Value;
use sha2::{Digest, Sha256};
use tbg_world_core::{
    AttackCandidate, AttackOutcome, CharacterId, CharacterRevision, ClientSeq, ControlLease,
    EntityAction, EntityHandle, EntityLife, Position, RegionActivation, RegionId, RegionRunId,
    Tick, WorldId, WorldState,
    content::{Catalog, CatalogErrorClass, ContentFile, DefinitionKind},
};

const FOREST: &str = "regions/outer-forest.json";

/// Load the checked catalog, optionally editing the forest definition.
fn catalog_with(
    edit: impl FnOnce(&mut Value),
) -> Result<Catalog, tbg_world_core::content::CatalogError> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut manifest: Value =
        serde_json::from_slice(&fs::read(root.join("catalog.json")).unwrap()).unwrap();
    let mut forest: Value = serde_json::from_slice(&fs::read(root.join(FOREST)).unwrap()).unwrap();
    edit(&mut forest);
    let forest = serde_json::to_vec(&forest).unwrap();
    for entry in manifest["entries"].as_array_mut().unwrap() {
        if entry["path"] == FOREST {
            entry["sha256"] = Value::from(format!("{:x}", Sha256::digest(&forest)));
        }
    }
    let manifest = serde_json::to_vec(&manifest).unwrap();
    let paths = Catalog::definition_paths(&manifest).unwrap();
    let bytes: Vec<Vec<u8>> = paths
        .iter()
        .map(|path| {
            if path == FOREST {
                forest.clone()
            } else {
                fs::read(root.join(path)).unwrap()
            }
        })
        .collect();
    let files: Vec<ContentFile<'_>> = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect();
    Catalog::load(&manifest, &files)
}

fn world(catalog: &Catalog) -> (WorldState, RegionId) {
    let forest = RegionId::new(2).unwrap();
    let activations = [
        RegionActivation {
            region: RegionId::FIRST,
            catalog_key: "capital",
            run: RegionRunId::new(1).unwrap(),
        },
        RegionActivation {
            region: forest,
            catalog_key: "outer-forest",
            run: RegionRunId::new(2).unwrap(),
        },
    ];
    (
        WorldState::new(WorldId::FIRST, catalog, activations, 11).unwrap(),
        forest,
    )
}

fn pad(catalog: &Catalog, key: &str) -> Position {
    catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position(key)
        .unwrap()
}

/// Every farm animal the viewer sees, with its key and position.
fn animals(
    world: &WorldState,
    forest: RegionId,
    viewer: EntityHandle,
) -> Vec<(EntityHandle, String, Position)> {
    world
        .region(forest)
        .unwrap()
        .project_view(viewer, &[], &[])
        .unwrap()
        .into_iter()
        .filter(|view| view.content.kind == DefinitionKind::Creature)
        .map(|view| (view.handle, view.content.key.to_owned(), view.pose.position))
        .collect()
}

fn character(
    world: &mut WorldState,
    forest: RegionId,
    id: u64,
    at: Position,
) -> (EntityHandle, ControlLease) {
    let handle = world
        .spawn_character(
            forest,
            CharacterId::new(id).unwrap(),
            CharacterRevision::FIRST,
            at,
        )
        .unwrap();
    (handle, world.attach_control(handle).unwrap())
}

fn strike(
    world: &mut WorldState,
    forest: RegionId,
    lease: ControlLease,
    target: EntityHandle,
    tick: u64,
) -> AttackOutcome {
    let candidate = AttackCandidate {
        lease,
        seq: ClientSeq::new(tick).unwrap(),
        target,
    };
    world
        .step_with_attacks(forest, Tick::new(tick), &[candidate], &mut |_| false)
        .unwrap()
        .attack_results[0]
        .outcome
}

#[test]
fn adr0025_animal_bodies_never_overlap_while_they_graze_and_wander() {
    let catalog = catalog_with(|_| {}).unwrap();
    let (mut world, forest) = world(&catalog);
    let (viewer, _) = character(&mut world, forest, 9, pad(&catalog, "capybara-meadow"));
    for tick in 1..=1_200 {
        world.step(forest, Tick::new(tick)).unwrap();
        let seen = animals(&world, forest, viewer);
        for (index, (_, key_a, a)) in seen.iter().enumerate() {
            for (_, key_b, b) in &seen[index + 1..] {
                let extent = |key: &str| {
                    catalog.species(key).map_or_else(
                        || catalog.creature().footprint_half_extent_cm(),
                        |(_, species)| species.footprint_half_extent_cm(),
                    )
                };
                let dx = i64::from(a.x_cm - b.x_cm);
                let dz = i64::from(a.z_cm - b.z_cm);
                let apart = i64::from(extent(key_a) + extent(key_b));
                assert!(
                    dx * dx + dz * dz >= apart * apart,
                    "{key_a} and {key_b} overlap at tick {tick}"
                );
            }
        }
    }
}

#[test]
fn adr0025_an_elite_replaces_the_thirteenth_spawn_and_only_one_lives() {
    let catalog = catalog_with(|_| {}).unwrap();
    let (mut world, forest) = world(&catalog);
    let meadow = pad(&catalog, "capybara-meadow");
    let (viewer, _) = character(&mut world, forest, 9, meadow);
    world.step(forest, Tick::new(1)).unwrap();
    let mut tick = 2;
    let mut respawns = 0;
    let mut striker: Option<(EntityHandle, ControlLease)> = None;
    while tick < 12_000 {
        let seen = animals(&world, forest, viewer);
        let elders = seen
            .iter()
            .filter(|(_, key, _)| key == "capybara-elder")
            .count();
        assert!(elders <= 1, "at most one elite per territory");
        if elders == 1 {
            assert_eq!(respawns, 7, "the thirteenth capybara spawn is the elder");
            return;
        }
        let Some(&(target, _, at)) = seen.iter().find(|(handle, key, _)| {
            key == "capybara"
                && world
                    .region(forest)
                    .unwrap()
                    .entity_view(*handle)
                    .unwrap()
                    .life
                    == EntityLife::Live
        }) else {
            world.step(forest, Tick::new(tick)).unwrap();
            tick += 1;
            continue;
        };
        let before = seen.iter().filter(|(_, key, _)| key == "capybara").count();
        // Two strikes defeat a capybara; replace the striker beside it each time.
        for _ in 0..2 {
            if let Some((handle, lease)) = striker.take() {
                world.detach_control(lease).unwrap();
                world.despawn(handle).unwrap();
            }
            let current = world
                .region(forest)
                .unwrap()
                .entity_view(target)
                .map(|view| view.pose.position)
                .unwrap_or(at);
            let spot = beside(&world, forest, current);
            striker = Some(character(&mut world, forest, 1, spot));
            strike(&mut world, forest, striker.unwrap().1, target, tick);
            tick += 1;
        }
        // Wait until the slot is filled again.
        while tick < 12_000 {
            world.step(forest, Tick::new(tick)).unwrap();
            tick += 1;
            let now = animals(&world, forest, viewer);
            let regular = now.iter().filter(|(_, key, _)| key == "capybara").count();
            let elder = now.iter().any(|(_, key, _)| key == "capybara-elder");
            if regular >= before && !now.iter().any(|(handle, _, _)| *handle == target) || elder {
                respawns += 1;
                break;
            }
        }
    }
    panic!("no elder appeared");
}

fn beside(world: &WorldState, forest: RegionId, at: Position) -> Position {
    let region = world.region(forest).unwrap().definition().clone();
    let mut spot = Position::new(at.x_cm - 130, at.z_cm);
    while !region.is_walkable(spot, 40) {
        spot.x_cm -= 20;
    }
    spot
}

#[test]
fn adr0025_a_struck_toxodon_strikes_back_and_actions_are_visible() {
    let catalog = catalog_with(|_| {}).unwrap();
    let (mut world, forest) = world(&catalog);
    let wallow = pad(&catalog, "toxodon-wallow");
    let (viewer, _) = character(&mut world, forest, 9, wallow);
    world.step(forest, Tick::new(1)).unwrap();
    let (target, _, at) = animals(&world, forest, viewer)
        .into_iter()
        .find(|(_, key, _)| key == "toxodon")
        .unwrap();
    let spot = beside(&world, forest, at);
    let (actor, lease) = character(&mut world, forest, 1, spot);
    assert_eq!(
        strike(&mut world, forest, lease, target, 2),
        AttackOutcome::Applied
    );
    let region = world.region(forest).unwrap();
    assert_eq!(
        region.entity_view(actor).unwrap().action,
        EntityAction::Strike
    );
    let full = region.entity_view(actor).unwrap().max_hp;
    let mut struck_back = false;
    for tick in 3..80 {
        world.step(forest, Tick::new(tick)).unwrap();
        let region = world.region(forest).unwrap();
        if region.entity_view(actor).unwrap().hp < full {
            assert_eq!(
                region.entity_view(target).unwrap().action,
                EntityAction::Strike
            );
            struck_back = true;
            break;
        }
    }
    assert!(struck_back, "the defensive toxodon answers the strike");
}

/// The ancestral appears on the second toxodon spawn when the cadence is 1.
fn ancestral_world() -> (Catalog, WorldState, RegionId, EntityHandle, EntityHandle) {
    let catalog = catalog_with(|forest| {
        forest["species"][1]["elite_every_spawns"] = Value::from(1);
    })
    .unwrap();
    let (mut world, forest) = world(&catalog);
    let wallow = pad(&catalog, "toxodon-wallow");
    let (viewer, _) = character(
        &mut world,
        forest,
        9,
        Position::new(wallow.x_cm, wallow.z_cm - 2_000),
    );
    world.step(forest, Tick::new(1)).unwrap();
    let ancestral = animals(&world, forest, viewer)
        .into_iter()
        .find(|(_, key, _)| key == "toxodon-ancestral")
        .map(|(handle, _, _)| handle)
        .expect("the ancestral spawned");
    (catalog, world, forest, viewer, ancestral)
}

/// Bring a character into aggro range; report whether a windup was shown
/// and whether the charge itself (not a later headbutt) hit.
fn provoke(dodge: bool) -> (bool, bool) {
    let (_, mut world, forest, _, ancestral) = ancestral_world();
    let at = world
        .region(forest)
        .unwrap()
        .entity_view(ancestral)
        .unwrap()
        .pose
        .position;
    let spot = Position::new(at.x_cm, at.z_cm - 600);
    let (actor, lease) = character(&mut world, forest, 1, spot);
    let (mut wound_up, mut charge_hit) = (false, false);
    let mut seq = 1_000;
    for tick in 2..160 {
        let action = world
            .region(forest)
            .unwrap()
            .entity_view(ancestral)
            .unwrap()
            .action;
        if action == EntityAction::Windup {
            wound_up = true;
            if dodge {
                // Step sideways out of the telegraphed line during the windup.
                let direction = tbg_world_core::Direction::new(1, 0).unwrap();
                let _ = world.enqueue_movement(lease, ClientSeq::new(seq).unwrap(), direction);
                seq += 1;
            }
        }
        let before = world.region(forest).unwrap().entity_view(actor).unwrap().hp;
        world.step(forest, Tick::new(tick)).unwrap();
        let region = world.region(forest).unwrap();
        let charging = region.entity_view(ancestral).unwrap().action == EntityAction::Charge;
        if charging && region.entity_view(actor).unwrap().hp < before {
            charge_hit = true;
        }
        if wound_up && !charging && action == EntityAction::Charge {
            break;
        }
    }
    (wound_up, charge_hit)
}

#[test]
fn adr0025_the_ancestral_telegraphs_a_charge_that_a_step_aside_avoids() {
    let (wound_up, hit) = provoke(false);
    assert!(wound_up && hit, "a character that stays in line is charged");
    let (wound_up, hit) = provoke(true);
    assert!(
        wound_up && !hit,
        "stepping out of the line during the windup avoids the charge"
    );
}

#[test]
fn adr0025_territories_reject_unfriendly_or_crowded_residents() {
    let unfriendly = catalog_with(|forest| {
        forest["species"][0]["companions"] = Value::Array(Vec::new());
    })
    .unwrap_err();
    assert_eq!(unfriendly.class, CatalogErrorClass::InvalidReference);
    let crowded = catalog_with(|forest| {
        let capybaras = forest["territories"][0]["residents"][0].clone();
        forest["territories"][1]["residents"]
            .as_array_mut()
            .unwrap()
            .push(capybaras);
    })
    .unwrap_err();
    assert_eq!(
        crowded.class,
        CatalogErrorClass::InvalidTuning,
        "an exclusive territory holds one species"
    );
}
