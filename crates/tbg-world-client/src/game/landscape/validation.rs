//! Bounds checks for the bundled landscape profiles (ADR-0068): every value that reaches the
//! relief, the sky uniform or the far clusters stays inside the range the renderer and the
//! two-dimensional movement authority were reviewed for.

use super::profile::{File, Horizon, Preset, Relief, Skirt};

/// The walkable floor never spans more than this from its lowest to its highest point, so a
/// crest between two characters stays below a rider's aim height (ADR-0068 consistency note).
pub(in crate::game) const MAX_RELIEF_M: f32 = 1.2;
/// The steepest walkable slope: a 3 m reach changes height by at most 0.42 m.
pub(in crate::game) const MAX_SLOPE_DEG: f32 = 8.0;
/// Decorative relief and the far clusters end before the farthest regional fog end.
pub(in crate::game) const MAX_SKIRT_REACH_M: f32 = 150.0;
/// Proposed ADR-0072 cap, equal to the largest shipped set of MID placement bands.
const MAX_MID_CLUSTER_BANDS: usize = 7;

pub(in crate::game) fn check(file: &File) -> Result<(), String> {
    if file.schema_version != 1 {
        return Err(format!("schema_version {}", file.schema_version));
    }
    if file.presets.is_empty() {
        return Err("no presets".into());
    }
    for (biome, preset) in &file.biome_defaults {
        if !file.presets.contains_key(preset) {
            return Err(format!("biome {biome} names missing preset {preset}"));
        }
    }
    for (name, preset) in &file.presets {
        preset_ok(preset).map_err(|why| format!("preset {name}: {why}"))?;
    }
    for (key, entry) in &file.regions {
        let resolved = file
            .presets
            .get(&entry.preset)
            .ok_or_else(|| format!("region {key} names missing preset {}", entry.preset))?;
        let merged = Preset {
            atmosphere: entry
                .atmosphere
                .clone()
                .unwrap_or_else(|| resolved.atmosphere.clone()),
            horizon: entry
                .horizon
                .clone()
                .unwrap_or_else(|| resolved.horizon.clone()),
            relief: entry.relief.unwrap_or(resolved.relief),
            skirt: entry.skirt.unwrap_or(resolved.skirt),
            far: entry.far.clone().unwrap_or_else(|| resolved.far.clone()),
            near: entry.near.unwrap_or(resolved.near),
        };
        preset_ok(&merged).map_err(|why| format!("region {key}: {why}"))?;
    }
    Ok(())
}

fn preset_ok(preset: &Preset) -> Result<(), String> {
    if !crate::game::scene::atmosphere_known(&preset.atmosphere) {
        return Err(format!("unknown atmosphere {}", preset.atmosphere));
    }
    horizon_ok(&preset.horizon)?;
    relief_ok(&preset.relief)?;
    skirt_ok(&preset.skirt)?;
    if preset.far.clusters.len() > MAX_MID_CLUSTER_BANDS {
        return Err("too many MID cluster bands".into());
    }
    for cluster in &preset.far.clusters {
        let band = cluster.from_m..=cluster.to_m;
        if !(0.0..=MAX_SKIRT_REACH_M).contains(band.start())
            || cluster.to_m <= cluster.from_m
            || cluster.to_m > preset.skirt.reach_m
        {
            return Err(format!("{:?} band {band:?}", cluster.kind));
        }
        if !(0.0..=8.0).contains(&cluster.density)
            || !(0.2..=4.0).contains(&cluster.scale[0])
            || cluster.scale[1] < cluster.scale[0]
            || cluster.scale[1] > 4.0
        {
            return Err(format!("{:?} density or scale", cluster.kind));
        }
    }
    Ok(())
}

fn horizon_ok(horizon: &Horizon) -> Result<(), String> {
    let f = horizon.families;
    let weights = [
        f.hills, f.dunes, f.mesas, f.peaks, f.cones, f.canopy, f.forts,
    ];
    if weights.iter().any(|w| !(0.0..=1.5).contains(w)) || weights.iter().sum::<f32>() <= 0.0 {
        return Err("horizon family weights".into());
    }
    let mut previous = f32::INFINITY;
    for tier in &horizon.tiers {
        // Far to near: each ring is closer than the last and still beyond the dome.
        if !(250.0..=4000.0).contains(&tier.distance_m) || tier.distance_m >= previous {
            return Err(format!("tier distance {}", tier.distance_m));
        }
        if !(0.0..=600.0).contains(&tier.height_m) {
            return Err(format!("tier height {}", tier.height_m));
        }
        previous = tier.distance_m;
    }
    let colour = |c: [f32; 3]| c.iter().all(|v| (0.0..=1.0).contains(v));
    if !colour(horizon.tint) || !colour(horizon.accent) {
        return Err("horizon colours".into());
    }
    if !(0.2..=3.0).contains(&horizon.roughness)
        || !(0.0..=1.0).contains(&horizon.snowline)
        || !(0.0..=1.0).contains(&horizon.plume)
        || horizon.gaps.len() > 2
        || horizon
            .gaps
            .iter()
            .any(|g| !(2.0..=60.0).contains(&g.width_deg) || !(0.0..=1.0).contains(&g.depth))
    {
        return Err("horizon roughness, snowline, plume or gaps".into());
    }
    Ok(())
}

fn relief_ok(relief: &Relief) -> Result<(), String> {
    if !(0.0..=MAX_RELIEF_M).contains(&relief.amplitude_m)
        || !(0.0..=relief.amplitude_m).contains(&relief.edge_rise_m)
        || !(1.0..=MAX_SLOPE_DEG).contains(&relief.max_slope_deg)
        || !(18.0..=120.0).contains(&relief.wavelength_m)
    {
        return Err(format!("relief {relief:?}"));
    }
    Ok(())
}

fn skirt_ok(skirt: &Skirt) -> Result<(), String> {
    if !(0.0..=60.0).contains(&skirt.height_m)
        || !(30.0..=MAX_SKIRT_REACH_M).contains(&skirt.reach_m)
        || !(12.0..=200.0).contains(&skirt.wavelength_m)
    {
        return Err(format!("skirt {skirt:?}"));
    }
    Ok(())
}
