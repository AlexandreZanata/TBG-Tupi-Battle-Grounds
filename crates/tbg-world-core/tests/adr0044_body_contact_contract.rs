//! ADR-0044 Dynamic Body Contact contract (MOTION11): explorers meet at their visible
//! surfaces instead of invisible circles; heavier bodies push lighter ones within a
//! bounded budget; nothing passes through; a push is never an attack; service NPCs stay
//! in their authorized area; the legacy catalog keeps MOTION08 circles (rollback); and
//! the same inputs always give the same positions.

#[path = "support/regions.rs"]
mod regions;

use std::{fs, path::Path};

use tbg_world_core::{
    AttackCandidate, AttackOutcome, CharacterId, CharacterRevision, ClientSeq, ControlLease,
    Direction, EntityHandle, MovePose, Position, RegionId, RideCommand, Tick, WorldState,
    contact::separation,
    content::{Catalog, ContentFile},
};

fn load(skip_physics: bool) -> Catalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("catalog.json")).unwrap()).unwrap();
    if skip_physics {
        // Rollback: a catalog without the physics definition keeps MOTION08 circles.
        manifest["entries"]
            .as_array_mut()
            .unwrap()
            .retain(|entry| entry["kind"] != "physics");
    }
    let manifest = serde_json::to_vec(&manifest).unwrap();
    let paths = Catalog::all_definition_paths(&manifest).unwrap();
    let bytes = paths
        .iter()
        .map(|path| fs::read(root.join(path)).unwrap())
        .collect::<Vec<_>>();
    let files = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect::<Vec<_>>();
    Catalog::load(&manifest, &files).unwrap()
}

struct Crowd {
    world: WorldState,
    region: RegionId,
    actors: Vec<(EntityHandle, ControlLease)>,
    tick: u64,
    seq: u64,
    attacks: usize,
}

impl Crowd {
    fn new(catalog: &Catalog, region: &str, spots: &[Position]) -> Self {
        let region = catalog.region_id(region).unwrap();
        let mut world = regions::world(catalog, 1, 11);
        let actors = spots
            .iter()
            .enumerate()
            .map(|(index, &spot)| {
                let handle = world
                    .spawn_character(
                        region,
                        CharacterId::new(index as u64 + 1).unwrap(),
                        CharacterRevision::FIRST,
                        spot,
                    )
                    .unwrap();
                (handle, world.attach_control(handle).unwrap())
            })
            .collect();
        Self {
            world,
            region,
            actors,
            tick: 0,
            seq: 0,
            attacks: 0,
        }
    }

    fn step(&mut self) {
        self.tick += 1;
        let step = self.world.step(self.region, Tick::new(self.tick)).unwrap();
        self.attacks += step.attack_results.len();
    }

    fn dismount_all(&mut self, catalog: &Catalog) {
        for actor in 0..self.actors.len() {
            self.seq += 1;
            let lease = self.actors[actor].1;
            self.world
                .enqueue_ride(
                    lease,
                    ClientSeq::new(self.seq).unwrap(),
                    RideCommand::Dismount,
                )
                .unwrap();
        }
        for _ in 0..=catalog.mount().rider().dismount_ticks() {
            self.step();
        }
    }

    fn hold(&mut self, actor: usize, x: i8, z: i8) {
        self.seq += 1;
        let lease = self.actors[actor].1;
        self.world
            .enqueue_movement(
                lease,
                ClientSeq::new(self.seq).unwrap(),
                Direction::new(x, z).unwrap(),
            )
            .unwrap();
    }

    fn pose(&self, actor: usize) -> MovePose {
        self.view(self.actors[actor].0).0
    }

    fn view(&self, handle: EntityHandle) -> (MovePose, String, u16) {
        let view = self
            .world
            .region(self.region)
            .unwrap()
            .entity_view(handle)
            .unwrap();
        (view.pose, view.content.key.to_owned(), view.hp)
    }

