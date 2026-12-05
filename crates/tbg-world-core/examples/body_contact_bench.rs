//! ADR-0044 benchmark: the contact grid against the 32 m AOI index and an all-pairs
//! scan (same pairs, different cost), the solver on crowds, and full region steps with
//! Dynamic Body Contact against the MOTION08 legacy path. Run:
//!
//! cargo run --release -p tbg-world-core --example body_contact_bench -- --out FILE

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use tbg_world_core::contact::{BodyPhysics, Bounds, ContactBody, ContactGrid, ContactSolver};
use tbg_world_core::content::{Catalog, ContentFile};
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, Direction, Facing, Position, RegionActivation,
    RegionRunId, Tick, WorldId, WorldState,
};

const AOI_CELL_CM: i64 = 3_200;

#[derive(serde::Serialize)]
struct Latency {
    label: String,
    p50_us: f64,
    p99_us: f64,
    max_us: f64,
}

#[derive(serde::Serialize)]
struct BroadPhase {
    bodies: usize,
    layout: &'static str,
    method: String,
    latency: Latency,
    occupied_cells: u32,
    candidate_pairs: u64,
    duplicate_pairs: u32,
    pairs: usize,
}

#[derive(serde::Serialize)]
struct Solver {
    bodies: usize,
    latency: Latency,
    contacts: u32,
    iterations: u32,
    residual_cm: u32,
}

#[derive(serde::Serialize)]
struct WorldStep {
    mode: &'static str,
    movers: usize,
    layout: &'static str,
    latency: Latency,
    contacts_last_tick: u32,
    pairs_last_tick: u32,
}

#[derive(serde::Serialize)]
struct Report {
    broad_phase: Vec<BroadPhase>,
    solver: Vec<Solver>,
    world_step: Vec<WorldStep>,
}

fn latency(label: String, mut samples: Vec<f64>) -> Latency {
    samples.sort_by(f64::total_cmp);
    let at = |share: f64| samples[((samples.len() - 1) as f64 * share) as usize];
    Latency {
        label,
        p50_us: at(0.5),
        p99_us: at(0.99),
        max_us: *samples.last().unwrap(),
    }
}

fn load(skip_physics: bool) -> Catalog {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root.join("catalog.json")).unwrap()).unwrap();
    if skip_physics {
        manifest["entries"]
            .as_array_mut()
            .unwrap()
            .retain(|entry| entry["kind"] != "physics");
    }
    let manifest = serde_json::to_vec(&manifest).unwrap();
    let paths = Catalog::all_definition_paths(&manifest).unwrap();
    let bytes: Vec<_> = paths
        .iter()
        .map(|path| std::fs::read(root.join(path)).unwrap())
        .collect();
    let files: Vec<_> = paths
        .iter()
        .zip(&bytes)
        .map(|(path, bytes)| ContentFile { path, bytes })
        .collect();
    Catalog::load(&manifest, &files).unwrap()
}

/// A deterministic crowd: humans, raptors and a few large animals with tick moves.
fn crowd(catalog: &Catalog, count: usize, span_cm: i32, seed: u64) -> Vec<ContactBody> {
    let physics = catalog.physics().unwrap();
    let keys = [
        "rider",
        "rider",
        "starter-mount",
        "rider",
        "capybara",
        "toxodon",
    ];
    let mut state = seed;
    let mut next = |below: i32| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        ((state >> 33) % below.max(1) as u64) as i32
    };
    (0..count)
        .map(|index| {
            let profile = physics.profile(keys[index % keys.len()]).unwrap();
            let start = Position::new(next(span_cm), next(span_cm));
            let facing = [Facing::North, Facing::East, Facing::SouthWest][index % 3];
            let step = (next(31) - 15, next(31) - 15);
            ContactBody {
                start,
                start_facing: facing,
                proposed: Position::new(start.x_cm + step.0, start.z_cm + step.1),
                facing,
                shape: profile.body,
                extent_cm: 40,
                physics: BodyPhysics {
                    mass_kg: profile.mass_kg,
                    mobility_permille: profile.mobility_permille,
                    resistance_permille: profile.resistance_permille,
                    friction_permille: profile.friction_permille,
                    max_push_cm_per_tick: profile.max_push_cm_per_tick,
                },
                ghost: false,
            }
        })
        .collect()
}

fn swept(body: &ContactBody) -> Bounds {
    body.shape
        .placed(body.start, body.start_facing)
        .bounds()
        .union(body.shape.placed(body.proposed, body.facing).bounds())
        .grown(20)
}

