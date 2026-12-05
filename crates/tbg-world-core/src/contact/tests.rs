//! Contact solver scenarios: mass, budgets, walls, directions and tunnelling (ADR-0044).

use super::*;
use crate::{Facing, Position};

const TUNING: SolverTuning = SolverTuning {
    cell_side_cm: 256,
    iterations: 3,
    skin_cm: 2,
    push_boost_max_permille: 3_000,
};

fn physics(mass_kg: u32, max_push: u16) -> BodyPhysics {
    BodyPhysics {
        mass_kg,
        mobility_permille: 1_000,
        resistance_permille: 200,
        friction_permille: 250,
        max_push_cm_per_tick: max_push,
    }
}

fn human(at: (i32, i32), to: (i32, i32)) -> ContactBody {
    ContactBody {
        start: Position::new(at.0, at.1),
        start_facing: Facing::North,
        proposed: Position::new(to.0, to.1),
        facing: Facing::North,
        shape: BodyShape::circle(20),
        extent_cm: 22,
        physics: physics(80, 4),
        ghost: false,
    }
}

fn raptor(at: (i32, i32), to: (i32, i32), facing: Facing) -> ContactBody {
    ContactBody {
        start: Position::new(at.0, at.1),
        start_facing: facing,
        proposed: Position::new(to.0, to.1),
        facing,
        shape: BodyShape::new(&[
            Capsule {
                radius_cm: 26,
                from_cm: -54,
                to_cm: 44,
            },
            Capsule {
                radius_cm: 12,
                from_cm: 44,
                to_cm: 128,
            },
        ])
        .unwrap(),
        extent_cm: 40,
        physics: physics(330, 6),
        ghost: false,
    }
}

fn open(_: Position, _: Position, _: i32) -> bool {
    true
}

fn solve(bodies: &[ContactBody]) -> Vec<Resolved> {
    ContactSolver::default()
        .solve(bodies, TUNING, open)
        .to_vec()
}

fn gap(bodies: &[ContactBody], out: &[Resolved], i: usize, j: usize) -> i64 {
    let placed = |k: usize| bodies[k].shape.placed(out[k].position, out[k].facing);
    separation(&placed(i), &placed(j)).gap_cm
}

/// Drive the bodies for `ticks`, each proposing `step` per tick.
fn run(mut bodies: Vec<ContactBody>, steps: &[(i32, i32)], ticks: usize) -> Vec<ContactBody> {
    let mut solver = ContactSolver::default();
    for _ in 0..ticks {
        for (body, step) in bodies.iter_mut().zip(steps) {
            body.proposed = Position::new(body.start.x_cm + step.0, body.start.z_cm + step.1);
        }
        let out = solver.solve(&bodies, TUNING, open).to_vec();
        for (body, resolved) in bodies.iter_mut().zip(out) {
            body.start = resolved.position;
            body.start_facing = resolved.facing;
            assert!(solver.stats().residual_cm <= 2, "{:?}", solver.stats());
        }
    }
    bodies
}

/// Like `run`, also returning the smallest gap between bodies 0 and 1 over every tick.
fn trace(
    mut bodies: Vec<ContactBody>,
    steps: &[(i32, i32)],
    ticks: usize,
) -> (Vec<ContactBody>, i64) {
    let mut closest = i64::MAX;
    for _ in 0..ticks {
        bodies = run(bodies, steps, 1);
        let out: Vec<Resolved> = bodies
            .iter()
            .map(|b| Resolved {
                position: b.start,
                facing: b.start_facing,
            })
            .collect();
        closest = closest.min(gap(&bodies, &out, 0, 1));
    }
    (bodies, closest)
}

#[test]
fn two_walkers_meeting_head_on_sidestep_each_other_without_passing_through() {
    let bodies = vec![human((0, 0), (0, 0)), human((0, 52), (0, 52))];
    let (after, closest) = trace(bodies, &[(0, 11), (0, -11)], 14);
    // They touch at their surfaces, never overlap beyond the residual, and slide past.
    assert!((-2..=2).contains(&closest), "{closest}");
    assert!(after[0].start.z_cm > after[1].start.z_cm, "{after:?}");
    // Equal masses: each steps to its own side, by the same amount.
    assert!(after[0].start.x_cm * after[1].start.x_cm < 0, "{after:?}");
    assert!(
        (after[0].start.x_cm + after[1].start.x_cm).abs() <= 2,
        "{after:?}"
    );
}

