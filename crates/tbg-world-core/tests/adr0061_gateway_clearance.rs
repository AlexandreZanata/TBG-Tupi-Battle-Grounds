//! ADR-0061: every passage between regions stands under an ancestral gateway. The authoritative
//! content must agree with what the client draws there: the road between the pylons is open to
//! every mount (at every Evolution size), the trigger sits between the pylons, and nobody
//! arrives inside a trigger or behind a wall (a transfer must never repeat on arrival).
//! G3 guards C005-I06 for the arrival pads; C005-I03 and C017 stay with the server.
//!
//! The placement arithmetic mirrors `Style::placement` in the client's gateway catalog
//! (`assets/presentation/gateways.json`), the single source of the poses.
//!
//! Not asserted here: that the pylons are solid. Only the capital's pylons stand on authored
//! obstacles. Making the outer regions' pylons solid is a content change that ADR-0061 defers.

use serde_json::Value;
use tbg_world_core::{
    Position,
    content::{Catalog, PassageKind},
};

const GATEWAYS: &str = include_str!("../../../assets/presentation/gateways.json");
/// Slack kept around a mount on both sides of the road, in centimetres.
const MARGIN_CM: i32 = 30;

struct Pose {
    at: (f64, f64),
    /// Unit vector from the gate towards the road the players come along.
    approach: (f64, f64),
    /// Model-space X scale: how far the placement spreads the pylons.
    spread: f64,
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap()
}

fn pose(style: &Value, trigger: (f64, f64, f64, f64)) -> Pose {
    let (cx, cz, hx, hz) = trigger;
    let entry = number(&style["road_entry_yaw_degrees"]).to_radians();
    let normal = (entry.sin(), entry.cos());
    let edge = (hx / normal.0.abs().max(1e-6)).min(hz / normal.1.abs().max(1e-6));
    let ahead = edge + number(&style["before_trigger_m"]);
    Pose {
        at: (cx + normal.0 * ahead, cz + normal.1 * ahead),
        approach: normal,
        spread: number(&style["scale"][0]),
    }
}

fn cm(metres: (f64, f64)) -> Position {
    Position::new(
        (metres.0 * 100.0).round() as i32,
        (metres.1 * 100.0).round() as i32,
    )
}

fn mount_extents(catalog: &Catalog) -> Vec<(String, i32)> {
    let mut all = vec![(
        catalog.mount().key().to_owned(),
        catalog.mount().footprint_half_extent_cm(),
    )];
    all.extend(
        catalog
            .mount()
            .evolution()
            .iter()
            .map(|s| (s.key().to_owned(), s.footprint_half_extent_cm())),
    );
    for stable in catalog.mount().stable_mounts() {
        all.push((stable.key().to_owned(), stable.footprint_half_extent_cm()));
        all.extend(
            stable
                .evolution()
                .iter()
                .map(|s| (s.key().to_owned(), s.footprint_half_extent_cm())),
        );
    }
    all
}

fn catalog() -> Catalog {
    Catalog::shipped().unwrap()
}

#[test]
fn g1_every_passage_has_exactly_one_gateway_with_a_known_look() {
    let catalog = catalog();
    let file: Value = serde_json::from_str(GATEWAYS).unwrap();
    let placements = file["placements"].as_array().unwrap();
    let mut seen = 0;
    for region in catalog.regions() {
        for passage in region.passages() {
            let found: Vec<_> = placements
                .iter()
                .filter(|p| p["region"] == region.key() && p["passage"] == passage.key())
                .collect();
            if passage.kind() == PassageKind::Road {
                assert!(
                    found.is_empty(),
                    "road {}/{} must not have a gateway",
                    region.key(),
                    passage.key()
                );
                continue;
            }
            assert_eq!(found.len(), 1, "{}/{}", region.key(), passage.key());
            let look = found[0]["look"].as_str().unwrap();
            assert!(file["looks"].get(look).is_some(), "look {look}");
            seen += 1;
        }
    }
    assert_eq!(seen, placements.len(), "a placement names no passage");
}

