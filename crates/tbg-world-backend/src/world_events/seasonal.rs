//! Seasonal event schedules and presentation metadata pinned to authored revisions.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::error::{BackendError, BackendResult};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonalEvents {
    pub events: Vec<SeasonalDefinition>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonalDefinition {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub schedule: SeasonalSchedule,
    pub affected_regions: Vec<String>,
    pub preparation_seconds: u32,
    pub visual_profile: Option<SeasonalVisual>,
    pub world_boss: Option<SeasonalBoss>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum SeasonalSchedule {
    Manual,
    Fixed {
        starts_at: String,
        duration_days: u8,
    },
    Weekly {
        timezone: String,
        weekday: u8,
        duration_days: u8,
    },
    Monthly {
        timezone: String,
        day: u8,
        duration_days: u8,
    },
    Annual {
        timezone: String,
        month: u8,
        day: u8,
        duration_days: u8,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonalVisual {
    pub id: String,
    pub lighting_rgb: [u8; 3],
    #[serde(default)]
    pub ambient_audio: Option<String>,
    #[serde(default)]
    pub sky_profile: Option<String>,
    #[serde(default)]
    pub decorations: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeasonalBoss {
    pub id: String,
    pub region: String,
}

impl SeasonalEvents {
    pub(crate) fn validate(&self) -> BackendResult<()> {
        let mut ids = BTreeSet::new();
        if self.events.len() <= 16
            && self
                .events
                .iter()
                .all(|event| event.valid() && ids.insert(&event.id))
        {
            return Ok(());
        }
        Err(BackendError::ContentValidation(
            "invalid seasonal event definitions".into(),
        ))
    }
}

impl SeasonalDefinition {
    fn valid(&self) -> bool {
        slug(&self.id)
            && text(&self.name, 56)
            && text(&self.description, 140)
            && (1..=6).contains(&self.affected_regions.len())
            && self.affected_regions.iter().all(|region| slug(region))
            && self.preparation_seconds <= 86_400
            && self.visual_profile.as_ref().is_none_or(|visual| {
                slug(&visual.id)
                    && visual.ambient_audio.as_ref().is_none_or(|id| slug(id))
                    && visual.sky_profile.as_ref().is_none_or(|id| slug(id))
                    && visual.decorations.len() <= 3
                    && visual.decorations.iter().all(|id| slug(id))
            })
            && self
                .world_boss
                .as_ref()
                .is_none_or(|boss| slug(&boss.id) && self.affected_regions.contains(&boss.region))
            && self.schedule.valid()
    }
}

impl SeasonalSchedule {
    fn valid(&self) -> bool {
        let (duration, valid_rule) = match self {
            Self::Manual => return true,
            Self::Fixed {
                starts_at,
                duration_days,
            } => (
                *duration_days,
                starts_at.len() == 20
                    && starts_at.ends_with('Z')
                    && starts_at
                        .bytes()
                        .all(|b| b.is_ascii_digit() || b"-:TZ".contains(&b)),
            ),
            Self::Weekly {
                timezone,
                weekday,
                duration_days,
            } => (*duration_days, zone(timezone) && (1..=7).contains(weekday)),
            Self::Monthly {
                timezone,
                day,
                duration_days,
            } => (*duration_days, zone(timezone) && (1..=31).contains(day)),
            Self::Annual {
                timezone,
                month,
                day,
                duration_days,
            } => {
                let last_days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
                (
                    *duration_days,
                    zone(timezone)
                        && *day > 0
                        && month
                            .checked_sub(1)
                            .and_then(|index| last_days.get(usize::from(index)))
                            .is_some_and(|last| day <= last),
                )
            }
        };
        (1..=30).contains(&duration) && valid_rule
    }
}

fn slug(value: &str) -> bool {
    (1..=48).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_".contains(&b))
}

fn zone(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/_-+".contains(&b))
}

fn text(value: &str, max: usize) -> bool {
    (1..=max).contains(&value.len())
        && !value.chars().any(char::is_control)
        && serde_json::to_string(value).is_ok_and(|json| json.len() <= max + 2)
}
