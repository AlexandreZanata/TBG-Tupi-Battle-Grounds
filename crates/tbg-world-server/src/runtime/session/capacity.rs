//! Measure the owner's per-tick cost for full regions: step, AOI projection and snapshot encoding,
//! and the bytes of full and delta snapshots (ADR-0048), each delta decoded back to its view.
//!
//! Run on demand only, in release:
//! `cargo test --release -p tbg-world-server --lib capacity -- --ignored --nocapture`.

#[path = "../../../../tbg-world-core/tests/support/regions.rs"]
mod regions;

use super::*;
use std::path::Path;
use std::time::{Duration, Instant as StdInstant, SystemTime};
use tbg_world_core::RegionState;
use tbg_world_core::{
    CharacterId, CharacterRevision, ClientSeq, Direction, MAX_CHARACTERS_PER_REGION, Position,
    RegionId, WorldState, content::Catalog,
};
use tbg_world_protocol::{
    EntityRow, ServerDecoder, ServerMsg, Snapshot, SnapshotEncoder, encode_server,
};

const TICKS: u64 = 600;
const WARMUP_TICKS: u64 = 40;
const TURN_EVERY: u64 = 40;
const SPACING_CM: i32 = 200;
const HALF_EXTENT_CM: i32 = 100;

struct Player {
    lease: tbg_world_core::ControlLease,
    state: SessionState,
    session: Session,
    seq: u64,
    heading: (i8, i8),
    /// ADR-0048: one connection's two ends.
    encoder: SnapshotEncoder,
    decoder: ServerDecoder,
    encoder_view: u64,
}

#[derive(Default)]
struct Samples(Vec<Duration>);

impl Samples {
    fn percentile(&self, p: f64) -> Duration {
        let mut sorted = self.0.clone();
        sorted.sort();
        let index = ((sorted.len() as f64 - 1.0) * p).round() as usize;
        sorted.get(index).copied().unwrap_or_default()
    }

    fn line(&self, name: &str) -> String {
        format!(
            "{name:>10}: p50 {:>7.3} ms  p95 {:>7.3} ms  p99 {:>7.3} ms  max {:>7.3} ms",
            ms(self.percentile(0.50)),
            ms(self.percentile(0.95)),
            ms(self.percentile(0.99)),
            ms(self.percentile(1.0)),
        )
    }
}

fn ms(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000.0
}

/// Deterministic xorshift so every run walks the same routes.
fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn heading(seed: &mut u64) -> (i8, i8) {
    const ALL: [(i8, i8); 8] = [
        (1, 0),
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 1),
        (-1, -1),
        (1, -1),
        (-1, 1),
    ];
    ALL[(next(seed) % 8) as usize]
}

/// Walkable spawn places on a square spiral, `ring_cm` apart, around the region spawn.
fn places(catalog: &Catalog, key: &str, ring_cm: i32) -> Vec<Position> {
    let region = catalog.region(key).unwrap();
    let center = region.default_spawn_position();
    let mut found = Vec::new();
    for radius in 0..200_i32 {
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                if dx.abs().max(dz.abs()) != radius {
                    continue;
                }
                let place = Position::new(center.x_cm + dx * ring_cm, center.z_cm + dz * ring_cm);
                if region.is_walkable(place, HALF_EXTENT_CM) {
                    found.push(place);
                }
                if found.len() == MAX_CHARACTERS_PER_REGION {
                    return found;
                }
            }
        }
    }
    found
}