#[test]
fn g2_the_road_between_the_pylons_is_open_to_every_mount_and_holds_the_trigger() {
    let catalog = catalog();
    let file: Value = serde_json::from_str(GATEWAYS).unwrap();
    let mounts = mount_extents(&catalog);
    assert!(
        mounts.len() >= 8,
        "all mounts and Evolution forms: {mounts:?}"
    );
    for region in catalog.regions() {
        for passage in region.passages() {
            if passage.kind() == PassageKind::Road {
                continue;
            }
            let style = file["placements"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["region"] == region.key() && p["passage"] == passage.key())
                .unwrap();
            let look = &file["looks"][style["look"].as_str().unwrap()];
            let trigger = passage.trigger();
            let (min, max) = (trigger.min(), trigger.max());
            let area = (
                f64::from(min.x_cm + max.x_cm) / 200.0,
                f64::from(min.z_cm + max.z_cm) / 200.0,
                f64::from(max.x_cm - min.x_cm) / 200.0,
                f64::from(max.z_cm - min.z_cm) / 200.0,
            );
            let pose = pose(style, area);
            let tag = format!("{}/{}", region.key(), passage.key());
            // The opening the look declares is the gap its own pylons leave.
            let opening = number(&look["opening"]["half_width_m"]);
            for pylon in look["pylons"].as_array().unwrap() {
                let inner = number(&pylon["x"]).abs() - number(&pylon["half"][0]);
                assert!(
                    inner >= opening,
                    "{tag}: a pylon reaches {inner:.2} m from the road axis, inside the opening"
                );
            }
            // The approach along the road, through the opening, to the trigger centre.
            let through = opening * pose.spread;
            for (name, half) in &mounts {
                let mut along = -9.0;
                while along <= 3.5 {
                    let at = cm((
                        pose.at.0 + pose.approach.0 * -along,
                        pose.at.1 + pose.approach.1 * -along,
                    ));
                    assert!(
                        region.is_walkable(at, *half),
                        "{tag}: {name} (half {half} cm) is blocked {along:+.1} m from the gate at {at:?}"
                    );
                    along += 0.5;
                }
                assert!(
                    f64::from(*half + MARGIN_CM) / 100.0 <= through,
                    "{tag}: {name} does not fit the {through:.2} m half opening"
                );
            }
            // The whole trigger lies between the pylons.
            let across = (-pose.approach.1, pose.approach.0);
            let corners = [
                (min.x_cm, min.z_cm),
                (min.x_cm, max.z_cm),
                (max.x_cm, min.z_cm),
                (max.x_cm, max.z_cm),
            ];
            for (x, z) in corners {
                let (dx, dz) = (
                    f64::from(x) / 100.0 - pose.at.0,
                    f64::from(z) / 100.0 - pose.at.1,
                );
                let lateral = (dx * across.0 + dz * across.1).abs();
                assert!(
                    lateral <= through,
                    "{tag}: trigger corner {lateral:.2} m off the road axis"
                );
            }
        }
    }
}

#[test]
fn g4_the_veil_covers_the_mounted_envelope_and_fades_above_it() {
    // ADR-0072 G4 (C022-I03 and C022-I06). These are proposed visual reserves,
    // derived from the shipped mount bounds and rider sockets.
    const MOUNTED_ENVELOPE_M: f64 = 5.5;
    const DISSIPATION_M: f64 = 1.5;
    let file: Value = serde_json::from_str(GATEWAYS).unwrap();
    for style in file["placements"].as_array().unwrap() {
        let look = &file["looks"][style["look"].as_str().unwrap()];
        let scale = number(&style["scale"][1]);
        let opening = number(&look["opening"]["height_m"]);
        let centre = number(&look["veil"]["at"][1]);
        let half_height = number(&look["veil"]["size"][1]) * 0.5;
        let top = (centre + half_height) * scale;
        let bottom = (centre - half_height) * scale;
        let look_name = &style["look"];
        assert!(opening * scale >= MOUNTED_ENVELOPE_M, "{look_name}");
        assert!(bottom.abs() <= 0.11, "{look_name}: veil starts at the road");
        assert!(
            top - opening * scale >= DISSIPATION_M,
            "{look_name}: veil needs room to dissipate"
        );
    }
}

#[test]
fn g3_nobody_arrives_inside_a_trigger_and_the_gate_does_not_wall_the_arrival_pad() {
    let catalog = catalog();
    for region in catalog.regions() {
        for passage in region.passages() {
            let destination = catalog.region(passage.destination_region()).unwrap();
            let pad = destination
                .spawn_pad_position(passage.destination_pad())
                .unwrap();
            for back in destination.passages() {
                let t = back.trigger();
                let (min, max) = (t.min(), t.max());
                let inside = pad.x_cm >= min.x_cm - 200
                    && pad.x_cm <= max.x_cm + 200
                    && pad.z_cm >= min.z_cm - 200
                    && pad.z_cm <= max.z_cm + 200;
                assert!(
                    !inside,
                    "{} arrives at {pad:?} within 2 m of {}/{}",
                    region.key(),
                    destination.key(),
                    back.key()
                );
            }
            assert!(
                destination.is_walkable(pad, 150),
                "arrival pad {pad:?} blocks a mount"
            );
        }
    }
}
