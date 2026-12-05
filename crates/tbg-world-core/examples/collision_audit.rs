//! Read-only authoritative body-collision audit and CPU baseline harness.
//! Measures blocked stop distances, step quantization, pilot detour clearance,
//! client prediction divergence, and CPU latency without changing any simulation rules.

use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use serde::Serialize;
use tbg_world_core::content::{Catalog, DefinitionKind, RegionDefinition};
use tbg_world_core::navigation::{Body, NavGrid, Pilot, PilotRequest, PilotStep, arrive_cm};
use tbg_world_core::{
    BODY_MARGIN_CM, BodyCollider, CharacterId, CharacterRevision, ClientSeq, CollisionCategory,
    Direction, EntityHandle, Facing, MovePose, MoveProfile, Position, RegionActivation, RegionId,
    RegionRunId, Tick, WorldId, WorldState, step_movement, sweep_and_slide,
};

const TICKS_TO_STOP: usize = 80;

#[derive(Serialize)]
struct AuditReport {
    body_margin_cm: i32,
    pair_sweeps: Vec<PairSweepResult>,
    world_scenarios: WorldScenarios,
    benchmarks: Benchmarks,
}

#[derive(Serialize)]
struct PairSweepResult {
    pair: String,
    approach: String,
    a_radius_cm: i32,
    a_step_cm: i32,
    b_radius_cm: i32,
    theoretical_stop_cm: i32,
    min_stop_cm: i32,
    mean_stop_cm: f64,
    max_stop_cm: i32,
    quantization_slack_max_cm: i32,
}

/// A live `WorldState` head-on press: the mover never settles flush, because
/// `tangent_slide` deflects it sideways around the peer.
#[derive(Serialize)]
struct HeadOnPress {
    center_cm: i32,
    press_axis_gap_cm: i32,
    lateral_slide_cm: i32,
}

#[derive(Serialize)]
struct WorldScenarios {
    player_vs_player_head_on_press: Vec<HeadOnPress>,
    player_vs_farmer_world_stop_cm: i32,
    farmer_walks_through_idle_player: bool,
    /// Minimum center distance while chasing a live animal for 34 ticks. The animal
    /// moves and turns, so these are not stop distances.
    trex_front_chase_min_center_cm: i32,
    trex_flank_chase_min_center_cm: i32,
    irritator_front_chase_min_center_cm: i32,
    irritator_flank_chase_min_center_cm: i32,
    pilot_detour_min_center_cm: i64,
    pilot_detour_end_pos_cm: (i32, i32),
    /// Pilot asked to stop 10 cm from a toxodon box flank: where its center ended.
    pilot_side_goal_center_to_box_flank_cm: i64,
    /// Press-axis divergence between static-only prediction and the server after N ticks.
    prediction_overshoot_by_ticks_cm: Vec<(usize, i32)>,
}

#[derive(Serialize)]
struct LatencyStats {
    label: String,
    iterations: usize,
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
}

#[derive(Serialize)]
struct Benchmarks {
    sweep_and_slide_single_cell: Vec<LatencyStats>,
    world_step_active_characters: Vec<LatencyStats>,
    pilot_navigation: Vec<LatencyStats>,
}

