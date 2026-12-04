//! Exercise the authoritative cache and packet time without clients or wall-clock waits.

use tbg_world_core::{RegionActivation, RegionRunId, WorldId, content::Catalog};

use super::*;

#[test]
fn c029_clock_advances_through_zero_clients_and_hot_utc_rollback() {
    let catalog = Catalog::shipped().unwrap();
    let config = catalog.climate().unwrap();
    let world = activate(&catalog);
    let utc = 5_000;
    let start = Instant::now();
    let record = ClimateRecord::initial(WorldId::FIRST, 21, utc, config).unwrap();
    let mut climate = ClimateRuntime::new(record, config, &world, start, utc).unwrap();
    let regions = catalog.ordered_regions();
    assert_eq!(climate.regions.len(), regions.len());
    let region_id = catalog.region_id(regions[0].key()).unwrap();

    let evaluated = start + EVALUATION_INTERVAL;
    let _ = climate.refresh(config, evaluated);
    assert_eq!(climate.next_evaluation, evaluated + EVALUATION_INTERVAL);
    let region = &climate.regions[&region_id];
    let expected_start = if region.changed { evaluated } else { start };
    assert_eq!(region.forecast.started, expected_start);

    let broadcast = start + BROADCAST_INTERVAL;
    assert!(climate.refresh(config, broadcast));
    assert!(climate.regions.values().all(|region| region.changed));
    let expected = climate.utc_at(broadcast);

    let restart = broadcast + Duration::from_secs(1);
    let mut resumed = ClimateRuntime::new(record, config, &world, restart, utc).unwrap();
    resumed.restore_floor(expected, restart, config);
    assert_eq!(resumed.utc_at(restart), expected);
    assert_eq!(
        resumed.clock.lunar_phase_offset_turns,
        climate.clock.lunar_phase_offset_turns
    );
    assert_eq!(
        climate.regions[&region_id].forecast.current,
        resumed.regions[&region_id].forecast.current,
    );
    let later = restart + Duration::from_millis(21);
    assert_eq!(resumed.utc_at(later), expected + 21);
}

#[test]
fn c029_writer_rebases_weather_and_virtual_time_at_frame_selection() {
    let catalog = Catalog::shipped().unwrap();
    let config = catalog.climate().unwrap();
    let utc = 2_000;
    let start = Instant::now();
    let record = ClimateRecord::initial(WorldId::FIRST, 123, utc, config).unwrap();
    let world = activate(&catalog);
    let cache = ClimateRuntime::new(record, config, &world, start, utc).unwrap();
    let region = cache.regions.values().next().unwrap();
    let notice = ClimateNotice {
        region_epoch: 3,
        revision: 7,
        world_id: 1,
        region_id: 2,
        clock: cache.clock,
        forecast: region.forecast,
    };
    let before = notice.packet(start);
    let after = notice.packet(start + Duration::from_millis(1_250));
    assert_eq!(after.virtual_time_ms, record.clock.virtual_at(utc + 1_250));
    assert_eq!(after.transition_elapsed_ms, 1_250);
    assert_eq!(after.transition_duration_ms, FORECAST_MS);
    assert_eq!(after.current, before.current);
    assert_eq!(after.target, before.target);
    assert_eq!(
        after.lunar_phase_offset_turns,
        before.lunar_phase_offset_turns
    );
    assert_eq!(
        after.lunar_phase_offset_turns,
        lunar_phase_offset_turns(record.seed, record.world)
    );
    let exhausted = notice.packet(start + Duration::from_secs(50));
    assert_eq!(exhausted.transition_elapsed_ms, FORECAST_MS);
}

#[test]
#[ignore = "run explicitly to measure four-region climate evaluation"]
fn c029_measure_regional_evaluation() {
    let catalog = Catalog::shipped().unwrap();
    let config = catalog.climate().unwrap();
    let utc = 2_000;
    let start = Instant::now();
    let record = ClimateRecord::initial(WorldId::FIRST, 123, utc, config).unwrap();
    let world = activate(&catalog);
    let mut cache = ClimateRuntime::new(record, config, &world, start, utc).unwrap();
    assert_eq!(cache.regions.len(), 4);

    let mut elapsed = [Duration::ZERO; 512];
    for (cycle, duration) in elapsed.iter_mut().enumerate() {
        let at = start + EVALUATION_INTERVAL * (cycle as u32 + 1);
        let before = std::time::Instant::now();
        std::hint::black_box(cache.refresh(config, at));
        *duration = before.elapsed();
    }
    elapsed.sort_unstable();
    let p95 = elapsed[(elapsed.len() * 95).div_ceil(100) - 1];
    eprintln!("512 four-region evaluations, no network or database, p95 = {p95:?}");
}

fn activate(catalog: &Catalog) -> WorldState {
    let activations: Vec<_> = catalog
        .ordered_regions()
        .iter()
        .enumerate()
        .map(|(index, region)| RegionActivation {
            region: catalog.region_id(region.key()).unwrap(),
            catalog_key: region.key(),
            run: RegionRunId::new(index as u128 + 1).unwrap(),
        })
        .collect();
    WorldState::with_regions(WorldId::FIRST, catalog, &activations, 99).unwrap()
}
