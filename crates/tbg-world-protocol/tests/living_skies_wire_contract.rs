//! Pin C029-I04 and C007 wire 1.26 bytes, field bounds, and compatibility.

use tbg_world_protocol::{
    ClimateParameters, ClimateSync, HEADER_LEN, MAX_CLIMATE_FRAME, ServerMsg, WireError,
    decode_client, decode_hello, decode_server, encode_server,
};

mod fixtures;

fn sample() -> ClimateSync {
    ClimateSync {
        world_id: 4,
        region_id: 3,
        region_epoch: 2,
        revision: 9,
        virtual_time_ms: 108_000_000,
        day_duration_ms: 5_400_000,
        transition_elapsed_ms: 12_000,
        transition_duration_ms: 30_000,
        current: ClimateParameters {
            temperature_deci_celsius: -27,
            humidity_permille: 814,
            cloud_cover_permille: 615,
            cloud_density_permille: 470,
            precipitation_permille: 250,
            fog_permille: 312,
            visibility_permille: 836,
            wind_direction_turns: 61937,
            wind_speed_cm_s: 630,
            wind_gust_cm_s: 920,
            storm_permille: 15,
            surface_wetness_permille: 382,
        },
        target: ClimateParameters {
            temperature_deci_celsius: 263,
            humidity_permille: 725,
            cloud_cover_permille: 685,
            cloud_density_permille: 524,
            precipitation_permille: 311,
            fog_permille: 287,
            visibility_permille: 745,
            wind_direction_turns: 162,
            wind_speed_cm_s: 710,
            wind_gust_cm_s: 1056,
            storm_permille: 110,
            surface_wetness_permille: 465,
        },
        lunar_phase_offset_turns: 0x8123,
    }
}

#[test]
fn climate_sync_has_exact_bytes_and_rejects_legacy_or_client_direction() {
    let frame = fixtures::section(include_str!("fixtures/v1_34.hex"), "climate_sync");
    let message = ServerMsg::ClimateSync(sample());
    assert_eq!(frame.len() - HEADER_LEN, 66);
    assert_eq!(encode_server(&message).unwrap(), frame);
    assert_eq!(decode_server(&frame), Ok(message));
    assert_eq!(decode_client(&frame), Err(WireError::WrongDirection));

    // The earlier climate frame (1.20) lacked the three-octet lunar offset.
    let mut old_climate = frame[..frame.len() - 3].to_vec();
    old_climate[5] = 20;
    assert_eq!(decode_server(&old_climate), Err(WireError::Version));
    assert_eq!(
        decode_server(&frame[..old_climate.len()]),
        Err(WireError::Truncated)
    );
    let mut old_hello = fixtures::section(include_str!("fixtures/v1.hex"), "hello_min");
    old_hello[5] = 20;
    assert_eq!(decode_hello(&old_hello, &[0; 32]), Err(WireError::Version));
    assert!(matches!(
        decode_server(&fixtures::section(
            include_str!("fixtures/v1_34.hex"),
            "welcome_min"
        )),
        Ok(ServerMsg::Welcome(_))
    ));

    let mut noncanonical = frame;
    noncanonical[HEADER_LEN] |= 0x80;
    noncanonical.insert(HEADER_LEN + 1, 0);
    assert_eq!(decode_server(&noncanonical), Err(WireError::NonCanonical));
}

#[test]
fn climate_bounds_apply_to_encode_and_decode() {
    let weather = ClimateParameters {
        temperature_deci_celsius: -800,
        humidity_permille: 1000,
        cloud_cover_permille: 1000,
        cloud_density_permille: 1000,
        precipitation_permille: 1000,
        fog_permille: 1000,
        visibility_permille: 1000,
        wind_direction_turns: u16::MAX,
        wind_speed_cm_s: 6000,
        wind_gust_cm_s: 6000,
        storm_permille: 1000,
        surface_wetness_permille: 1000,
    };
    let full = ClimateSync {
        world_id: u64::MAX,
        region_id: u64::MAX,
        region_epoch: u64::MAX,
        revision: u64::MAX,
        virtual_time_ms: u64::MAX,
        day_duration_ms: 604_800_000,
        transition_elapsed_ms: 600_000,
        transition_duration_ms: 600_000,
        current: weather,
        target: weather,
        lunar_phase_offset_turns: u16::MAX,
    };
    let valid = ServerMsg::ClimateSync(full);
    let mut frame = encode_server(&valid).unwrap();
    assert_eq!(frame.len(), MAX_CLIMATE_FRAME);
    assert_eq!(decode_server(&frame), Ok(valid));
    frame.push(0);
    assert_eq!(decode_server(&frame), Err(WireError::Oversized));

    let cases: &[(fn(&mut ClimateSync), WireError)] = &[
        (|sample| sample.region_epoch = 0, WireError::InvalidIdentity),
        (
            |sample| sample.day_duration_ms = 59_999,
            WireError::InvalidClimate,
        ),
        (
            |sample| sample.transition_duration_ms = 0,
            WireError::InvalidClimate,
        ),
        (
            |sample| sample.transition_elapsed_ms += 1,
            WireError::InvalidClimate,
        ),
        (
            |sample| sample.target.fog_permille = 1001,
            WireError::InvalidClimate,
        ),
        (
            |sample| sample.current.temperature_deci_celsius = -801,
            WireError::InvalidClimate,
        ),
        (
            |sample| sample.current.wind_gust_cm_s = 5999,
            WireError::InvalidClimate,
        ),
    ];
    for (change, error) in cases {
        let mut invalid = full;
        change(&mut invalid);
        assert_eq!(encode_server(&ServerMsg::ClimateSync(invalid)), Err(*error));
        let mut invalid_frame = frame[..HEADER_LEN].to_vec();
        let mut scratch = [0; MAX_CLIMATE_FRAME];
        invalid_frame.extend_from_slice(postcard::to_slice(&invalid, &mut scratch).unwrap());
        assert_eq!(decode_server(&invalid_frame), Err(*error));
    }
}
