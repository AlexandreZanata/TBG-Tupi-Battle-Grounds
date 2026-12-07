//! Living Skies client fixtures exercise the ordered world and epoch scope of climate messages.

use tbg_world_core::content::Catalog;
use tbg_world_protocol::{ClimateParameters, ClimateSync, RegionBegin, ServerMsg, Welcome};

use super::{
    ClientSync,
    tests::{fixture_catalog, ms},
};

fn welcome(world_id: u64, session_generation: u64) -> ServerMsg {
    ServerMsg::Welcome(Welcome {
        world_id,
        session_generation,
        character_id: 1,
        wallet_balance: 0,
        wallet_revision: 1,
        nameplate_colors: tbg_world_core::Reputation::DEFAULT_NAMEPLATE_RGB,
    })
}

fn begin(region_id: u64, region_epoch: u64) -> ServerMsg {
    ServerMsg::RegionBegin(RegionBegin {
        region_epoch,
        region_id,
        self_entity_id: 1,
        self_entity_generation: 1,
        begin_tick: 0,
    })
}

fn forecast() -> ClimateSync {
    ClimateSync {
        world_id: 1,
        region_id: 1,
        region_epoch: 1,
        revision: 4,
        virtual_time_ms: 86_390_000,
        day_duration_ms: 5_400_000,
        transition_elapsed_ms: 5_000,
        transition_duration_ms: 10_000,
        lunar_phase_offset_turns: 8_912,
        current: ClimateParameters {
            wind_direction_turns: 65_000,
            ..ClimateParameters::default()
        },
        target: ClimateParameters {
            precipitation_permille: 1_000,
            wind_direction_turns: 536,
            ..ClimateParameters::default()
        },
    }
}

fn receive(sync: &mut ClientSync, catalog: &Catalog, at: u64, messages: &[ServerMsg]) {
    for message in messages {
        sync.receive(catalog, message.clone(), ms(at)).unwrap();
    }
}

#[test]
fn current_conditions_and_virtual_time_match_across_independent_connections() {
    let catalog = fixture_catalog();
    let mut first = ClientSync::new();
    let mut second = ClientSync::new();
    for (sync, at) in [(&mut first, 10), (&mut second, 800)] {
        receive(
            sync,
            &catalog,
            at,
            &[
                welcome(1, 1),
                begin(1, 1),
                ServerMsg::ClimateSync(forecast()),
            ],
        );
    }
    let from_first = first.frame(ms(510)).climate.unwrap();
    let from_second = second.frame(ms(1_300)).climate.unwrap();
    assert_eq!(from_first, from_second);
    assert_eq!(
        from_first.lunar_phase_offset_turns,
        forecast().lunar_phase_offset_turns
    );
    assert_eq!(from_first.virtual_time_ms, 86_398_000);
    let weather = from_first.weather.unwrap();
    assert_eq!(weather.precipitation_permille, 550);
    // The bearing crosses north, taking the short path through zero.
    assert!(weather.wind_direction_turns < 100);
}

#[test]
fn climate_requires_the_active_world_region_and_epoch() {
    let catalog = fixture_catalog();
    let mut sync = ClientSync::new();
    receive(
        &mut sync,
        &catalog,
        100,
        &[welcome(1, 1), ServerMsg::ClimateSync(forecast())],
    );
    assert!(sync.frame(ms(100)).climate.is_none());
    receive(
        &mut sync,
        &catalog,
        100,
        &[begin(1, 1), ServerMsg::ClimateSync(forecast())],
    );
    let initial = sync.frame(ms(100)).climate.unwrap();

    let next = ClimateSync {
        region_id: 2,
        region_epoch: 2,
        revision: 5,
        virtual_time_ms: 86_390_250,
        transition_elapsed_ms: 8_000,
        ..forecast()
    };
    let wrong_world = ClimateSync {
        world_id: 2,
        revision: 5,
        ..forecast()
    };
    let wrong_region = ClimateSync {
        region_id: 2,
        revision: 5,
        ..forecast()
    };
    let old_revision = ClimateSync {
        revision: 3,
        ..forecast()
    };
    let duplicate_revision = ClimateSync {
        transition_elapsed_ms: 9_000,
        ..forecast()
    };
    let changed_offset = ClimateSync {
        revision: 5,
        lunar_phase_offset_turns: forecast().lunar_phase_offset_turns.wrapping_add(1),
        ..forecast()
    };
    receive(
        &mut sync,
        &catalog,
        100,
        &[
            ServerMsg::ClimateSync(wrong_world),
            ServerMsg::ClimateSync(wrong_region),
            ServerMsg::ClimateSync(old_revision),
            ServerMsg::ClimateSync(duplicate_revision),
            ServerMsg::ClimateSync(changed_offset),
            ServerMsg::ClimateSync(next),
            begin(1, 1),
        ],
    );
    assert_eq!(sync.frame(ms(100)).climate, Some(initial));

    receive(
        &mut sync,
        &catalog,
        200,
        &[begin(2, 2), ServerMsg::ClimateSync(forecast())],
    );
    let during_transfer = sync.frame(ms(200)).climate.unwrap();
    assert!(during_transfer.weather.is_none());
    assert_eq!(
        during_transfer.lunar_phase_offset_turns,
        initial.lunar_phase_offset_turns
    );
    assert_eq!(during_transfer.virtual_time_ms, 86_391_600);
    receive(&mut sync, &catalog, 200, &[ServerMsg::ClimateSync(next)]);
    let destination = sync.frame(ms(200)).climate.unwrap();
    assert_eq!(destination.virtual_time_ms, during_transfer.virtual_time_ms);
    assert_eq!(destination.weather.unwrap().precipitation_permille, 800);
}

#[test]
fn forecast_replacement_is_continuous_and_reconnect_takes_the_fresh_sample() {
    let catalog = fixture_catalog();
    let mut sync = ClientSync::new();
    receive(
        &mut sync,
        &catalog,
        100,
        &[
            welcome(1, 1),
            begin(1, 1),
            ServerMsg::ClimateSync(forecast()),
        ],
    );
    let previously_shown = sync.frame(ms(200)).climate;
    let recent = ClimateSync {
        revision: 5,
        virtual_time_ms: 86_400_000,
        transition_elapsed_ms: 8_000,
        ..forecast()
    };
    receive(&mut sync, &catalog, 200, &[ServerMsg::ClimateSync(recent)]);
    assert_eq!(sync.frame(ms(200)).climate, previously_shown);
    assert_eq!(
        sync.frame(ms(950))
            .climate
            .unwrap()
            .weather
            .unwrap()
            .precipitation_permille,
        875
    );

    sync.close("Test disconnection");
    assert!(sync.frame(ms(1_000)).climate.is_none());
    sync = ClientSync::new();
    // A fresh lease reestablishes epoch and revision independently of the old one.
    receive(
        &mut sync,
        &catalog,
        1_100,
        &[
            welcome(1, 2),
            begin(1, 1),
            ServerMsg::ClimateSync(forecast()),
        ],
    );
    let reconnected = sync.frame(ms(1_100)).climate.unwrap();
    assert_eq!(reconnected.virtual_time_ms, forecast().virtual_time_ms);
    assert_eq!(reconnected.weather.unwrap().precipitation_permille, 500);
}