    /// The surface gap between two entities' contact volumes.
    fn gap(&self, catalog: &Catalog, a: EntityHandle, b: EntityHandle) -> i64 {
        let physics = catalog.physics().unwrap();
        let placed = |handle| {
            let (pose, key, _) = self.view(handle);
            physics
                .profile(&key)
                .unwrap()
                .body
                .placed(pose.position, pose.facing)
        };
        separation(&placed(a), &placed(b)).gap_cm
    }
}

/// An open meadow spot west of the capybaras, as the riding contract uses.
fn meadow(catalog: &Catalog) -> Position {
    let meadow = catalog
        .region("outer-forest")
        .unwrap()
        .spawn_pad_position("capybara-meadow")
        .unwrap();
    Position::new(meadow.x_cm - 1_500, meadow.z_cm)
}

#[test]
fn c1_explorers_on_foot_meeting_head_on_touch_at_their_surfaces_and_sidestep() {
    let catalog = load(false);
    let at = meadow(&catalog);
    let mut crowd = Crowd::new(
        &catalog,
        "outer-forest",
        &[at, Position::new(at.x_cm, at.z_cm + 400)],
    );
    crowd.dismount_all(&catalog);
    let (a, b) = (crowd.pose(0).position, crowd.pose(1).position);
    crowd.hold(0, 0, 1);
    crowd.hold(1, 0, -1);
    let mut closest = i64::MAX;
    for _ in 0..40 {
        crowd.step();
        let gap = crowd.gap(&catalog, crowd.actors[0].0, crowd.actors[1].0);
        assert!(gap >= -2, "never pass through: {gap}");
        closest = closest.min(gap);
    }
    let (end_a, end_b) = (crowd.pose(0).position, crowd.pose(1).position);
    assert!(
        (-2..=4).contains(&closest),
        "they meet at their surfaces: {closest}"
    );
    assert!(
        end_a.z_cm > end_b.z_cm,
        "they slide past each other: {end_a:?} {end_b:?}"
    );
    // Equal bodies share the sidestep: each moved aside as far, to its own side.
    let (aside_a, aside_b) = (end_a.x_cm - a.x_cm, end_b.x_cm - b.x_cm);
    assert!(aside_a * aside_b < 0, "{aside_a} {aside_b}");
    assert!((aside_a + aside_b).abs() <= 2, "{aside_a} {aside_b}");
    assert!(((end_a.z_cm - a.z_cm) - (b.z_cm - end_b.z_cm)).abs() <= 2);
}

#[test]
fn c2_a_mounted_explorer_shoulders_a_walker_aside_without_attacking_it() {
    let catalog = load(false);
    let at = meadow(&catalog);
    // The second explorer's rider lands right in front of the first one's raptor.
    let rider_offset = catalog.mount().rider().dismount_offset_cm();
    let mut crowd = Crowd::new(
        &catalog,
        "outer-forest",
        &[at, Position::new(at.x_cm - rider_offset, at.z_cm + 300)],
    );
    crowd.seq += 1;
    let lease = crowd.actors[1].1;
    crowd
        .world
        .enqueue_ride(
            lease,
            ClientSeq::new(crowd.seq).unwrap(),
            RideCommand::Dismount,
        )
        .unwrap();
    for _ in 0..=catalog.mount().rider().dismount_ticks() {
        crowd.step();
    }
    let walker = crowd.pose(1).position;
    let (_, _, hp) = crowd.view(crowd.actors[1].0);
    crowd.hold(0, 0, 1);
    for _ in 0..40 {
        crowd.step();
        let gap = crowd.gap(&catalog, crowd.actors[0].0, crowd.actors[1].0);
        assert!(gap >= -2, "never pass through: {gap}");
    }
    let rider = crowd.pose(0).position;
    let pushed = crowd.pose(1).position;
    let moved = (i64::from(pushed.x_cm - walker.x_cm).pow(2)
        + i64::from(pushed.z_cm - walker.z_cm).pow(2))
    .isqrt();
    assert!(
        rider.z_cm - at.z_cm >= 400,
        "the raptor kept going: {rider:?}"
    );
    assert!(moved >= 150, "the walker was pushed along: {moved}");
    assert_eq!(crowd.view(crowd.actors[1].0).2, hp, "a push never hurts");
    assert_eq!(crowd.attacks, 0, "a push is never an attack");
}