fn world(catalog: &Catalog, seed: u64) -> WorldState {
    let activations: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .map(|def| {
            let region = catalog.region_id(def.key()).unwrap();
            RegionActivation {
                region,
                catalog_key: def.key(),
                run: RegionRunId::new(u128::from(10 + region.get())).unwrap(),
            }
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &activations, seed).unwrap()
}

fn dist_cm(a: Position, b: Position) -> f64 {
    let dx = f64::from(a.x_cm - b.x_cm);
    let dz = f64::from(a.z_cm - b.z_cm);
    dx.hypot(dz)
}

fn sweep_pair(
    region: &RegionDefinition,
    origin: Position,
    name: &str,
    approach: &str,
    a_r: i32,
    a_step: i32,
    b_r: i32,
    diagonal: bool,
    spine: Option<(Facing, i32, i32)>,
) -> PairSweepResult {
    let profile = MoveProfile::new(a_step, a_r).unwrap();
    let dir = if diagonal {
        Direction::new(1, 1).unwrap()
    } else {
        Direction::new(1, 0).unwrap()
    };
    let theoretical = a_r + b_r + BODY_MARGIN_CM;
    let mut stops = Vec::with_capacity(a_step as usize + 1);
    let b_pos = origin;
    for offset in 0..a_step {
        let start_dist = theoretical + 4 * a_step + offset;
        let mut pose = if diagonal {
            let d = (f64::from(start_dist) / std::f64::consts::SQRT_2).round() as i32;
            MovePose {
                position: Position::new(b_pos.x_cm - d, b_pos.z_cm - d),
                facing: Facing::NorthEast,
            }
        } else {
            MovePose {
                position: Position::new(b_pos.x_cm - start_dist, b_pos.z_cm),
                facing: Facing::East,
            }
        };
        let b_base = BodyCollider {
            center: b_pos,
            radius_cm: b_r,
            category: CollisionCategory::MountedPlayer,
        };
        for _ in 0..TICKS_TO_STOP {
            let b_eff = if let Some((facing, half_len, half_wid)) = spine {
                // Mirror RegionState::nearest_spine projection.
                let half = i64::from(half_len - half_wid);
                let (fx, fz): (i64, i64) = match facing {
                    Facing::North => (0, 1000),
                    Facing::East => (1000, 0),
                    _ => (0, 1000),
                };
                let dx = i64::from(pose.position.x_cm - b_pos.x_cm);
                let dz = i64::from(pose.position.z_cm - b_pos.z_cm);
                let along = ((dx * fx + dz * fz) / 1000).clamp(-half, half);
                BodyCollider {
                    center: Position::new(
                        b_pos.x_cm + (along * fx / 1000) as i32,
                        b_pos.z_cm + (along * fz / 1000) as i32,
                    ),
                    radius_cm: half_wid,
                    category: CollisionCategory::FarmCreature,
                }
            } else {
                b_base
            };
            let direct = step_movement(region, pose, profile, dir);
            let next = sweep_and_slide(
                region,
                pose,
                profile,
                dir,
                CollisionCategory::MountedPlayer,
                &[b_eff],
                false,
            );
            // Stop at the exact tick where the direct unobstructed step is refused by dynamic collision!
            if next.position != direct.position || next.position == pose.position {
                break;
            }
            pose = next;
        }
        stops.push(dist_cm(pose.position, b_pos).round() as i32);
    }
    let min_stop = *stops.iter().min().unwrap();
    let max_stop = *stops.iter().max().unwrap();
    let mean_stop = stops.iter().map(|&x| f64::from(x)).sum::<f64>() / stops.len() as f64;
    PairSweepResult {
        pair: name.to_owned(),
        approach: approach.to_owned(),
        a_radius_cm: a_r,
        a_step_cm: a_step,
        b_radius_cm: b_r,
        theoretical_stop_cm: theoretical,
        min_stop_cm: min_stop,
        mean_stop_cm: (mean_stop * 10.0).round() / 10.0,
        max_stop_cm: max_stop,
        quantization_slack_max_cm: max_stop - theoretical,
    }
}

fn find_open_spot(catalog: &Catalog, region_key: &str, radius: i32) -> (RegionId, Position) {
    let rid = catalog.region_id(region_key).unwrap();
    let def = catalog.region_by_id(rid).unwrap();
    let b = def.bounds();
    let mut z = b.min().z_cm + radius + 300;
    while z <= b.max().z_cm - radius - 300 {
        let mut x = b.min().x_cm + radius + 300;
        while x <= b.max().x_cm - radius - 300 {
            let p = Position::new(x, z);
            if def.is_walkable(p, radius)
                && def.passages().iter().all(|g| {
                    let t = g.trigger();
                    p.x_cm < t.min().x_cm - 250
                        || p.x_cm > t.max().x_cm + 250
                        || p.z_cm < t.min().z_cm - 250
                        || p.z_cm > t.max().z_cm + 250
                })
                && def
                    .arrival_positions()
                    .iter()
                    .all(|pad| (p.x_cm - pad.x_cm).abs() > 350 || (p.z_cm - pad.z_cm).abs() > 350)
                && def.stable().is_none_or(|s| !s.contains(p))
            {
                return (rid, p);
            }
            x += 100;
        }
        z += 100;
    }
    panic!("no open spot in {region_key} for radius {radius}");
}

fn measure_world_scenarios(catalog: &Catalog) -> WorldScenarios {
    // 1. Live WorldState player vs player across several initial X gaps (mounted raptor r=40, step=15).
    let (capital_id, open) = find_open_spot(catalog, "capital", 40);
    let mut pvp_stops = Vec::new();
    for extra in [0, 3, 7, 11, 14] {
        let mut w = world(catalog, 42);
        let a = w
            .spawn_character(
                capital_id,
                CharacterId::new(1).unwrap(),
                CharacterRevision::FIRST,
                Position::new(open.x_cm - 140 - extra, open.z_cm),
            )
            .unwrap();
        let b = w
            .spawn_character(
                capital_id,
                CharacterId::new(2).unwrap(),
                CharacterRevision::FIRST,
                open,
            )
            .unwrap();
        let la = w.attach_control(a).unwrap();
        let _lb = w.attach_control(b).unwrap();
        for t in 1..=20 {
            w.enqueue_movement(
                la,
                ClientSeq::new(t).unwrap(),
                Direction::new(1, 0).unwrap(),
            )
            .unwrap();
            w.step(capital_id, Tick::new(t)).unwrap();
        }
        let pa = w
            .region(capital_id)
            .unwrap()
            .entity_view(a)
            .unwrap()
            .pose
            .position;
        let pb = w
            .region(capital_id)
            .unwrap()
            .entity_view(b)
            .unwrap()
            .pose
            .position;
        pvp_stops.push(HeadOnPress {
            center_cm: dist_cm(pa, pb).round() as i32,
            press_axis_gap_cm: (pb.x_cm - pa.x_cm).abs(),
            lateral_slide_cm: (pa.z_cm - open.z_cm).abs(),
        });
    }

    // 2. Prediction vs server divergence over 1..6 ticks pressing against stationary peer.
    let mut pred_overshoots = Vec::new();
    for ticks in 1..=6usize {
        let mut w = world(catalog, 42);
        let start = Position::new(open.x_cm - 90, open.z_cm);
        let a = w
            .spawn_character(
                capital_id,
                CharacterId::new(1).unwrap(),
                CharacterRevision::FIRST,
                start,
            )
            .unwrap();
        let b = w
            .spawn_character(
                capital_id,
                CharacterId::new(2).unwrap(),
                CharacterRevision::FIRST,
                open,
            )
            .unwrap();
        let la = w.attach_control(a).unwrap();
        let _lb = w.attach_control(b).unwrap();
        let mut client_pose = MovePose {
            position: start,
            facing: Facing::East,
        };
        let cap_def = catalog.region_by_id(capital_id).unwrap();
        let profile = MoveProfile::new(
            catalog.mount().step_cm(),
            catalog.mount().footprint_half_extent_cm(),
        )
        .unwrap();
        for t in 1..=ticks {
            let dir = Direction::new(1, 0).unwrap();
            client_pose = step_movement(cap_def, client_pose, profile, dir);
            w.enqueue_movement(la, ClientSeq::new(t as u64).unwrap(), dir)
                .unwrap();
            w.step(capital_id, Tick::new(t as u64)).unwrap();
        }
        let server_pos = w
            .region(capital_id)
            .unwrap()
            .entity_view(a)
            .unwrap()
            .pose
            .position;
        pred_overshoots.push((ticks, (client_pose.position.x_cm - server_pos.x_cm).abs()));
    }

    // 3. Player vs Farmer NPC in capital + verify farmer passes straight through an idle player.
    let (player_vs_farmer_stop, farmer_walks_through) = {
        let mut w = world(catalog, 7);
        let cap_def = catalog.region_by_id(capital_id).unwrap();
        let probe = w
            .spawn_character(
                capital_id,
                CharacterId::new(1).unwrap(),
                CharacterRevision::FIRST,
                cap_def.default_spawn_position(),
            )
            .unwrap();
        let _lp = w.attach_control(probe).unwrap();
        let view = w
            .region(capital_id)
            .unwrap()
            .project_view(probe, &[], &[])
            .unwrap();
        let farmer = view
            .iter()
            .find(|r| r.content.kind == DefinitionKind::Farmer)
            .unwrap();
        let f_handle = farmer.handle;
        let f_pos = farmer.pose.position;
        drop(w);

        let mut w2 = world(catalog, 7);
        let cap_def = catalog.region_by_id(capital_id).unwrap();
        let offset_candidates = [(140, 0), (-140, 0), (0, 140), (0, -140)];
        let a_start = offset_candidates
            .iter()
            .map(|&(dx, dz)| Position::new(f_pos.x_cm + dx, f_pos.z_cm + dz))
            .find(|&p| cap_def.is_walkable(p, 45))
            .unwrap();
        let a = w2
            .spawn_character(
                capital_id,
                CharacterId::new(1).unwrap(),
                CharacterRevision::FIRST,
                a_start,
            )
            .unwrap();
        let la = w2.attach_control(a).unwrap();
        let mut min_stop_dist = i32::MAX;
        for t in 1..=25 {
            let pa = w2
                .region(capital_id)
                .unwrap()
                .entity_view(a)
                .unwrap()
                .pose
                .position;
            let pf = w2
                .region(capital_id)
                .unwrap()
                .entity_view(f_handle)
                .unwrap()
                .pose
                .position;
            w2.enqueue_movement(la, ClientSeq::new(t).unwrap(), Direction::toward(pa, pf))
                .unwrap();
            w2.step(capital_id, Tick::new(t)).unwrap();
            let pa2 = w2
                .region(capital_id)
                .unwrap()
                .entity_view(a)
                .unwrap()
                .pose
                .position;
            let pf2 = w2
                .region(capital_id)
                .unwrap()
                .entity_view(f_handle)
                .unwrap()
                .pose
                .position;
            min_stop_dist = min_stop_dist.min(dist_cm(pa2, pf2).round() as i32);
        }

        // Place an idle player directly near the farmer's path and tick 30s; farmer walks straight through.
        let mut w3 = world(catalog, 7);
        let b_pos = offset_candidates
            .iter()
            .map(|&(dx, dz)| Position::new(f_pos.x_cm + dx / 5, f_pos.z_cm + dz / 5))
            .find(|&p| cap_def.is_walkable(p, 45))
            .unwrap();
        let b = w3
            .spawn_character(
                capital_id,
                CharacterId::new(2).unwrap(),
                CharacterRevision::FIRST,
                b_pos,
            )
            .unwrap();
        let _lb = w3.attach_control(b).unwrap();
        let mut moved_through = false;
        for t in 1..=600 {
            w3.step(capital_id, Tick::new(t)).unwrap();
            let ft = w3
                .region(capital_id)
                .unwrap()
                .entity_view(f_handle)
                .unwrap()
                .pose
                .position;
            let pb = w3
                .region(capital_id)
                .unwrap()
                .entity_view(b)
                .unwrap()
                .pose
                .position;
            if dist_cm(ft, pb) < 55.0 {
                moved_through = true;
                break;
            }
        }
        (min_stop_dist, moved_through)
    };

    // 4. Player vs real fauna in outer-forest / river-basin / ancient-highlands + Pilot detour.
    let measure_species_stop = |region_key: &str,
                                species_key: &str,
                                from_side: bool|
     -> (i32, Option<(Position, i32, i32)>) {
        let rid = catalog.region_id(region_key).unwrap();
        let mut w = world(catalog, 99);
        // Step 1 tick so territories spawn their members.
        w.step(rid, Tick::new(1)).unwrap();
        let def = catalog.region_by_id(rid).unwrap();
        let spawn = def.default_spawn_position();
        let scout = w
            .spawn_character(
                rid,
                CharacterId::new(50).unwrap(),
                CharacterRevision::FIRST,
                spawn,
            )
            .unwrap();
        // Query entities across region by temporarily spawning observers near territories if needed.
        let mut found: Option<(Position, Facing, EntityHandle)> = None;
        for terr in def.territories() {
            if terr
                .residents()
                .iter()
                .any(|r| r.species_key() == species_key)
            {
                let pad = def.spawn_pad_position(terr.home_pad_key()).unwrap();
                let obs = w
                    .spawn_character(
                        rid,
                        CharacterId::new(51).unwrap(),
                        CharacterRevision::FIRST,
                        pad,
                    )
                    .unwrap();
                let rows = w.region(rid).unwrap().project_view(obs, &[], &[]).unwrap();
                for r in rows {
                    if r.content.key == species_key {
                        found = Some((r.pose.position, r.pose.facing, r.handle));
                        break;
                    }
                }
                w.despawn(obs).unwrap();
                if found.is_some() {
                    break;
                }
            }
        }
        w.despawn(scout).unwrap();
        let (target_pos, target_facing, target_handle) = found.expect(species_key);
        let candidates: [(i32, i32); 4] = if from_side {
            match target_facing {
                Facing::North | Facing::South => [(-450, 0), (450, 0), (-300, 0), (300, 0)],
                Facing::East | Facing::West => [(0, -450), (0, 450), (0, -300), (0, 300)],
                _ => [(-320, 320), (320, -320), (-220, 220), (220, -220)],
            }
        } else {
            match target_facing {
                Facing::North => [(0, 450), (0, -450), (0, 350), (0, -350)],
                Facing::South => [(0, -450), (0, 450), (0, -350), (0, 350)],
                Facing::East => [(450, 0), (-450, 0), (350, 0), (-350, 0)],
                Facing::West => [(-450, 0), (450, 0), (-350, 0), (350, 0)],
                _ => [(0, 450), (450, 0), (0, -450), (-450, 0)],
            }
        };
        let p_start = candidates
            .iter()
            .map(|&(dx, dz)| Position::new(target_pos.x_cm + dx, target_pos.z_cm + dz))
            .find(|&p| def.is_walkable(p, 45))
            .expect("walkable approach start");
        let p = w
            .spawn_character(
                rid,
                CharacterId::new(1).unwrap(),
                CharacterRevision::FIRST,
                p_start,
            )
            .unwrap();
        let lp = w.attach_control(p).unwrap();
        let mut min_center_dist = i32::MAX;
        for t in 2..=35 {
            let cur_p = w.region(rid).unwrap().entity_view(p).unwrap().pose.position;
            let cur_t = w
                .region(rid)
                .unwrap()
                .entity_view(target_handle)
                .unwrap()
                .pose
                .position;
            w.enqueue_movement(
                lp,
                ClientSeq::new(t).unwrap(),
                Direction::toward(cur_p, cur_t),
            )
            .unwrap();
            w.step(rid, Tick::new(t)).unwrap();
            let end_p = w.region(rid).unwrap().entity_view(p).unwrap().pose.position;
            let end_t = w
                .region(rid)
                .unwrap()
                .entity_view(target_handle)
                .unwrap()
                .pose
                .position;
            min_center_dist = min_center_dist.min(dist_cm(end_p, end_t).round() as i32);
        }
        (
            min_center_dist,
            Some((
                target_pos,
                catalog
                    .species(species_key)
                    .unwrap()
                    .1
                    .body_half_length_cm(),
                catalog.species(species_key).unwrap().1.body_half_width_cm(),
            )),
        )
    };

    let (trex_front, _) = measure_species_stop("ancient-highlands", "tyrannosaurus-rex", false);
    let (trex_flank, _) = measure_species_stop("ancient-highlands", "tyrannosaurus-rex", true);
    let (irr_front, _) = measure_species_stop("river-basin", "irritator", false);
    let (irr_flank, _) = measure_species_stop("river-basin", "irritator", true);

    // 5. Client Pilot walking past an authored toxodon body in outer-forest open space.
    let forest_id = catalog.region_id("outer-forest").unwrap();
    let forest_def = catalog.region_by_id(forest_id).unwrap();
    let (_, f_open) = find_open_spot(catalog, "outer-forest", 150);
    let profile = MoveProfile::new(
        catalog.mount().step_cm(),
        catalog.mount().footprint_half_extent_cm(),
    )
    .unwrap();
    let tox = catalog.species("toxodon").unwrap().1;
    let body_pos = Position::new(f_open.x_cm + 300, f_open.z_cm);
    let body = Body::new(
        body_pos,
        tox.body_half_length_cm(),
        tox.body_half_width_cm(),
        0,
    );
    let goal = Position::new(f_open.x_cm + 650, f_open.z_cm);
    let mut pilot = Pilot::default();
    let mut pose = MovePose {
        position: f_open,
        facing: Facing::East,
    };
    let mut min_center_cm = i64::MAX;
    for _ in 0..100 {
        let d = ((i64::from(pose.position.x_cm - body_pos.x_cm)).pow(2)
            + (i64::from(pose.position.z_cm - body_pos.z_cm)).pow(2))
        .isqrt();
        min_center_cm = min_center_cm.min(d);
        match pilot.step(&PilotRequest {
            region: forest_def,
            profile,
            from: pose.position,
            goal,
            bodies: &[body],
        }) {
            PilotStep::Steer(dir) => pose = step_movement(forest_def, pose, profile, dir),
            PilotStep::Arrived | PilotStep::Unreachable => break,
        }
    }

    // Pilot asked to walk to a goal right beside toxodon (touching inflated nav margin -> early stop).
    let mut pilot2 = Pilot::default();
    let side_goal = Position::new(body_pos.x_cm - tox.body_half_width_cm() - 10, body_pos.z_cm);
    let mut pose2 = MovePose {
        position: f_open,
        facing: Facing::East,
    };
    for _ in 0..100 {
        match pilot2.step(&PilotRequest {
            region: forest_def,
            profile,
            from: pose2.position,
            goal: side_goal,
            bodies: &[body],
        }) {
            PilotStep::Steer(dir) => pose2 = step_movement(forest_def, pose2, profile, dir),
            PilotStep::Arrived | PilotStep::Unreachable => break,
        }
    }
    let pilot_side_gap = ((i64::from(pose2.position.x_cm - body_pos.x_cm)).pow(2)
        + (i64::from(pose2.position.z_cm - body_pos.z_cm)).pow(2))
    .isqrt()
        - i64::from(tox.body_half_width_cm());

    WorldScenarios {
        player_vs_player_head_on_press: pvp_stops,
        player_vs_farmer_world_stop_cm: player_vs_farmer_stop,
        farmer_walks_through_idle_player: farmer_walks_through,
        trex_front_chase_min_center_cm: trex_front,
        trex_flank_chase_min_center_cm: trex_flank,
        irritator_front_chase_min_center_cm: irr_front,
        irritator_flank_chase_min_center_cm: irr_flank,
        pilot_detour_min_center_cm: min_center_cm,
        pilot_detour_end_pos_cm: (pose.position.x_cm, pose.position.z_cm),
        pilot_side_goal_center_to_box_flank_cm: pilot_side_gap,
        prediction_overshoot_by_ticks_cm: pred_overshoots,
    }
}

fn stats(label: &str, mut samples_us: Vec<f64>) -> LatencyStats {
    samples_us.sort_by(f64::total_cmp);
    let n = samples_us.len();
    let pct = |p: f64| samples_us[((n - 1) as f64 * p).round() as usize];
    LatencyStats {
        label: label.to_owned(),
        iterations: n,
        p50_us: (pct(0.50) * 100.0).round() / 100.0,
        p95_us: (pct(0.95) * 100.0).round() / 100.0,
        p99_us: (pct(0.99) * 100.0).round() / 100.0,
    }
}

fn run_benchmarks(catalog: &Catalog) -> Benchmarks {
    let forest_id = catalog.region_id("outer-forest").unwrap();
    let forest_def = catalog.region_by_id(forest_id).unwrap();
    let (_, f_open) = find_open_spot(catalog, "outer-forest", 150);

    // 1. sweep_and_slide against N bodies in the same spatial cell.
    let mut sweep_stats = Vec::new();
    let profile = MoveProfile::new(15, 40).unwrap();
    let dir = Direction::new(1, 0).unwrap();
    for n in [10usize, 50, 100, 200] {
        let bodies: Vec<BodyCollider> = (0..n)
            .map(|i| BodyCollider {
                center: Position::new(
                    f_open.x_cm + ((i % 20) as i32) * 140,
                    f_open.z_cm + ((i / 20) as i32) * 140,
                ),
                radius_cm: 40,
                category: CollisionCategory::MountedPlayer,
            })
            .collect();
        let pose = MovePose {
            position: f_open,
            facing: Facing::East,
        };
        let mut samples = Vec::with_capacity(500);
        for _ in 0..500 {
            let t0 = Instant::now();
            let mut acc = 0usize;
            for _ in 0..n {
                let p = sweep_and_slide(
                    forest_def,
                    pose,
                    profile,
                    dir,
                    CollisionCategory::MountedPlayer,
                    &bodies,
                    false,
                );
                acc ^= p.position.x_cm as usize;
            }
            std::hint::black_box(acc);
            samples.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        sweep_stats.push(stats(&format!("sweep_n{n}_all_entities_in_cell"), samples));
    }

    // 2. Full WorldState::step with active moving players in outer-forest (same cell vs spread).
    let mut world_stats = Vec::new();
    let bounds = forest_def.bounds();
    for (n, spread) in [(10usize, 180), (32, 180), (60, 180), (60, 450)] {
        let mut w = world(catalog, 123);
        let mut leases = Vec::with_capacity(n);
        let mut spots = Vec::with_capacity(n);
        let mut z = bounds.min().z_cm + 400;
        while z <= bounds.max().z_cm - 400 && spots.len() < n {
            let mut x = bounds.min().x_cm + 400;
            while x <= bounds.max().x_cm - 400 && spots.len() < n {
                let pos = Position::new(x, z);
                if forest_def.is_walkable(pos, 50)
                    && forest_def.passages().iter().all(|g| {
                        let t = g.trigger();
                        pos.x_cm < t.min().x_cm - 200
                            || pos.x_cm > t.max().x_cm + 200
                            || pos.z_cm < t.min().z_cm - 200
                            || pos.z_cm > t.max().z_cm + 200
                    })
                {
                    spots.push(pos);
                }
                x += spread;
            }
            z += spread;
        }
        assert_eq!(spots.len(), n, "need {n} walkable spots at spread {spread}");
        for (i, pos) in spots.into_iter().enumerate() {
            let h = w
                .spawn_character(
                    forest_id,
                    CharacterId::new((i + 1) as u64).unwrap(),
                    CharacterRevision::FIRST,
                    pos,
                )
                .unwrap();
            leases.push(w.attach_control(h).unwrap());
        }
        for t in 1..=20u64 {
            for &l in &leases {
                w.enqueue_movement(l, ClientSeq::new(t).unwrap(), Direction::new(1, 0).unwrap())
                    .unwrap();
            }
            w.step(forest_id, Tick::new(t)).unwrap();
        }
        let mut samples = Vec::with_capacity(200);
        for t in 21..=220u64 {
            let d = if t % 2 == 0 {
                Direction::new(1, 1).unwrap()
            } else {
                Direction::new(-1, -1).unwrap()
            };
            for &l in &leases {
                let _ = w.enqueue_movement(l, ClientSeq::new(t).unwrap(), d);
            }
            let t0 = Instant::now();
            w.step(forest_id, Tick::new(t)).unwrap();
            samples.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        let tag = if spread == 180 { "clustered" } else { "spread" };
        world_stats.push(stats(&format!("world_step_n{n}_{tag}"), samples));
    }

    // 3. Client NavGrid + Pilot::step latency.
    let mut pilot_stats = Vec::new();
    let (_, f_open) = find_open_spot(catalog, "outer-forest", 150);
    let wide = profile.half_extent_cm() + profile.step_cm();
    {
        let mut build_samples = Vec::with_capacity(20);
        for _ in 0..20 {
            let t0 = Instant::now();
            std::hint::black_box(NavGrid::build(forest_def, wide));
            build_samples.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        pilot_stats.push(stats("navgrid_build_outer_forest", build_samples));
    }
    for nbodies in [5usize, 20, 50] {
        let bodies: Vec<Body> = (0..nbodies)
            .map(|i| {
                Body::new(
                    Position::new(
                        f_open.x_cm + 300 + ((i % 5) as i32) * 260,
                        f_open.z_cm + ((i / 5) as i32 - 2) * 260,
                    ),
                    145,
                    60,
                    (i % 8) as u8,
                )
            })
            .collect();
        let goal = Position::new(f_open.x_cm + 1800, f_open.z_cm);
        let mut pilot = Pilot::default();
        // Warm NavGrid once.
        let _ = pilot.step(&PilotRequest {
            region: forest_def,
            profile,
            from: f_open,
            goal,
            bodies: &bodies,
        });
        let mut replan_samples = Vec::with_capacity(100);
        for k in 0..100 {
            pilot.reset();
            let shifted_goal = Position::new(goal.x_cm, goal.z_cm + (k % 7) * 10);
            let t0 = Instant::now();
            let step = pilot.step(&PilotRequest {
                region: forest_def,
                profile,
                from: f_open,
                goal: shifted_goal,
                bodies: &bodies,
            });
            std::hint::black_box(step);
            replan_samples.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        pilot_stats.push(stats(
            &format!("pilot_plan_bodies_{nbodies}"),
            replan_samples,
        ));

        let mut follow_samples = Vec::with_capacity(400);
        for k in 0..400 {
            let pos = Position::new(f_open.x_cm + (k % 10) * 15, f_open.z_cm);
            let t0 = Instant::now();
            let step = pilot.step(&PilotRequest {
                region: forest_def,
                profile,
                from: pos,
                goal,
                bodies: &bodies,
            });
            std::hint::black_box(step);
            follow_samples.push(t0.elapsed().as_secs_f64() * 1e6);
        }
        pilot_stats.push(stats(
            &format!("pilot_follow_tick_bodies_{nbodies}"),
            follow_samples,
        ));
    }

    let _ = arrive_cm(profile);
    Benchmarks {
        sweep_and_slide_single_cell: sweep_stats,
        world_step_active_characters: world_stats,
        pilot_navigation: pilot_stats,
    }
}

fn main() {
    let mut out_path: Option<PathBuf> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--out" {
            out_path = args.next().map(PathBuf::from);
        }
    }
    let catalog = Catalog::shipped().expect("shipped catalog");
    let mount = catalog.mount();
    let rider = mount.rider();
    let carno = mount.stable_mount("carnotaurus-forest").unwrap();
    let anky = mount.stable_mount("ankylosaurus-moss").unwrap();
    let r_alpha = &mount.evolution()[1];
    let forest_c = catalog.creature();
    let capy = catalog.species("capybara").unwrap().1;
    let capy_j = catalog.species("capybara-juvenile").unwrap().1;
    let tox = catalog.species("toxodon").unwrap().1;
    let irr = catalog.species("irritator").unwrap().1;
    let meg = catalog.species("megatherium").unwrap().1;
    let trex = catalog.species("tyrannosaurus-rex").unwrap().1;
    let bronto = catalog.species("ancestral-brontosaurus").unwrap().1;

    let (forest_id, open_pos) = find_open_spot(&catalog, "outer-forest", 600);
    let open_region = catalog.region_by_id(forest_id).unwrap();
    let sweep = |name, approach, ar, ast, br, diag, sp| {
        sweep_pair(open_region, open_pos, name, approach, ar, ast, br, diag, sp)
    };
    let pair_sweeps = vec![
        sweep(
            "on_foot_vs_on_foot",
            "ortho",
            rider.footprint_half_extent_cm(),
            rider.step_cm(),
            rider.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "on_foot_vs_on_foot",
            "diag",
            rider.footprint_half_extent_cm(),
            rider.step_cm(),
            rider.footprint_half_extent_cm(),
            true,
            None,
        ),
        sweep(
            "on_foot_vs_parked_raptor",
            "ortho",
            rider.footprint_half_extent_cm(),
            rider.step_cm(),
            mount.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_starter_vs_raptor_starter",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            mount.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_starter_vs_raptor_starter",
            "diag",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            mount.footprint_half_extent_cm(),
            true,
            None,
        ),
        sweep(
            "raptor_alpha_vs_raptor_alpha",
            "ortho",
            r_alpha.footprint_half_extent_cm(),
            mount.step_cm(),
            r_alpha.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "carnotaurus_vs_carnotaurus",
            "ortho",
            carno.footprint_half_extent_cm(),
            carno.step_cm(),
            carno.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "ankylosaurus_vs_ankylosaurus",
            "ortho",
            anky.footprint_half_extent_cm(),
            anky.step_cm(),
            anky.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_farmer_npc",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            25,
            false,
            None,
        ),
        sweep(
            "raptor_vs_capybara_juvenile",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            capy_j.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_capybara",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            capy.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_toxodon",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            tox.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_irritator_circular_fp",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            irr.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_megatherium_circular_fp",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            meg.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_forest_creature",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            forest_c.footprint_half_extent_cm(),
            false,
            None,
        ),
        sweep(
            "raptor_vs_trex_spine_front",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            trex.body_half_length_cm(),
            false,
            Some((
                Facing::East,
                trex.body_half_length_cm(),
                trex.body_half_width_cm(),
            )),
        ),
        sweep(
            "raptor_vs_trex_spine_flank",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            trex.body_half_width_cm(),
            false,
            Some((
                Facing::North,
                trex.body_half_length_cm(),
                trex.body_half_width_cm(),
            )),
        ),
        sweep(
            "raptor_vs_bronto_spine_front",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            bronto.body_half_length_cm(),
            false,
            Some((
                Facing::East,
                bronto.body_half_length_cm(),
                bronto.body_half_width_cm(),
            )),
        ),
        sweep(
            "raptor_vs_bronto_spine_flank",
            "ortho",
            mount.footprint_half_extent_cm(),
            mount.step_cm(),
            bronto.body_half_width_cm(),
            false,
            Some((
                Facing::North,
                bronto.body_half_length_cm(),
                bronto.body_half_width_cm(),
            )),
        ),
    ];

    let report = AuditReport {
        body_margin_cm: BODY_MARGIN_CM,
        pair_sweeps,
        world_scenarios: measure_world_scenarios(&catalog),
        benchmarks: run_benchmarks(&catalog),
    };
    let json = serde_json::to_string_pretty(&report).unwrap();
    if let Some(path) = out_path {
        fs::write(&path, &json).expect("write json");
        println!("Wrote {}", path.display());
    } else {
        println!("{json}");
    }
}
