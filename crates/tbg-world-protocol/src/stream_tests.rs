//! ADR-0048: a delta stream rebuilds every view exactly, and either end refuses a broken one.

use std::sync::Arc;

use super::*;
use crate::{EntityLife, EntityRow, RegionBegin, RiderPose, decode_server, encode_server};

/// Deterministic xorshift: every run builds the same stream.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

struct Mover {
    row: EntityRow,
    velocity: (i32, i32),
    aims: bool,
}

/// A region view where entities walk, turn, fight, enter and leave, and IDs come back with a new generation.
pub(super) struct Crowd {
    rng: Rng,
    epoch: u64,
    view_seq: u64,
    tick: u64,
    movers: Vec<Mover>,
    next_id: u64,
    gone: Vec<(u64, u64)>,
}

impl Crowd {
    pub(super) fn new(seed: u64, population: usize) -> Self {
        let mut crowd = Self {
            rng: Rng(seed),
            epoch: 1,
            view_seq: 0,
            tick: 100,
            movers: Vec::new(),
            next_id: 1,
            gone: Vec::new(),
        };
        for _ in 0..population {
            crowd.enter();
        }
        crowd
    }

    fn enter(&mut self) {
        let (id, generation) = match self.gone.pop() {
            Some((id, generation)) if self.rng.one_in(2) => (id, generation + 1),
            other => {
                self.gone.extend(other);
                self.next_id += 1 + self.rng.below(3);
                (self.next_id, 1)
            }
        };
        let max_hp = 100 + self.rng.below(900) as u16;
        let row = EntityRow {
            entity_id: id,
            entity_generation: generation,
            content_ref: 1 + self.rng.below(40) as u16,
            x_cm: self.rng.below(200_000) as i32 - 100_000,
            z_cm: self.rng.below(200_000) as i32 - 100_000,
            facing: self.rng.below(8) as u8,
            hp: max_hp,
            max_hp,
            life: EntityLife::Live,
            action: 0,
            weapon_id: self.rng.below(4) as u8,
            action_seq: self.rng.below(1000) as u16,
            rider: None,
            pvp_flags: self.rng.below(4) as u8,
            appearance: self.rng.below(4) as u8,
            level: self.rng.below(30) as u16,
            standing: 0,
        };
        let aims = self.rng.one_in(3);
        let velocity = self.velocity();
        self.movers.push(Mover {
            row,
            velocity,
            aims,
        });
    }

    fn velocity(&mut self) -> (i32, i32) {
        if self.rng.one_in(4) {
            return (0, 0);
        }
        let speed = [25, 40, 70][self.rng.below(3) as usize];
        let (x, z) = [
            (1, 0),
            (0, 1),
            (-1, 0),
            (0, -1),
            (1, 1),
            (-1, 1),
            (1, -1),
            (-1, -1),
        ][self.rng.below(8) as usize];
        (x * speed, z * speed)
    }

    /// Change the region epoch, as a transfer, teleport or resync does.
    pub(super) fn begin(&mut self) -> RegionBegin {
        self.epoch += 1;
        self.view_seq = 0;
        RegionBegin {
            region_epoch: self.epoch,
            region_id: 7,
            self_entity_id: 1,
            self_entity_generation: 1,
            begin_tick: self.tick,
        }
    }

    pub(super) fn step(&mut self) -> Arc<Snapshot> {
        // A writer that skips views sees longer gaps.
        let ticks = if self.rng.one_in(6) { 4 } else { 2 };
        self.tick += ticks;
        self.view_seq += 1 + u64::from(self.rng.one_in(8));
        for index in 0..self.movers.len() {
            self.update(index, ticks as i32);
        }
        while self.movers.len() > 1 && self.rng.one_in(3) {
            let index = self.rng.below(self.movers.len() as u64) as usize;
            let left = self.movers.swap_remove(index);
            self.gone
                .push((left.row.entity_id, left.row.entity_generation));
        }
        while self.movers.len() < 120 && self.rng.one_in(3) {
            self.enter();
        }
        self.view()
    }

    fn update(&mut self, index: usize, ticks: i32) {
        if self.rng.one_in(15) {
            self.movers[index].velocity = self.velocity();
        }
        let turn = self.rng.one_in(20).then(|| self.rng.below(8) as u8);
        let strike = self.rng.one_in(12);
        let hurt = self.rng.one_in(25).then(|| self.rng.below(60) as u16);
        let mover = &mut self.movers[index];
        mover.row.x_cm += mover.velocity.0 * ticks;
        mover.row.z_cm += mover.velocity.1 * ticks;
        if let Some(facing) = turn {
            mover.row.facing = facing;
        }
        if strike {
            mover.row.action = (mover.row.action + 1) % 4;
            mover.row.action_seq = mover.row.action_seq.wrapping_add(1);
        }
        if let Some(damage) = hurt {
            mover.row.hp = mover.row.hp.saturating_sub(damage);
            mover.row.life = if mover.row.hp == 0 {
                EntityLife::Defeated
            } else {
                EntityLife::Live
            };
        }
    }

