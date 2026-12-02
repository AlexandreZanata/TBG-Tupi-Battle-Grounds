//! ADR-0026 navigation contract (C005 N1–N8): every click-to-move order
//! ends, the server never cuts a step the pilot chose, and no order ever
//! trembles, in both preview regions, for every Evolution footprint, around
//! still and moving animals, and while chasing moving targets. Held keys
//! against walls never jitter either.

use std::{fs, path::Path};

use tbg_world_core::{
    Direction, Facing, MovePose, MoveProfile, Position, SimulationRng,
    content::{Catalog, ContentFile, RegionDefinition},
    navigation::{Body, NavGrid, Pilot, PilotRequest, PilotStep, arrive_cm},
    step_movement, step_movement_with,
};

fn catalog() -> Catalog {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let manifest = fs::read(root.join("catalog.json")).unwrap();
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

/// The starter footprint and both Evolution forms.
fn profiles(catalog: &Catalog) -> Vec<MoveProfile> {
    let mount = catalog.mount();
    std::iter::once(mount.footprint_half_extent_cm())
        .chain(
            mount
                .evolution()
                .iter()
                .map(|form| form.footprint_half_extent_cm()),
        )
        .map(|extent| MoveProfile::new(mount.step_cm(), extent).unwrap())
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Arrived,
    Unreachable,
    TimedOut,
}

#[derive(Debug)]
struct Run {
    outcome: Outcome,
    positions: Vec<Position>,
    directions: Vec<(i8, i8)>,
    /// Steps the server integrator cut short (N2: always zero).
    cut_steps: usize,
    /// Steps that ended touching a body the run did not start in.
    body_contacts: usize,
}

impl Run {
    fn last(&self) -> Position {
        *self.positions.last().unwrap()
    }

    /// N3: two reversals in a row (A, B, A) is the tremble.
    fn trembles(&self) -> bool {
        let reversal = |a: (i8, i8), b: (i8, i8)| {
            i32::from(a.0) * i32::from(b.0) + i32::from(a.1) * i32::from(b.1) < 0
        };
        self.directions
            .windows(3)
            .any(|w| reversal(w[0], w[1]) && reversal(w[1], w[2]))
    }

    /// On still geometry a route never comes back to where it was.
    fn revisits(&self, radius: i64) -> bool {
        self.positions.iter().enumerate().any(|(index, here)| {
            self.positions[..index.saturating_sub(3)]
                .iter()
                .any(|earlier| distance(*earlier, *here) <= radius)
        })
    }
}

struct World<'a> {
    region: &'a RegionDefinition,
    profile: MoveProfile,
}

impl World<'_> {
    fn drive(
        &self,
        start: Position,
        max_ticks: usize,
        mut goal: impl FnMut(usize) -> Position,
        mut bodies: impl FnMut(usize) -> Vec<Body>,
    ) -> Run {
        let mut pilot = Pilot::default();
        let mut pose = MovePose {
            position: start,
            facing: Facing::North,
        };
        let mut run = Run {
            outcome: Outcome::TimedOut,
            positions: vec![start],
            directions: Vec::new(),
            cut_steps: 0,
            body_contacts: 0,
        };
        let extent = self.profile.half_extent_cm();
        let started_in: Vec<Body> = bodies(0)
            .into_iter()
            .filter(|body| body.touches(start, extent))
            .collect();
        for tick in 0..max_ticks {
            let bodies_now = bodies(tick);
            let request = PilotRequest {
                region: self.region,
                profile: self.profile,
                from: pose.position,
                goal: goal(tick),
                bodies: &bodies_now,
            };
            let direction = match pilot.step(&request) {
                PilotStep::Steer(direction) => direction,
                PilotStep::Arrived => {
                    run.outcome = Outcome::Arrived;
                    return run;
                }
                PilotStep::Unreachable => {
                    run.outcome = Outcome::Unreachable;
                    return run;
                }
            };
            let mut cut = false;
            let free = step_movement_with(pose, self.profile, direction, |_, _, _| true);
            pose = step_movement_with(pose, self.profile, direction, |a, b, extent| {
                let open = self.region.sweep_axis(a, b, extent);
                cut |= !open;
                open
            });
            run.cut_steps += usize::from(cut || free.position != pose.position);
            run.body_contacts += usize::from(
                bodies_now
                    .iter()
                    .any(|body| body.touches(pose.position, extent) && !started_in.contains(body)),
            );
            run.positions.push(pose.position);
            run.directions.push(direction.components());
        }
        run
    }
}