#[test]
fn a_walker_bumps_an_idle_human_aside_by_at_most_its_push_budget() {
    let bodies = vec![human((0, 0), (0, 0)), human((5, -45), (5, -34))];
    let after = run(bodies, &[(0, 0), (0, 11)], 10);
    // The idle body moved, but never more than 4 cm a tick.
    let moved =
        (i64::from(after[0].start.x_cm).pow(2) + i64::from(after[0].start.z_cm).pow(2)).isqrt();
    assert!((4..=40).contains(&moved), "{moved}");
    // The walker slid past on the side it was offset to and kept advancing.
    assert!(after[1].start.z_cm > -34, "{:?}", after[1].start);
}

#[test]
fn a_heavy_body_moves_a_light_one_much_more_than_it_recoils() {
    // An idle human 2 cm ahead of a raptor's head, which steps 15 cm north.
    let bodies = [
        raptor((0, 0), (0, 15), Facing::North),
        human((0, 162), (0, 162)),
    ];
    let out = solve(&bodies);
    let human_moved = out[1].position.z_cm - 162;
    let raptor_moved = out[0].position.z_cm;
    assert!(human_moved >= 10, "human {human_moved}");
    assert!(raptor_moved >= 10, "raptor {raptor_moved}");
    assert!(gap(&bodies, &out, 0, 1) >= 0);
}

#[test]
fn the_heavier_body_resists_more_and_pushes_the_lighter_one_further() {
    // ADR-0044 mass rule: equal shapes and tuning, only the mass differs. A walker steps
    // 12 cm into an idle body standing just beyond the skin.
    let ball = |at: (i32, i32), to: (i32, i32), mass_kg: u32| ContactBody {
        start: Position::new(at.0, at.1),
        start_facing: Facing::North,
        proposed: Position::new(to.0, to.1),
        facing: Facing::North,
        shape: BodyShape::circle(40),
        extent_cm: 42,
        physics: physics(mass_kg, 6),
        ghost: false,
    };
    let shove = |walker_kg: u32, idle_kg: u32| {
        let bodies = [
            ball((0, -84), (0, -72), walker_kg),
            ball((0, 0), (0, 0), idle_kg),
        ];
        let out = solve(&bodies);
        assert!(gap(&bodies, &out, 0, 1) >= 0);
        let idle = &out[1].position;
        let moved = (i64::from(idle.x_cm).pow(2) + i64::from(idle.z_cm).pow(2)).isqrt();
        (out[0].position.z_cm + 84, moved)
    };
    let (light_progress, heavy_moved) = shove(100, 1_000);
    let (heavy_progress, light_moved) = shove(1_000, 100);
    assert!(
        light_moved > heavy_moved,
        "pushed {light_moved} vs {heavy_moved}"
    );
    assert!(
        heavy_progress > light_progress,
        "advanced {heavy_progress} vs {light_progress}"
    );
}

#[test]
fn similar_masses_split_and_a_static_wall_is_never_crossed() {
    // A wall at z = 190 stops the human after 6 cm; the raptor must stop instead.
    let wall = |_: Position, to: Position, extent: i32| to.z_cm + extent <= 190;
    let bodies = [
        raptor((0, 0), (0, 15), Facing::North),
        human((0, 162), (0, 162)),
    ];
    let out = ContactSolver::default()
        .solve(&bodies, TUNING, wall)
        .to_vec();
    assert!(out[1].position.z_cm + 22 <= 190, "{:?}", out[1]);
    assert!(
        out[1].position.z_cm > 162,
        "it creeps up to the wall: {:?}",
        out[1]
    );
    assert!(
        out[0].position.z_cm < 15,
        "the raptor is held back: {:?}",
        out[0]
    );
    assert!(
        gap(&bodies, &out, 0, 1) >= -2,
        "{}",
        gap(&bodies, &out, 0, 1)
    );
}