/// Walk an explorer at its own parked raptor's flank: its smallest centre offset while
/// alongside the raptor's torso (and whether it then slid past the torso), the closest the
/// two centres came, and the deepest contact-volume overlap.
fn walk_into_flank(catalog: &Catalog) -> ((i32, bool), i64, i64) {
    let at = meadow(catalog);
    let mut crowd = Crowd::new(catalog, "outer-forest", &[at]);
    crowd.dismount_all(catalog);
    // The rider stands 85 cm east of the parked raptor, which faces north.
    crowd.hold(0, -1, 0);
    let mut deepest = i64::MAX;
    let mut closest = i64::MAX;
    let mut alongside = i32::MAX;
    let parked = crowd
        .world
        .region(crowd.region)
        .unwrap()
        .entity_view(crowd.actors[0].0)
        .unwrap()
        .parked_mount
        .unwrap();
    for _ in 0..20 {
        crowd.step();
        if catalog.physics().is_some() {
            deepest = deepest.min(crowd.gap(catalog, crowd.actors[0].0, parked));
        }
        let (a, b) = (crowd.pose(0).position, crowd.view(parked).0.position);
        let distance =
            (i64::from(a.x_cm - b.x_cm).pow(2) + i64::from(a.z_cm - b.z_cm).pow(2)).isqrt();
        closest = closest.min(distance);
        if (a.z_cm - b.z_cm).abs() <= TORSO_SPAN_CM {
            alongside = alongside.min(a.x_cm - b.x_cm);
        }
    }
    let (end, mount) = (crowd.pose(0).position, crowd.view(parked).0.position);
    let slid = (end.z_cm - mount.z_cm).abs() > TORSO_SPAN_CM;
    ((alongside, slid), closest, deepest)
}

/// Rider centres within this of the raptor's centre, along its spine, face its torso.
const TORSO_SPAN_CM: i32 = 30;

#[test]
fn c3_a_walker_meets_a_parked_raptors_flank_at_its_surface_then_slides_along() {
    let catalog = load(false);
    let ((alongside, slid), _, deepest) = walk_into_flank(&catalog);
    // Flank radius 26 + rider 20 + skin 2, not an invisible circle farther out.
    assert!((44..=52).contains(&alongside), "{alongside}");
    assert!(deepest >= -2, "{deepest}");
    // Pressing straight in, it slides round the anchored raptor instead of stopping dead.
    assert!(slid, "it slid along the flank");
}

#[test]
fn c4_a_catalog_without_physics_keeps_motion08_circles() {
    let catalog = load(true);
    assert!(catalog.physics().is_none());
    let (_, closest, _) = walk_into_flank(&catalog);
    let rider = catalog.mount().rider().footprint_half_extent_cm();
    let mount = catalog.mount().footprint_half_extent_cm();
    // MOTION08 circles: the centres never come closer than both footprints and the margin.
    assert!(closest >= i64::from(rider + mount + 4), "{closest}");
}

#[test]
fn c5_the_same_inputs_resolve_to_the_same_positions() {
    let catalog = load(false);
    let at = meadow(&catalog);
    let spots = [
        at,
        Position::new(at.x_cm + 30, at.z_cm + 260),
        Position::new(at.x_cm - 40, at.z_cm + 520),
    ];
    let run = || {
        let mut crowd = Crowd::new(&catalog, "outer-forest", &spots);
        crowd.hold(0, 0, 1);
        crowd.hold(2, 0, -1);
        let mut trace = Vec::new();
        for _ in 0..60 {
            crowd.step();
            trace.extend((0..3).map(|actor| crowd.pose(actor)));
        }
        trace
    };
    assert_eq!(run(), run());
}