fn distance(a: Position, b: Position) -> i64 {
    let dx = i64::from(a.x_cm) - i64::from(b.x_cm);
    let dz = i64::from(a.z_cm) - i64::from(b.z_cm);
    (dx * dx + dz * dz).isqrt()
}

fn random_in(rng: &mut SimulationRng, low: i32, high: i32) -> i32 {
    low + (rng.next_u64() % u64::from((high - low).max(1) as u32)) as i32
}

/// A walkable start anywhere in the region.
fn walkable_point(rng: &mut SimulationRng, region: &RegionDefinition, extent: i32) -> Position {
    let (min, max) = (region.bounds().min(), region.bounds().max());
    loop {
        let point = Position::new(
            random_in(rng, min.x_cm, max.x_cm),
            random_in(rng, min.z_cm, max.z_cm),
        );
        if region.is_walkable(point, extent) {
            return point;
        }
    }
}

/// Any click: inside, on obstacles and water, or a little outside the bounds.
fn any_click(rng: &mut SimulationRng, region: &RegionDefinition) -> Position {
    let (min, max) = (region.bounds().min(), region.bounds().max());
    Position::new(
        random_in(rng, min.x_cm - 500, max.x_cm + 500),
        random_in(rng, min.z_cm - 500, max.z_cm + 500),
    )
}

/// Ticks a route of this length may take: its length at full speed with
/// room for turns, plus a little for planning around corners.
fn tick_budget(world: &World<'_>, start: Position, goal: Position) -> usize {
    let wide = world.profile.half_extent_cm() + world.profile.step_cm();
    let grid = NavGrid::build(world.region, wide);
    let route = grid.route(world.region, start, goal).unwrap_or_default();
    let mut anchor = start;
    let mut length = 0;
    for point in route {
        length += distance(anchor, point);
        anchor = point;
    }
    let straight = distance(start, goal);
    (length.max(straight) * 3 / 2 / i64::from(world.profile.step_cm())) as usize + 80
}

/// A blocked click may end one grid cell (25 cm) beyond the nearest open
/// point, on the side nearer the start, plus cell rounding and arrival.
const SNAP_SLACK_CM: i64 = 60;

/// The nearest point to `goal` where the planning margin fits.
fn nearest_open(world: &World<'_>, goal: Position) -> i64 {
    let wide = world.profile.half_extent_cm() + world.profile.step_cm();
    let mut best = i64::MAX;
    for dx in (-2_400..=2_400).step_by(25) {
        for dz in (-2_400..=2_400).step_by(25) {
            let point = Position::new(goal.x_cm + dx, goal.z_cm + dz);
            if world.region.is_walkable(point, wide) {
                best = best.min(distance(point, goal));
            }
        }
    }
    best
}

fn assert_clean(run: &Run, label: &str) {
    assert_eq!(run.cut_steps, 0, "{label}: the server cut a step: {run:?}");
    assert!(!run.trembles(), "{label}: trembles: {:?}", run.directions);
}

/// N1–N3 over random clicks in both regions and every footprint.
#[test]
fn n1_every_click_in_both_regions_ends_cleanly() {
    let catalog = catalog();
    let mut rng = SimulationRng::new(0x0026_0001);
    let mut orders = 0;
    let mut longest = 0;
    for key in ["outer-forest", "capital"] {
        let region = catalog.region(key).unwrap();
        for profile in profiles(&catalog) {
            let world = World { region, profile };
            let arrive = i64::from(arrive_cm(profile));
            for _ in 0..140 {
                let start = walkable_point(&mut rng, region, profile.half_extent_cm());
                let goal = any_click(&mut rng, region);
                let budget = tick_budget(&world, start, goal);
                let run = world.drive(start, budget, |_| goal, |_| Vec::new());
                let label = format!("{key} {profile:?} {start:?} -> {goal:?}");
                assert_eq!(run.outcome, Outcome::Arrived, "{label}: {run:?}");
                assert_clean(&run, &label);
                assert!(!run.revisits(arrive), "{label}: revisits");
                let nearest = nearest_open(&world, goal);
                assert!(
                    distance(run.last(), goal) <= nearest.max(0) + SNAP_SLACK_CM,
                    "{label}: stopped {} cm away, the nearest open point is {nearest} cm away",
                    distance(run.last(), goal)
                );
                orders += 1;
                longest = longest.max(run.positions.len());
            }
        }
    }
    eprintln!("N1: {orders} orders, longest {longest} ticks");
}