/// The existing approach: every body asks the 32 m index for neighbours within its reach.
fn aoi_index_pairs(bounds: &[Bounds], reach: i64) -> (Vec<(u16, u16)>, u64, u32) {
    let cell = |v: i64| v.div_euclid(AOI_CELL_CM);
    let mut index: BTreeMap<(i64, i64), BTreeSet<u16>> = BTreeMap::new();
    for (body, area) in bounds.iter().enumerate() {
        let centre = ((area.min_x + area.max_x) / 2, (area.min_z + area.max_z) / 2);
        index
            .entry((cell(centre.0), cell(centre.1)))
            .or_default()
            .insert(body as u16);
    }
    let mut pairs = Vec::new();
    let mut candidates = 0;
    for (body, area) in bounds.iter().enumerate() {
        let centre = ((area.min_x + area.max_x) / 2, (area.min_z + area.max_z) / 2);
        for x in cell(centre.0 - reach)..=cell(centre.0 + reach) {
            for z in cell(centre.1 - reach)..=cell(centre.1 + reach) {
                for &other in index.get(&(x, z)).into_iter().flatten() {
                    if usize::from(other) <= body {
                        continue;
                    }
                    candidates += 1;
                    if area.overlaps(bounds[usize::from(other)]) {
                        pairs.push((body as u16, other));
                    }
                }
            }
        }
    }
    pairs.sort_unstable();
    (pairs, candidates, index.len() as u32)
}

fn all_pairs(bounds: &[Bounds]) -> (Vec<(u16, u16)>, u64) {
    let mut pairs = Vec::new();
    let mut candidates = 0;
    for i in 0..bounds.len() {
        for j in i + 1..bounds.len() {
            candidates += 1;
            if bounds[i].overlaps(bounds[j]) {
                pairs.push((i as u16, j as u16));
            }
        }
    }
    (pairs, candidates)
}

fn timed<T>(runs: usize, mut work: impl FnMut() -> T) -> (Vec<f64>, T) {
    let mut samples = Vec::with_capacity(runs);
    let mut last = None;
    for _ in 0..runs {
        let start = Instant::now();
        last = Some(std::hint::black_box(work()));
        samples.push(start.elapsed().as_secs_f64() * 1e6);
    }
    (samples, last.unwrap())
}

fn broad_phase(catalog: &Catalog) -> Vec<BroadPhase> {
    let mut rows = Vec::new();
    for (count, layout, span) in [
        (64, "clustered", 2_000),
        (128, "clustered", 2_400),
        (128, "spread", 20_000),
    ] {
        let bodies = crowd(catalog, count, span, 7);
        let bounds: Vec<Bounds> = bodies.iter().map(swept).collect();
        let reach = bodies
            .iter()
            .map(|b| i64::from(b.shape.reach_cm()) * 2 + 100)
            .max()
            .unwrap();
        let (samples, (reference, candidates)) = timed(400, || all_pairs(&bounds));
        rows.push(BroadPhase {
            bodies: count,
            layout,
            method: "all_pairs".into(),
            latency: latency(format!("all_pairs_{count}_{layout}"), samples),
            occupied_cells: 0,
            candidate_pairs: candidates,
            duplicate_pairs: 0,
            pairs: reference.len(),
        });
        let (samples, (pairs, candidates, cells)) = timed(400, || aoi_index_pairs(&bounds, reach));
        assert_eq!(pairs, reference, "the 32 m index finds every pair");
        rows.push(BroadPhase {
            bodies: count,
            layout,
            method: "aoi_index_32m".into(),
            latency: latency(format!("aoi_32m_{count}_{layout}"), samples),
            occupied_cells: cells,
            candidate_pairs: candidates,
            duplicate_pairs: 0,
            pairs: pairs.len(),
        });
        for cell in [200, 256, 400] {
            let mut grid = ContactGrid::default();
            let (samples, ()) = timed(400, || grid.build(&bounds, cell));
            assert_eq!(grid.pairs(), reference.as_slice(), "the grid loses no pair");
            let stats = grid.stats();
            rows.push(BroadPhase {
                bodies: count,
                layout,
                method: format!("contact_grid_{cell}cm"),
                latency: latency(format!("grid_{cell}_{count}_{layout}"), samples),
                occupied_cells: stats.occupied_cells,
                candidate_pairs: u64::from(stats.candidate_pairs),
                duplicate_pairs: stats.duplicate_pairs,
                pairs: grid.pairs().len(),
            });
        }
    }
    rows
}

