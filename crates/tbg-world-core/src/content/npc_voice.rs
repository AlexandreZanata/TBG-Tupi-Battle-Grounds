//! Optional authored voice identity for residents and farm workers (C014-I02).

use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcGender {
    Female,
    Male,
    Nonbinary,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NpcAgeBand {
    Young,
    Adult,
    Elder,
}

pub(super) fn valid(
    gender: Option<NpcGender>,
    age_band: Option<NpcAgeBand>,
    temperament: Option<&str>,
    voice_profile_id: Option<&str>,
) -> bool {
    match (gender, age_band, temperament, voice_profile_id) {
        (None, None, None, None) => true,
        (Some(_), Some(_), Some(temperament), Some(profile)) => {
            super::valid_key(temperament) && super::valid_key(profile)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c014_i02_legacy_and_complete_casts_are_valid() {
        assert!(valid(None, None, None, None));
        assert!(valid(
            Some(NpcGender::Female),
            Some(NpcAgeBand::Adult),
            Some("steady"),
            Some("resident-explorer-lodge"),
        ));
        assert!(!valid(None, None, None, Some("resident-explorer-lodge")));
        assert!(!valid(
            Some(NpcGender::Male),
            Some(NpcAgeBand::Elder),
            Some("calm"),
            Some("../private"),
        ));
    }
}