/// N1 at the exact goal: a walkable click is reached within arrival distance.
#[test]
fn n1_walkable_clicks_are_reached_exactly() {
    let catalog = catalog();
    let region = catalog.region("outer-forest").unwrap();
    let mut rng = SimulationRng::new(0x0026_0002);
    for profile in profiles(&catalog) {
        let world = World { region, profile };
        let wide = profile.half_extent_cm() + profile.step_cm();
        for _ in 0..120 {
            let start = walkable_point(&mut rng, region, profile.half_extent_cm());
            let goal = walkable_point(&mut rng, region, wide);
            let run = world.drive(
                start,
                tick_budget(&world, start, goal),
                |_| goal,
                |_| Vec::new(),
            );
            assert_eq!(run.outcome, Outcome::Arrived, "{start:?} -> {goal:?}");
            assert!(distance(run.last(), goal) <= i64::from(arrive_cm(profile)));
            assert_clean(&run, "walkable click");
        }
    }
}

/// N2: clicks on every obstacle, pond and outside corner stop beside them.
#[test]
fn n2_clicks_on_obstacles_and_water_stop_at_the_nearest_reachable_point() {
    let catalog = catalog();
    for key in ["outer-forest", "capital"] {
        let region = catalog.region(key).unwrap();
        let profile = *profiles(&catalog).last().unwrap();
        let world = World { region, profile };
        let (min, max) = (region.bounds().min(), region.bounds().max());
        let mut goals: Vec<Position> = region
            .obstacles()
            .iter()
            .chain(region.water())
            .map(|area| {
                Position::new(
                    (area.min().x_cm + area.max().x_cm) / 2,
                    (area.min().z_cm + area.max().z_cm) / 2,
                )
            })
            .collect();
        goals.extend([
            Position::new(min.x_cm - 800, min.z_cm - 800),
            Position::new(max.x_cm + 800, max.z_cm + 800),
            Position::new(min.x_cm - 800, max.z_cm + 800),
        ]);
        let mut rng = SimulationRng::new(0x0026_0003);
        for goal in goals {
            for _ in 0..6 {
                let start = walkable_point(&mut rng, region, profile.half_extent_cm());
                let run = world.drive(
                    start,
                    tick_budget(&world, start, goal),
                    |_| goal,
                    |_| Vec::new(),
                );
                let label = format!("{key} {start:?} -> {goal:?}");
                assert_eq!(run.outcome, Outcome::Arrived, "{label}");
                assert_clean(&run, &label);
                let nearest = nearest_open(&world, goal);
                assert!(
                    distance(run.last(), goal) <= nearest + SNAP_SLACK_CM,
                    "{label}"
                );
            }
        }
    }
}

/// A herd grazing around a point: bodies of the preview species' sizes.
fn herd(
    rng: &mut SimulationRng,
    region: &RegionDefinition,
    around: Position,
    count: usize,
) -> Vec<Body> {
    let sizes: Vec<(i32, i32)> = region
        .species()
        .iter()
        .flat_map(|species| std::iter::once(species).chain(species.elite()))
        .map(|species| (species.body_half_length_cm(), species.body_half_width_cm()))
        .collect();
    (0..count)
        .map(|index| {
            let (length, width) = sizes[index % sizes.len()];
            let center = Position::new(
                around.x_cm + random_in(rng, -500, 500),
                around.z_cm + random_in(rng, -500, 500),
            );
            Body::new(center, length, width, (rng.next_u64() % 8) as u8)
        })
        .collect()
}

/// N4: still animals on the way are walked around without touching or trembling.
#[test]
fn n4_still_herds_on_the_way_are_passed() {
    let catalog = catalog();
    let region = catalog.region("outer-forest").unwrap();
    let mut rng = SimulationRng::new(0x0026_0004);
    let mut detours = 0;
    for profile in profiles(&catalog) {
        let world = World { region, profile };
        for _ in 0..90 {
            let start = walkable_point(&mut rng, region, profile.half_extent_cm());
            let goal = walkable_point(
                &mut rng,
                region,
                profile.half_extent_cm() + profile.step_cm(),
            );
            let middle = Position::new((start.x_cm + goal.x_cm) / 2, (start.z_cm + goal.z_cm) / 2);
            let animals = herd(&mut rng, region, middle, 6);
            let budget = tick_budget(&world, start, goal) * 2;
            let run = world.drive(start, budget, |_| goal, |_| animals.clone());
            let label = format!("{profile:?} {start:?} -> {goal:?}");
            assert_eq!(run.outcome, Outcome::Arrived, "{label}");
            assert_clean(&run, &label);
            assert_eq!(run.body_contacts, 0, "{label}: walked into an animal");
            detours += usize::from(run.positions.len() > distance(start, goal) as usize / 15 + 4);
        }
    }
    eprintln!("N4: {detours} orders detoured around a herd");
}