fn solver(catalog: &Catalog) -> Vec<Solver> {
    let tuning = catalog.physics().unwrap().contact().solver();
    [16, 64, 128]
        .into_iter()
        .map(|count| {
            let bodies = crowd(catalog, count, 300 * (count as i32).isqrt(), 11);
            let mut solver = ContactSolver::default();
            let (samples, ()) = timed(400, || {
                solver.solve(&bodies, tuning, |_, _, _| true);
            });
            let stats = solver.stats();
            Solver {
                bodies: count,
                latency: latency(format!("solve_{count}"), samples),
                contacts: stats.contacts,
                iterations: stats.iterations,
                residual_cm: stats.residual_cm,
            }
        })
        .collect()
}

fn world(catalog: &Catalog) -> WorldState {
    let activations: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .map(|definition| {
            let region = catalog.region_id(definition.key()).unwrap();
            RegionActivation {
                region,
                catalog_key: definition.key(),
                run: RegionRunId::new(u128::from(region.get())).unwrap(),
            }
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &activations, 123).unwrap()
}

fn world_steps(catalog: &Catalog, mode: &'static str) -> Vec<WorldStep> {
    let forest = catalog.region_id("outer-forest").unwrap();
    let definition = catalog.region_by_id(forest).unwrap();
    let bounds = definition.bounds();
    let mut rows = Vec::new();
    for (movers, spread, layout) in [
        (10, 180, "clustered"),
        (60, 180, "clustered"),
        (60, 450, "spread"),
    ] {
        let mut w = world(catalog);
        let mut spots = Vec::new();
        let mut z = bounds.min().z_cm + 400;
        while z <= bounds.max().z_cm - 400 && spots.len() < movers {
            let mut x = bounds.min().x_cm + 400;
            while x <= bounds.max().x_cm - 400 && spots.len() < movers {
                let at = Position::new(x, z);
                let clear = definition.passages().iter().all(|passage| {
                    let t = passage.trigger();
                    at.x_cm < t.min().x_cm - 200
                        || at.x_cm > t.max().x_cm + 200
                        || at.z_cm < t.min().z_cm - 200
                        || at.z_cm > t.max().z_cm + 200
                });
                if definition.is_walkable(at, 50) && clear {
                    spots.push(at);
                }
                x += spread;
            }
            z += spread;
        }
        let leases: Vec<_> = spots
            .iter()
            .enumerate()
            .map(|(i, &at)| {
                let handle = w
                    .spawn_character(
                        forest,
                        CharacterId::new(i as u64 + 1).unwrap(),
                        CharacterRevision::FIRST,
                        at,
                    )
                    .unwrap();
                w.attach_control(handle).unwrap()
            })
            .collect();
        let mut samples = Vec::new();
        for t in 1..=220u64 {
            let direction = if t % 40 < 20 {
                Direction::new(1, 1).unwrap()
            } else {
                Direction::new(-1, -1).unwrap()
            };
            // Every mover steers every tick, swinging back and forth through the crowd.
            for &lease in &leases {
                let _ = w.enqueue_movement(lease, ClientSeq::new(t).unwrap(), direction);
            }
            let start = Instant::now();
            w.step(forest, Tick::new(t)).unwrap();
            if t > 20 {
                samples.push(start.elapsed().as_secs_f64() * 1e6);
            }
        }
        let stats = w.region(forest).unwrap().contact_stats();
        rows.push(WorldStep {
            mode,
            movers: leases.len(),
            layout,
            latency: latency(format!("world_{mode}_{movers}_{layout}"), samples),
            contacts_last_tick: stats.contacts,
            pairs_last_tick: stats.grid.pairs,
        });
    }
    rows
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .iter()
        .position(|arg| arg == "--out")
        .and_then(|index| args.get(index + 1));
    let dynamic = load(false);
    let legacy = load(true);
    let report = Report {
        broad_phase: broad_phase(&dynamic),
        solver: solver(&dynamic),
        world_step: world_steps(&legacy, "legacy_motion08")
            .into_iter()
            .chain(world_steps(&dynamic, "dynamic_contact"))
            .collect(),
    };
    let json = serde_json::to_string_pretty(&report).unwrap();
    match out {
        Some(path) => std::fs::write(path, json + "\n").unwrap(),
        None => println!("{json}"),
    }
}