#[test]
fn lateral_rear_and_diagonal_contacts_follow_the_trunk_not_a_circle() {
    // Each walker heads straight for the anchored raptor: it meets the capsules' surface
    // (a footprint circle would hold it farther off), never sinks in, then slides along.
    let cases = [
        (Facing::North, (120, 0), (-11, 0)), // flank: meets it ~46 cm from the axis
        (Facing::North, (0, -150), (0, 11)), // rear: ~80 cm behind
        (Facing::NorthEast, (200, 200), (-8, -8)), // diagonal: the head's tip
    ];
    for (facing, at, step) in cases {
        let mut bodies = vec![raptor((0, 0), (0, 0), facing), human(at, at)];
        bodies[0].physics.mobility_permille = 0;
        let (after, closest) = trace(bodies, &[(0, 0), step], 30);
        // Diagonal pushes round to whole centimetres per axis, so they settle a little wider.
        assert!(
            (-2..=5).contains(&closest),
            "{facing:?} {closest} {:?}",
            after[1].start
        );
        assert_eq!(after[0].start, Position::new(0, 0), "{facing:?}: anchored");
    }
}

#[test]
fn bodies_pinned_between_pushers_never_exceed_their_tick_budget() {
    let bodies = [
        human((-41, 0), (-30, 0)),
        human((0, 0), (0, 0)),
        human((41, 0), (30, 0)),
    ];
    let out = solve(&bodies);
    // The middle body is pressed from both sides; its push budget bounds the total.
    assert!(out[1].position.x_cm.abs() <= 4);
    assert!(gap(&bodies, &out, 0, 1) >= -2 && gap(&bodies, &out, 1, 2) >= -2);
}

#[test]
fn coincident_centres_separate_deterministically() {
    let bodies = [human((10, 10), (10, 10)), human((10, 10), (10, 10))];
    let first = solve(&bodies);
    assert_eq!(first, solve(&bodies));
    assert_ne!(first[0].position, first[1].position);
    assert!(first[0].position.x_cm > first[1].position.x_cm);
}

#[test]
fn a_fast_charge_cannot_tunnel_through_a_small_body() {
    let mut charger = human((0, 0), (0, 120));
    charger.shape = BodyShape::circle(18);
    let mut small = human((0, 60), (0, 60));
    small.shape = BodyShape::circle(14);
    small.physics = physics(18, 6);
    let bodies = [charger, small];
    let out = solve(&bodies);
    // The charger stays south of the small body's centre.
    assert!(out[0].position.z_cm < out[1].position.z_cm, "{out:?}");
    assert!(gap(&bodies, &out, 0, 1) >= -2);
}

#[test]
fn a_ghost_passes_through_and_an_immovable_body_never_moves() {
    let mut ghost = human((0, 0), (0, 11));
    ghost.ghost = true;
    assert_eq!(
        solve(&[ghost, human((0, 30), (0, 30))])[0].position.z_cm,
        11
    );
    let mut post = human((0, 41), (0, 41));
    post.physics.mobility_permille = 0;
    let out = solve(&[human((0, 0), (0, 11)), post]);
    assert_eq!(out[1].position, Position::new(0, 41));
    assert!(out[0].position.z_cm <= 1);
}

#[test]
fn a_turn_that_would_deepen_an_overlap_is_undone() {
    // A raptor boxed in by two immovable posts tries to swing its head into one.
    let mut posts = [human((80, 60), (80, 60)), human((-80, 60), (-80, 60))];
    for post in &mut posts {
        post.physics.mobility_permille = 0;
    }
    let mut turning = raptor((0, 0), (0, 0), Facing::North);
    turning.facing = Facing::NorthEast;
    let out = solve(&[turning, posts[0], posts[1]]);
    assert_eq!(out[0].facing, Facing::North);
    assert_eq!(out[0].position, Position::new(0, 0));
}

#[test]
fn the_same_tick_resolves_identically_every_time() {
    let bodies = [
        raptor((0, 0), (0, 15), Facing::North),
        human((10, 160), (10, 160)),
        human((40, 150), (30, 150)),
        human((-35, 140), (-35, 151)),
    ];
    let mut solver = ContactSolver::default();
    let first = solver.solve(&bodies, TUNING, open).to_vec();
    for _ in 0..3 {
        assert_eq!(solver.solve(&bodies, TUNING, open), first.as_slice());
    }
}