/// A body that paces back and forth across a line.
fn pacing(center: Position, tick: usize, period: usize, span: i32, facing: u8) -> Body {
    let phase = (tick % (2 * period)) as i32;
    let offset = if phase < period as i32 {
        phase
    } else {
        2 * period as i32 - phase
    };
    let shift = offset * span / period as i32 - span / 2;
    let (x, z) = if facing % 4 == 0 {
        (0, shift)
    } else {
        (shift, 0)
    };
    Body::new(
        Position::new(center.x_cm + x, center.z_cm + z),
        110,
        55,
        facing,
    )
}

/// N5: animals that keep crossing the route never trap or shake the character.
#[test]
fn n5_moving_animals_never_trap_the_character() {
    let catalog = catalog();
    let region = catalog.region("outer-forest").unwrap();
    let mut rng = SimulationRng::new(0x0026_0005);
    let mut outcomes = [0usize; 3];
    for profile in profiles(&catalog) {
        let world = World { region, profile };
        for case in 0..60 {
            let start = walkable_point(&mut rng, region, profile.half_extent_cm());
            let goal = walkable_point(
                &mut rng,
                region,
                profile.half_extent_cm() + profile.step_cm(),
            );
            let middle = Position::new((start.x_cm + goal.x_cm) / 2, (start.z_cm + goal.z_cm) / 2);
            let crossings: Vec<(Position, usize, i32, u8)> = (0..4)
                .map(|index| {
                    let center = Position::new(
                        middle.x_cm + random_in(&mut rng, -300, 300),
                        middle.z_cm + random_in(&mut rng, -300, 300),
                    );
                    (
                        center,
                        10 + index * 7 + case % 5,
                        500,
                        if index % 2 == 0 { 0 } else { 2 },
                    )
                })
                .collect();
            let budget = tick_budget(&world, start, goal) * 2 + 120;
            let run = world.drive(
                start,
                budget,
                |_| goal,
                |tick| {
                    crossings
                        .iter()
                        .map(|(center, period, span, facing)| {
                            pacing(*center, tick, *period, *span, *facing)
                        })
                        .collect()
                },
            );
            let label = format!("{profile:?} {start:?} -> {goal:?}");
            assert_ne!(run.outcome, Outcome::TimedOut, "{label}: never ended");
            assert_clean(&run, &label);
            outcomes[match run.outcome {
                Outcome::Arrived => 0,
                Outcome::Unreachable => 1,
                Outcome::TimedOut => 2,
            }] += 1;
        }
    }
    eprintln!("N5: arrived {}, gave up {}", outcomes[0], outcomes[1]);
    assert!(
        outcomes[0] >= outcomes[1] * 9,
        "moving animals stopped too many orders: {outcomes:?}"
    );
}

/// N6: a row of animals closing a gap ends the order without trembling; the
/// character reaches the other side once it ignores the bodies (the server
/// lets characters pass through animals).
#[test]
fn n6_a_wall_of_animals_ends_the_order_cleanly() {
    let catalog = catalog();
    let region = catalog.region("outer-forest").unwrap();
    let profile = profiles(&catalog)[0];
    let world = World { region, profile };
    let mut rng = SimulationRng::new(0x0026_0006);
    for _ in 0..40 {
        let start = walkable_point(&mut rng, region, profile.half_extent_cm() + 400);
        let goal = Position::new(start.x_cm + 1_200, start.z_cm);
        if !region.is_walkable(goal, profile.half_extent_cm() + 400) {
            continue;
        }
        // A wall 40 m long, two bodies thick, across the straight line.
        let wall: Vec<Body> = (-20..=20)
            .flat_map(|index| {
                [0, 140].map(|depth| {
                    Body::new(
                        Position::new(start.x_cm + 600 + depth, start.z_cm + index * 100),
                        55,
                        55,
                        0,
                    )
                })
            })
            .collect();
        let run = world.drive(start, 2_000, |_| goal, |_| wall.clone());
        assert_ne!(run.outcome, Outcome::TimedOut, "{start:?}: never ended");
        assert_clean(&run, "wall");
    }
}