    fn view(&mut self) -> Arc<Snapshot> {
        let mut rows: Vec<EntityRow> = self.movers.iter().map(|mover| mover.row).collect();
        let aims: Vec<bool> = self.movers.iter().map(|mover| mover.aims).collect();
        let mut order: Vec<usize> = (0..rows.len()).collect();
        order.sort_by_key(|&index| rows[index].entity_id);
        rows = order.iter().map(|&index| rows[index]).collect();
        let count = rows.len() as u64;
        for (row, &index) in rows.iter_mut().zip(&order) {
            if aims[index] {
                // Row references follow the sorted view, so entering rows shift them.
                row.rider = Some(RiderPose {
                    aim_row: (1 + self.rng.below(count)) as u8,
                    ..RiderPose::default()
                });
            }
        }
        Arc::new(Snapshot {
            region_epoch: self.epoch,
            view_seq: self.view_seq,
            server_tick: self.tick,
            last_applied_move_seq: self.view_seq * 2,
            last_resolved_client_seq: self.view_seq * 2 + 1,
            self_attack_ready_tick: self.tick / 40 * 40,
            self_experience: (self.tick / 100) as u32,
            self_stamina: 0,
            rows,
        })
    }
}

fn full_len(view: &Snapshot) -> usize {
    encode_server(&ServerMsg::Snapshot(view.clone()))
        .unwrap()
        .len()
}

#[test]
fn deltas_rebuild_every_view_exactly_and_cost_less() {
    let mut crowd = Crowd::new(0x5EED, 80);
    let (mut encoder, mut decoder) = (SnapshotEncoder::default(), ServerDecoder::default());
    let (mut full, mut delta) = (0, 0);
    for _ in 0..600 {
        let view = crowd.step();
        let bytes = encoder.encode(view.clone()).unwrap();
        assert_eq!(
            decoder.decode(&bytes).unwrap(),
            ServerMsg::Snapshot((*view).clone())
        );
        full += full_len(&view);
        delta += bytes.len();
    }
    assert!(delta < full / 2, "delta {delta} B against full {full} B");
}

#[test]
fn the_first_snapshot_and_the_one_after_a_region_begin_are_whole() {
    let mut crowd = Crowd::new(7, 20);
    let (mut encoder, mut decoder) = (SnapshotEncoder::default(), ServerDecoder::default());
    let first = encoder.encode(crowd.step()).unwrap();
    assert_eq!(first[6], crate::server::SNAPSHOT);
    decoder.decode(&first).unwrap();
    let second = encoder.encode(crowd.step()).unwrap();
    assert_eq!(second[6], SNAPSHOT_DELTA);
    decoder.decode(&second).unwrap();

    let begin = encode_server(&ServerMsg::RegionBegin(crowd.begin())).unwrap();
    encoder.reset();
    decoder.decode(&begin).unwrap();
    let view = crowd.step();
    let after = encoder.encode(view.clone()).unwrap();
    assert_eq!(after[6], crate::server::SNAPSHOT);
    assert_eq!(
        decoder.decode(&after).unwrap(),
        ServerMsg::Snapshot((*view).clone())
    );
}

#[test]
fn a_delta_needs_the_baseline_it_was_written_against() {
    let mut crowd = Crowd::new(11, 30);
    let mut encoder = SnapshotEncoder::default();
    let first = encoder.encode(crowd.step()).unwrap();
    let second = encoder.encode(crowd.step()).unwrap();
    let third = encoder.encode(crowd.step()).unwrap();

    assert_eq!(
        ServerDecoder::default().decode(&second),
        Err(WireError::UnexpectedMessage)
    );
    assert_eq!(decode_server(&second), Err(WireError::UnexpectedMessage));
    // A reader that missed a frame holds another baseline.
    let mut behind = ServerDecoder::default();
    behind.decode(&first).unwrap();
    assert_eq!(behind.decode(&third), Err(WireError::StaleView));
}

#[test]
fn a_new_writer_on_the_same_stream_starts_whole() {
    // A hot-edge resume hands the socket to a fresh connection driver.
    let mut crowd = Crowd::new(13, 30);
    let mut decoder = ServerDecoder::default();
    let mut old = SnapshotEncoder::default();
    for _ in 0..3 {
        decoder.decode(&old.encode(crowd.step()).unwrap()).unwrap();
    }
    let mut new = SnapshotEncoder::default();
    for _ in 0..3 {
        let view = crowd.step();
        assert_eq!(
            decoder.decode(&new.encode(view.clone()).unwrap()).unwrap(),
            ServerMsg::Snapshot((*view).clone())
        );
    }
}

#[test]
fn corrupt_deltas_are_refused_or_still_valid_never_a_panic() {
    let mut crowd = Crowd::new(17, 60);
    let mut encoder = SnapshotEncoder::default();
    let base = encoder.encode(crowd.step()).unwrap();
    let delta = encoder.encode(crowd.step()).unwrap();
    let mut rng = Rng(23);
    for trial in 0..4_000 {
        let mut decoder = ServerDecoder::default();
        decoder.decode(&base).unwrap();
        let mut bytes = delta.clone();
        if trial % 3 == 0 {
            bytes.truncate(crate::HEADER_LEN + rng.below((delta.len() - 8) as u64) as usize);
        } else {
            for _ in 0..1 + rng.below(3) {
                let at = crate::HEADER_LEN + rng.below((delta.len() - 8) as u64) as usize;
                bytes[at] ^= 1 << rng.below(8);
            }
        }
        // Whatever decodes has passed the full snapshot validation.
        let _ = decoder.decode(&bytes);
    }
}