#[test]
fn c6_a_farmer_nudged_by_an_explorer_stays_in_its_authorized_area() {
    let catalog = load(false);
    let capital = catalog.region("capital").unwrap();
    let farmer = &capital.farmers()[0];
    let (a, b) = (farmer.point(0), farmer.point(1));
    let tether = catalog
        .physics()
        .unwrap()
        .profile(&farmer.id)
        .unwrap()
        .tether
        .unwrap();
    // The rider lands on the middle of the farmer's path; its raptor parks to the west.
    let middle = Position::new((a.x_cm + b.x_cm) / 2, (a.z_cm + b.z_cm) / 2);
    let offset = catalog.mount().rider().dismount_offset_cm();
    let mut crowd = Crowd::new(
        &catalog,
        "capital",
        &[Position::new(middle.x_cm - offset, middle.z_cm)],
    );
    crowd.dismount_all(&catalog);
    let region = crowd.world.region(crowd.region).unwrap();
    let worker = region
        .project_view(crowd.actors[0].0, &[], &[])
        .unwrap()
        .into_iter()
        .find(|view| view.content.key == farmer.id)
        .unwrap()
        .handle;
    let mut touched = false;
    for _ in 0..800 {
        crowd.step();
        let gap = crowd.gap(&catalog, worker, crowd.actors[0].0);
        assert!(gap >= -2, "never pass through: {gap}");
        touched |= gap <= 4;
        // Distance from the work path: the farmer may be nudged only inside its area.
        let at = crowd.view(worker).0.position;
        let off_path = if a.x_cm == b.x_cm {
            (at.x_cm - a.x_cm).abs()
        } else {
            (at.z_cm - a.z_cm).abs()
        };
        assert!(off_path <= tether.radius_cm + 6, "{off_path}");
    }
    assert!(touched, "the farmer reached the explorer");
}

#[test]
fn c7_a_defensive_animal_held_at_its_surface_still_strikes_back() {
    // Reach is never shortened by the collider (ADR-0044): the secernosaurus's calibrated
    // muzzle reaches past its legacy strike circle, yet pressed against an explorer it
    // still answers a strike, and the two bodies never pass through each other.
    let catalog = load(false);
    let vale = catalog
        .region("ancient-highlands")
        .unwrap()
        .spawn_pad_position("highland-vale")
        .unwrap();
    let mut crowd = Crowd::new(
        &catalog,
        "ancient-highlands",
        &[Position::new(vale.x_cm, vale.z_cm - 2_000)],
    );
    crowd.step();
    let viewer = crowd.actors[0].0;
    let (target, at) = crowd
        .world
        .region(crowd.region)
        .unwrap()
        .project_view(viewer, &[], &[])
        .unwrap()
        .into_iter()
        .find(|view| view.content.key == "secernosaurus")
        .map(|view| (view.handle, view.pose.position))
        .expect("a secernosaurus grazes in the vale");
    let spawned = [(0, -260), (0, 260), (260, 0), (-260, 0)]
        .into_iter()
        .find_map(|(dx, dz)| {
            crowd
                .world
                .spawn_character(
                    crowd.region,
                    CharacterId::new(2).unwrap(),
                    CharacterRevision::FIRST,
                    Position::new(at.x_cm + dx, at.z_cm + dz),
                )
                .ok()
        })
        .expect("an open spot beside the secernosaurus");
    let lease = crowd.world.attach_control(spawned).unwrap();
    crowd.tick += 1;
    let candidate = AttackCandidate {
        lease,
        seq: ClientSeq::new(9_000).unwrap(),
        target,
    };
    let outcome = crowd
        .world
        .step_with_attacks(
            crowd.region,
            Tick::new(crowd.tick),
            &[candidate],
            &mut |_| false,
        )
        .unwrap()
        .attack_results[0]
        .outcome;
    assert_eq!(outcome, AttackOutcome::Applied);
    let full = crowd.view(spawned).2;
    let mut struck_back = false;
    for _ in 0..120 {
        crowd.step();
        assert!(
            crowd.gap(&catalog, target, spawned) >= -2,
            "never pass through"
        );
        if crowd.view(spawned).2 < full {
            struck_back = true;
            break;
        }
    }
    assert!(
        struck_back,
        "the defensive secernosaurus answers the strike"
    );
}
