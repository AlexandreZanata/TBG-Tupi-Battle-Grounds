//! Client cost of a replicated crowd: snapshot decode, view application and per-frame
//! interpolation for 25–127 visible players (C006/C007 cap a view at 128 rows).
//!
//! `cargo test --release -p tbg-world-client --lib -- --ignored crowd_bench --nocapture`

use std::time::Instant;

use super::tests::{fixture_catalog, ms, row, snapshot, start};
use super::*;
use tbg_world_protocol::{MAX_SNAPSHOT_ROWS, decode_server, encode_server};

/// Rows of one view: the local player first, then `count - 1` walking remote players.
fn rows(count: usize, view: u64) -> Vec<EntityRow> {
    (0..count)
        .map(|index| {
            let id = index as u64 + 1;
            let lane = (index % 16) as i32 * 150;
            let walked = if index == 0 { 0 } else { view as i32 * 14 };
            EntityRow {
                z_cm: (index / 16) as i32 * 150,
                facing: (index % 8) as u8,
                ..row(id, 1, lane + walked)
            }
        })
        .collect()
}

#[test]
#[ignore = "benchmark: run on request with --ignored --nocapture"]
fn crowd_bench_decode_apply_and_interpolate() {
    let catalog = fixture_catalog();
    println!("rows  bytes/view  KiB/s@10Hz  decode_us  apply_us  frame_us  frame_ns/entity");
    for count in [25, 50, 100, MAX_SNAPSHOT_ROWS - 1] {
        let mut sync = start(&catalog, &rows(count, 1));
        let (mut decode, mut apply, mut present) = (0.0, 0.0, 0.0);
        let mut bytes = 0;
        let views = 300u64;
        let frames_per_view = 14u64;
        let mut frames = 0u64;
        for view in 2..views + 2 {
            let mut message = snapshot(1, view, view * 2, &rows(count, view));
            message.last_resolved_client_seq = 0;
            let encoded = encode_server(&ServerMsg::Snapshot(message)).unwrap();
            bytes = encoded.len();
            let now = ms(view * 100);
            let started = Instant::now();
            let decoded = decode_server(&encoded).unwrap();
            decode += started.elapsed().as_secs_f64();
            let started = Instant::now();
            sync.receive(&catalog, decoded, now).unwrap();
            apply += started.elapsed().as_secs_f64();
            for step in 0..frames_per_view {
                let at = now + ms(step * 100 / frames_per_view);
                let started = Instant::now();
                let frame = sync.frame(at);
                present += started.elapsed().as_secs_f64();
                assert_eq!(frame.entities.len(), count);
                frames += 1;
            }
        }
        let per_view = |total: f64| total * 1e6 / views as f64;
        let per_frame = present * 1e6 / frames as f64;
        println!(
            "{count:4}  {bytes:10}  {:10.1}  {:9.2}  {:8.2}  {:8.2}  {:15.0}",
            bytes as f64 * 10.0 / 1024.0,
            per_view(decode),
            per_view(apply),
            per_frame,
            per_frame * 1000.0 / count as f64,
        );
    }
}
