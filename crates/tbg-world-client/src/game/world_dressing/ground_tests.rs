//! Byte parity of the terrain chunk's authored solid bounds (C022-I01, C022-I02, ADR-0068).

use super::*;

#[test]
fn solid_prefilter_keeps_edges_degenerate_rectangles_and_authored_order() {
    let chunk = Chunk {
        origin: Vec2::new(-8.0, -24.0),
        columns: 3,
    };
    let distant = Rect::new(20.0, -5.0, 21.0, -2.0);
    let across_edge = Rect::new(-11.0, -10.0, -9.5, -8.0);
    let exact_border = Rect::new(-3.0, -10.0, -3.0, -10.0);
    let nearer_other_side = Rect::new(-6.0, 0.5, -5.0, 1.0);
    let far_along_z = Rect::new(-6.0, 2.25, -5.0, 3.0);
    let all = [
        distant,
        across_edge,
        exact_border,
        nearer_other_side,
        far_along_z,
    ];
    let mut selected = vec![distant];
    chunk.collect_solids(&all, &mut selected);
    assert_eq!(selected, [across_edge, exact_border, nearer_other_side]);
    assert!(rect_distance(far_along_z, Vec2::new(-6.0, 0.0)) > CONTACT_REACH_M);
}

#[test]
fn solid_prefilter_preserves_all_mesh_bytes_for_both_ground_kinds() {
    let catalog = crate::game::catalog::load().unwrap();
    for (key, columns) in [
        ("capital", &[-96.0, -24.0, 96.0][..]),
        ("beginners-city", &[0.0, 48.0]),
        ("outer-forest", &[-48.0, 0.0]),
    ] {
        let region = catalog.region(key).unwrap();
        let layout = crate::game::world_layout::build(region, &catalog);
        let cut = Cut::for_region(region);
        let palette = Palette::for_biome(region.biome());
        let rock = super::super::skirt_mesh::rock_sign(region.biome());
        let mut solids = Vec::new();
        for &x in columns {
            for z in [-24.0, 0.0] {
                let chunk = Chunk::clip(Vec2::new(x, z), cut).unwrap();
                chunk.collect_solids(&layout.solids, &mut solids);
                assert!(solids.len() < layout.solids.len(), "{key} {x},{z}");
                for layered in [false, true] {
                    let reference =
                        chunk_mesh(&layout, &palette, chunk, cut, layered, rock, &layout.solids);
                    let candidate =
                        chunk_mesh(&layout, &palette, chunk, cut, layered, rock, &solids);
                    let context = (key, x, z, layered);
                    assert_eq!(
                        reference.count_vertices(),
                        candidate.count_vertices(),
                        "{context:?}"
                    );
                    assert_eq!(
                        reference.primitive_topology(),
                        candidate.primitive_topology(),
                        "{context:?}"
                    );
                    assert_eq!(
                        reference.attributes().count(),
                        candidate.attributes().count(),
                        "{context:?}"
                    );
                    for ((expected_kind, expected), (actual_kind, actual)) in
                        reference.attributes().zip(candidate.attributes())
                    {
                        assert_eq!(expected_kind.id, actual_kind.id, "{context:?}");
                        assert!(
                            expected.get_bytes() == actual.get_bytes(),
                            "{context:?}: {}",
                            expected_kind.name
                        );
                    }
                    let (Some(Indices::U32(expected)), Some(Indices::U32(actual))) =
                        (reference.indices(), candidate.indices())
                    else {
                        panic!("expected u32 indices: {context:?}");
                    };
                    assert_eq!(expected, actual, "{context:?}");
                }
            }
        }
    }
}