/// N7: chasing and following moving targets never trembles.
#[test]
fn n7_chasing_moving_targets_never_trembles() {
    let catalog = catalog();
    let region = catalog.region("outer-forest").unwrap();
    let mut rng = SimulationRng::new(0x0026_0007);
    for profile in profiles(&catalog) {
        let world = World { region, profile };
        for case in 0..45 {
            let start = walkable_point(&mut rng, region, profile.half_extent_cm() + 600);
            let center = Position::new(
                start.x_cm + random_in(&mut rng, -600, 600),
                start.z_cm + random_in(&mut rng, -600, 600),
            );
            // Fleeing prey runs at 14 cm per tick, slower than the mount's 15.
            let target = move |tick: usize| -> Position {
                let t = tick as i64;
                match case % 3 {
                    // A circle of 4 m radius.
                    0 => {
                        let angle = t * 14 * 1000 / 400; // milliradians
                        let (s, c) = ((angle as f64 / 1000.0).sin(), (angle as f64 / 1000.0).cos());
                        Position::new(
                            center.x_cm + (400.0 * c) as i32,
                            center.z_cm + (400.0 * s) as i32,
                        )
                    }
                    // Zig-zag: 2 s one way, 2 s back at an angle.
                    1 => {
                        let leg = (t / 40) % 2;
                        let along = (t % 40) * 14;
                        let x = center.x_cm + (t / 40) as i32 * 280;
                        let z = if leg == 0 { along } else { 560 - along };
                        Position::new(x, center.z_cm + z as i32)
                    }
                    // Straight flight that stops after 3 s.
                    _ => Position::new(center.x_cm + (t.min(60) * 14) as i32, center.z_cm),
                }
            };
            let run = world.drive(start, 300, target, |_| Vec::new());
            assert_clean(&run, &format!("chase case {case} {profile:?}"));
        }
    }
}

/// N8: held keys against any wall or corner never jitter: on each axis the
/// character only moves one way, then stays put.
#[test]
fn n8_held_keys_never_jitter_against_walls() {
    let catalog = catalog();
    for key in ["outer-forest", "capital"] {
        let region = catalog.region(key).unwrap();
        let profile = *profiles(&catalog).last().unwrap();
        let mut rng = SimulationRng::new(0x0026_0008);
        let headings: Vec<Direction> = (-1..=1)
            .flat_map(|x| (-1..=1).map(move |z| (x, z)))
            .filter(|heading| *heading != (0, 0))
            .filter_map(|(x, z)| Direction::new(x, z))
            .chain([
                Direction::steer(127, 40).unwrap(),
                Direction::steer(-35, 127).unwrap(),
            ])
            .collect();
        for _ in 0..60 {
            let start = walkable_point(&mut rng, region, profile.half_extent_cm());
            for heading in &headings {
                let mut pose = MovePose {
                    position: start,
                    facing: Facing::North,
                };
                let (mut sign_x, mut sign_z) = (0, 0);
                for _ in 0..200 {
                    let next = step_movement(region, pose, profile, *heading);
                    let (dx, dz) = (
                        (next.position.x_cm - pose.position.x_cm).signum(),
                        (next.position.z_cm - pose.position.z_cm).signum(),
                    );
                    assert!(
                        dx == 0 || sign_x == 0 || dx == sign_x,
                        "{key} {start:?} {heading:?}"
                    );
                    assert!(
                        dz == 0 || sign_z == 0 || dz == sign_z,
                        "{key} {start:?} {heading:?}"
                    );
                    sign_x = if dx != 0 { dx } else { sign_x };
                    sign_z = if dz != 0 { dz } else { sign_z };
                    pose = next;
                }
            }
        }
    }
}

/// The pilot is deterministic: the same order gives the same steps.
#[test]
fn pilot_is_deterministic() {
    let catalog = catalog();
    let region = catalog.region("outer-forest").unwrap();
    let profile = profiles(&catalog)[1];
    let world = World { region, profile };
    let mut rng = SimulationRng::new(0x0026_0009);
    let start = walkable_point(&mut rng, region, profile.half_extent_cm());
    let goal = any_click(&mut rng, region);
    let animals = herd(&mut rng, region, goal, 5);
    let first = world.drive(start, 3_000, |_| goal, |_| animals.clone());
    let second = world.drive(start, 3_000, |_| goal, |_| animals.clone());
    assert_eq!(first.directions, second.directions);
}

#[test]
fn c005_hunting_grounds_are_reachable_from_the_arrival_pad() {
    let catalog = catalog();
    for region in catalog.regions() {
        let homes = region
            .territories()
            .iter()
            .map(|territory| territory.home_pad_key());
        let predator = (region.key() == "outer-forest").then_some("creature-home");
        for home in homes.chain(predator) {
            let goal = region.spawn_pad_position(home).unwrap();
            for profile in profiles(&catalog) {
                let world = World { region, profile };
                let route = world.drive(
                    region.default_spawn_position(),
                    2000,
                    |_| goal,
                    |_| Vec::new(),
                );
                assert_eq!(route.outcome, Outcome::Arrived, "{home}");
                assert_eq!(route.cut_steps, 0, "{home}");
            }
        }
    }
}