fn populate(catalog: &Catalog, world: &mut WorldState, ring_cm: i32) -> Vec<Player> {
    let gate = Arc::new(AdmissionGate::default());
    let mut players = Vec::new();
    let mut ordinal = 1;
    for definition in catalog.ordered_regions() {
        let region: RegionId = catalog.region_id(definition.key()).unwrap();
        for place in places(catalog, definition.key(), ring_cm) {
            let Ok(entity) = world.spawn_character(
                region,
                CharacterId::new(ordinal).unwrap(),
                CharacterRevision::FIRST,
                place,
            ) else {
                continue;
            };
            ordinal += 1;
            let lease = world.attach_control(entity).unwrap();
            let (sender, _receiver) = mpsc::channel(MAX_PENDING);
            let now = Instant::now();
            let ttl = Duration::from_secs(3_600);
            let expiry = CredentialExpiry {
                wall: SystemTime::now() + ttl,
                monotonic: now + ttl,
            };
            let (state, session) = SessionState::open(
                lease,
                crate::persistence::Wallet {
                    balance: 0,
                    revision: 1,
                },
                expiry,
                tbg_world_core::Tick::ZERO,
                Arc::clone(&gate),
                sender,
            );
            players.push(Player {
                lease,
                state,
                session,
                seq: 0,
                heading: (1, 0),
                encoder: SnapshotEncoder::default(),
                decoder: ServerDecoder::default(),
                encoder_view: 0,
            });
        }
    }
    players
}

fn run(layout: &str, ring_cm: i32, shared_pass: bool) -> Vec<u64> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let catalog = crate::load_catalog(&root).unwrap();
    let mut world = regions::world(&catalog, 1, 0);
    let mut players = populate(&catalog, &mut world, ring_cm);
    let regions: Vec<RegionId> = catalog
        .ordered_regions()
        .iter()
        .map(|definition| catalog.region_id(definition.key()).unwrap())
        .collect();
    let appearances = std::collections::BTreeMap::new();
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let (mut step, mut project, mut owner, mut encode, mut total) = (
        Samples::default(),
        Samples::default(),
        Samples::default(),
        Samples::default(),
        Samples::default(),
    );
    let (mut bytes, mut frames, mut rows_max, mut bytes_max) = (0_usize, 0_usize, 0, 0);
    let (mut delta_bytes, mut delta_max) = (0_usize, 0);
    let mut delta_encode = Samples::default();
    let mut digests = Vec::new();
    for tick in 1..=TICKS {
        let started = StdInstant::now();
        for player in &mut players {
            if tick % TURN_EVERY == 1 {
                player.heading = heading(&mut seed);
            }
            player.seq += 1;
            let direction = Direction::new(player.heading.0, player.heading.1).unwrap();
            let _ = world.enqueue_movement(
                player.lease,
                ClientSeq::new(player.seq).unwrap(),
                direction,
            );
        }
        for &region in &regions {
            let next_tick = world.region(region).unwrap().tick().checked_next().unwrap();
            world.step(region, next_tick).unwrap();
        }
        let stepped = StdInstant::now();
        let mut pass = ProjectionPass::default();
        let now = Instant::now();
        for player in &mut players {
            let region = world.region(player.lease.entity().region).unwrap();
            let projection = if shared_pass {
                player
                    .state
                    .publish(region, &catalog, &appearances, &mut pass)
            } else {
                player
                    .state
                    .publish_reference(region, &catalog, &appearances)
            };
            // As the owner does: each published view also refreshes the private stable ledger.
            if matches!(projection, Projection::Published(_)) {
                player.state.publish_stable(region, &catalog, now);
            }
        }
        let projected = StdInstant::now();
        for player in &mut players {
            if !player.session.snapshots.has_changed().unwrap_or(false) {
                continue;
            }
            let Some(view) = player.session.snapshots.borrow_and_update().clone() else {
                continue;
            };
            let frame = encode_server(&ServerMsg::Snapshot((*view).clone())).unwrap();
            digests.push(digest(&frame));
            bytes += frame.len();
            frames += 1;
            bytes_max = bytes_max.max(frame.len());
            rows_max = rows_max.max(view.rows.len());
        }
        let encoded = StdInstant::now();
        for player in &mut players {
            let Some(view) = player.session.snapshots.borrow().clone() else {
                continue;
            };
            if player.encoder_view == view.view_seq {
                continue;
            }
            player.encoder_view = view.view_seq;
            let started = StdInstant::now();
            let frame = player.encoder.encode(Arc::clone(&view)).unwrap();
            delta_encode.0.push(started.elapsed());
            assert_eq!(
                player.decoder.decode(&frame).unwrap(),
                ServerMsg::Snapshot((*view).clone()),
                "a delta must decode to exactly its view"
            );
            delta_bytes += frame.len();
            delta_max = delta_max.max(frame.len());
        }
        if tick > WARMUP_TICKS {
            step.0.push(stepped - started);
            project.0.push(projected - stepped);
            owner.0.push(projected - started);
            encode.0.push(encoded - projected);
            total.0.push(encoded - started);
        }
    }
    let seconds = TICKS as f64 / tbg_world_core::TICKS_PER_SECOND as f64;
    println!(
        "\n[{layout}, {}] {} players in {} regions, {} ticks",
        if shared_pass {
            "shared pass"
        } else {
            "reference"
        },
        players.len(),
        regions.len(),
        TICKS
    );
    for (name, samples) in [
        ("step", &step),
        ("project", &project),
        // Encoding runs on each connection's task; the owner thread pays step and projection.
        ("owner", &owner),
        ("encode", &encode),
        ("tick", &total),
    ] {
        println!("{}", samples.line(name));
    }
    println!(
        "  snapshots: avg {} B, max {} B, max rows {}, downstream {:.1} KiB/s per client",
        bytes / frames.max(1),
        bytes_max,
        rows_max,
        bytes as f64 / players.len() as f64 / seconds / 1024.0,
    );
    println!(
        "  delta:     avg {} B, max {} B, downstream {:.1} KiB/s per client, {:.1} % of full; \
         all {frames} views decoded exactly",
        delta_bytes / frames.max(1),
        delta_max,
        delta_bytes as f64 / players.len() as f64 / seconds / 1024.0,
        100.0 * delta_bytes as f64 / bytes.max(1) as f64,
    );
    println!("{}", delta_encode.line("delta enc"));
    digests
}

