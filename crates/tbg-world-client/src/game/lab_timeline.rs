//! Pose Lab `--timeline`: a scripted sequence of clip, gait and stroke changes, so a whole
//! transition (rest to aim, aim to shot, reload to rest, rest to run...) can be traced frame by frame.

use super::ik::{Gait, WeaponStroke};

/// What one timeline entry sets from its start time on.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::game) enum Action {
    /// Play this animation clip.
    Clip(String),
    /// Move the rest carry as this gait does (`idle`, `walk`, `run`).
    Gait(Gait),
    /// Hold a stroke; `to` ramps the phase across the entry's span.
    Stroke {
        kind: StrokeKind,
        from: f32,
        to: f32,
    },
    /// Let go of the stroke: the rider fades to rest.
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) enum StrokeKind {
    Aim,
    Release,
    Reload,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub at: f32,
    action: Action,
}

/// `--timeline "0:clip=idle,1.0:aim:2,1.6:release:0..1,2.0:reload:0..1,2.6:rest,3:gait=run,3:clip=run"`.
/// Entries may share a time and need not be ordered.
pub(crate) fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let mut out = Vec::new();
    for item in text.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        let (at, action) = item
            .split_once(':')
            .ok_or_else(|| format!("timeline entry `{item}` needs TIME:ACTION"))?;
        let at: f32 = at
            .trim()
            .parse()
            .map_err(|_| format!("timeline time `{at}` is not a number"))?;
        out.push(Entry {
            at,
            action: parse_action(action.trim())?,
        });
    }
    out.sort_by(|a, b| a.at.total_cmp(&b.at));
    Ok(out)
}

fn parse_action(text: &str) -> Result<Action, String> {
    if text == "rest" {
        return Ok(Action::Rest);
    }
    if let Some(name) = text.strip_prefix("clip=") {
        return Ok(Action::Clip(name.to_owned()));
    }
    if let Some(name) = text.strip_prefix("gait=") {
        return Ok(Action::Gait(match name {
            "idle" => Gait::default(),
            "walk" => Gait {
                moving: 1.0,
                run: 0.0,
                phase: 0.0,
            },
            "run" => Gait {
                moving: 1.0,
                run: 1.0,
                phase: 0.0,
            },
            _ => return Err(format!("unknown gait `{name}`")),
        }));
    }
    let (kind, value) = text
        .split_once(':')
        .ok_or_else(|| format!("unknown timeline action `{text}`"))?;
    let kind = match kind {
        "aim" => StrokeKind::Aim,
        "release" => StrokeKind::Release,
        "reload" => StrokeKind::Reload,
        _ => return Err(format!("unknown timeline action `{text}`")),
    };
    let number = |v: &str| {
        v.trim()
            .parse::<f32>()
            .map_err(|_| format!("`{v}` is not a number"))
    };
    let (from, to) = match value.split_once("..") {
        Some((a, b)) => (number(a)?, number(b)?),
        None => (number(value)?, number(value)?),
    };
    Ok(Action::Stroke { kind, from, to })
}

/// The state the timeline asks for at one instant.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::game) struct Sample {
    pub clip: Option<String>,
    pub gait: Option<Gait>,
    /// `None` while at rest; the stroke is `Some` from its entry until a `rest` entry.
    pub stroke: Option<WeaponStroke>,
}

/// The clip requested by the timeline at `t`, if any.
pub(crate) fn clip_at(entries: &[Entry], t: f32) -> Option<String> {
    at(entries, t).clip
}

/// The state at `t`: the latest entry of each kind that started, ramped across its span.
pub(in crate::game) fn at(entries: &[Entry], t: f32) -> Sample {
    let mut sample = Sample::default();
    for (index, entry) in entries.iter().enumerate() {
        if entry.at > t {
            break;
        }
        match &entry.action {
            Action::Clip(name) => sample.clip = Some(name.clone()),
            Action::Gait(gait) => sample.gait = Some(*gait),
            Action::Rest => sample.stroke = None,
            Action::Stroke { kind, from, to } => {
                let end = entries.get(index + 1).map_or(entry.at, |next| next.at);
                let span = (end - entry.at).max(1e-4);
                let k = ((t - entry.at) / span).clamp(0.0, 1.0);
                let phase = from + (to - from) * k;
                sample.stroke = Some(match kind {
                    StrokeKind::Aim => WeaponStroke::Aim(phase.max(0.0)),
                    StrokeKind::Release => WeaponStroke::Release(phase.clamp(0.0, 1.0)),
                    StrokeKind::Reload => WeaponStroke::Reload(phase.clamp(0.0, 1.0)),
                });
            }
        }
    }
    sample
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stroke_ramps_until_the_next_entry_and_rest_lets_go() {
        let t = parse("0:clip=idle,1:release:0..1,2:rest").unwrap();
        assert_eq!(at(&t, 0.5).stroke, None);
        assert_eq!(at(&t, 1.5).stroke, Some(WeaponStroke::Release(0.5)));
        assert_eq!(at(&t, 2.5).stroke, None);
        assert_eq!(at(&t, 2.5).clip.as_deref(), Some("idle"));
    }

    #[test]
    fn bad_entries_are_refused() {
        assert!(parse("1:fly").is_err());
        assert!(parse("x:rest").is_err());
        assert!(parse("1:gait=sprint").is_err());
    }
}
