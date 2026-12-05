//! ADR-0048: row sets take their shortest form, and only canonical sets decode.

use super::*;

#[test]
fn row_sets_round_trip_in_their_shortest_form() {
    let mut seed = 29_u64;
    let mut below = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as u32
    };
    for universe in 0..=MAX_SNAPSHOT_ROWS {
        for wanted in [
            0,
            1,
            2,
            universe / 8,
            universe / 2,
            universe.saturating_sub(2),
            universe,
        ] {
            let mut set = 0_u128;
            while (set.count_ones() as usize) < wanted.min(universe) {
                set |= 1 << below(universe);
            }
            let mut writer = Writer::detached(1024);
            write_set(&mut writer, set, universe).unwrap();
            let bytes = writer.finish();
            let count = set.count_ones() as usize;
            let shortest = count.min(universe - count).min(universe.div_ceil(8));
            assert_eq!(bytes.len(), usize::from(universe > 0) * (1 + shortest));
            let mut reader = Reader::over(&bytes);
            assert_eq!(read_set(&mut reader, universe).unwrap(), set);
            reader.finish().unwrap();
        }
    }
}

#[test]
fn a_bitmap_with_rows_past_the_view_is_refused() {
    // 40 rows, 20 members: written as a 5-byte bitmap.
    let mut bytes = vec![20, 0xff, 0xff, 0x0f, 0, 0];
    assert_eq!(
        read_set(&mut Reader::over(&bytes), 40)
            .unwrap()
            .count_ones(),
        20
    );
    bytes[5] = 0x01;
    assert_eq!(
        read_set(&mut Reader::over(&bytes), 40),
        Err(WireError::Malformed)
    );
    // Same count, but one member is row 36 of a 36-row view.
    bytes[3] = 0x07;
    bytes[5] = 0x10;
    assert_eq!(
        read_set(&mut Reader::over(&bytes), 36),
        Err(WireError::NonCanonical)
    );
}