/// FNV-1a; enough to show two runs encoded the same bytes.
fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

#[test]
#[ignore = "capacity measurement; run on demand in release"]
fn owner_tick_cost_with_every_region_full() {
    for (layout, ring) in [("crowded", SPACING_CM), ("spread", SPACING_CM * 8)] {
        let reference = run(layout, ring, false);
        let shared = run(layout, ring, true);
        assert_eq!(reference.len(), shared.len());
        assert!(
            reference == shared,
            "{layout}: the shared pass changed the encoded views"
        );
        println!("  {layout}: {} encoded views identical", reference.len());
    }
}

impl SessionState {
    /// The pre-sharing projection, kept here as the byte-for-byte reference.
    fn publish_reference(
        &mut self,
        region: &RegionState,
        catalog: &Catalog,
        appearances: &std::collections::BTreeMap<tbg_world_core::EntityHandle, Look>,
    ) -> Projection {
        let tick = region.tick().get();
        if !self.force_view && !tick.is_multiple_of(2) {
            return Projection::Idle;
        }
        let recipient = self.lease.entity();
        let Ok(view) = region.project_view(
            recipient,
            &self.previous,
            region.effective_threats(recipient),
        ) else {
            return Projection::Failed;
        };
        let Some(view_seq) = self.view_seq.checked_add(1) else {
            return Projection::Failed;
        };
        let index = |handle| {
            view.iter()
                .position(|e| e.handle == handle)
                .map_or(0, |i| (i + 1) as u8)
        };
        let rows = view
            .iter()
            .map(|entity| {
                Some(EntityRow {
                    entity_id: entity.handle.id.get(),
                    entity_generation: entity.handle.generation.get(),
                    content_ref: catalog.content_ref(entity.content)?,
                    x_cm: entity.pose.position.x_cm,
                    z_cm: entity.pose.position.z_cm,
                    facing: entity.pose.facing as u8,
                    hp: entity.hp,
                    max_hp: entity.max_hp,
                    life: match entity.life {
                        tbg_world_core::EntityLife::Live => tbg_world_protocol::EntityLife::Live,
                        tbg_world_core::EntityLife::Returning => {
                            tbg_world_protocol::EntityLife::Returning
                        }
                        tbg_world_core::EntityLife::Defeated => {
                            tbg_world_protocol::EntityLife::Defeated
                        }
                        tbg_world_core::EntityLife::Parked => {
                            tbg_world_protocol::EntityLife::Parked
                        }
                    },
                    action: match entity.action {
                        tbg_world_core::EntityAction::None => 0,
                        tbg_world_core::EntityAction::Strike => 1,
                        tbg_world_core::EntityAction::Windup => 2,
                        tbg_world_core::EntityAction::Charge => 3,
                        tbg_world_core::EntityAction::Mounting => 4,
                        tbg_world_core::EntityAction::Dismounting => 5,
                        tbg_world_core::EntityAction::Shoot => 6,
                        tbg_world_core::EntityAction::Reload => 7,
                        tbg_world_core::EntityAction::DualAttack => 8,
                        tbg_world_core::EntityAction::Working => 9,
                        tbg_world_core::EntityAction::Stomp => tbg_world_protocol::ACTION_STOMP,
                        tbg_world_core::EntityAction::Bite => tbg_world_protocol::ACTION_BITE,
                        tbg_world_core::EntityAction::TailSweep => {
                            tbg_world_protocol::ACTION_TAIL_SWEEP
                        }
                    },
                    weapon_id: entity.weapon_id,
                    action_seq: entity.action_seq,
                    // ECO05: the saddle and armor visuals ride beside the PvP bits.
                    pvp_flags: region.player_combat_flags(entity.handle)
                        | region.gear_visuals(entity.handle),
                    appearance: appearances.get(&entity.handle).map_or(0, |look| look.wire),
                    rider: {
                        let hint = tbg_world_protocol::RiderPose {
                            aim_row: entity.aim_target.map_or(0, index),
                            parked_row: entity.parked_mount.map_or(0, index),
                            ticks_left: u8::try_from(entity.climb_ticks_left).ok()?,
                            landing_delta_cm: entity.landing.and_then(|p| {
                                Some((
                                    i16::try_from(p.x_cm.checked_sub(entity.pose.position.x_cm)?)
                                        .ok()?,
                                    i16::try_from(p.z_cm.checked_sub(entity.pose.position.z_cm)?)
                                        .ok()?,
                                ))
                            }),
                        };
                        (hint != Default::default()).then_some(hint)
                    },
                    level: entity.level,
                    standing: region.standing_flags(entity.handle),
                })
            })
            .collect::<Option<Vec<_>>>();
        let Some(rows) = rows else {
            return Projection::Failed;
        };
        let Ok(attack_ready_tick) = region.attack_ready_tick(recipient) else {
            return Projection::Failed;
        };
        let Ok(experience) = region.character_experience(recipient) else {
            return Projection::Failed;
        };
        let Ok(stamina) = region.stamina_reading(recipient) else {
            return Projection::Failed;
        };
        self.snapshots.send_replace(Some(Arc::new(Snapshot {
            region_epoch: self.epoch.get(),
            view_seq,
            server_tick: tick,
            last_applied_move_seq: self.last_applied,
            last_resolved_client_seq: self.last_resolved,
            self_attack_ready_tick: attack_ready_tick.get(),
            self_experience: experience,
            self_stamina: stamina,
            rows,
        })));
        self.previous = view.iter().map(|entity| entity.handle).collect();
        self.view_seq = view_seq;
        self.force_view = false;
        Projection::Published(self.previous.len())
    }
}
