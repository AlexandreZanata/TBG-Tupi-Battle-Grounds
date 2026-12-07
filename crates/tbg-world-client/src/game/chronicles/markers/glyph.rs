//! The wire marker values as glyphs (`ADR-0067` §6, P-06): `1` grey `?` in progress, `2` blue `!`
//! side quest, `3` red `!` perilous, `4` gold `!` campaign, `5` gold `?` ready, `6` green check
//! done, `0` nothing. Shared by the world badges and the map marks.

use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::game) struct Glyph {
    pub text: &'static str,
    pub color: Color,
}

const GREY: Color = Color::srgb(0.70, 0.70, 0.68);
const BLUE: Color = Color::srgb(0.38, 0.66, 1.0);
const RED: Color = Color::srgb(0.96, 0.30, 0.24);
const GOLD: Color = Color::srgb(1.0, 0.80, 0.26);
const GREEN: Color = Color::srgb(0.42, 0.88, 0.46);

pub(in crate::game) fn glyph(marker: u8) -> Option<Glyph> {
    let (text, color) = match marker {
        1 => ("?", GREY),
        2 => ("!", BLUE),
        3 => ("!", RED),
        4 => ("!", GOLD),
        5 => ("?", GOLD),
        6 => ("✓", GREEN),
        _ => return None,
    };
    Some(Glyph { text, color })
}

/// Which of two markers wins a slot when the pool is full: ready, then campaign, perilous, side,
/// done and in progress last.
pub(in crate::game) fn priority(marker: u8) -> u8 {
    match marker {
        5 => 0,
        4 => 1,
        3 => 2,
        2 => 3,
        6 => 4,
        _ => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR-0067 §6: every wire marker value maps to its glyph and colour; 0 and unknown clear it.
    #[test]
    fn adr0067_wire_markers_map_to_glyphs() {
        assert_eq!(glyph(0), None);
        assert_eq!(glyph(7), None);
        assert_eq!(glyph(1).map(|g| g.text), Some("?"));
        assert_eq!(glyph(2).map(|g| (g.text, g.color)), Some(("!", BLUE)));
        assert_eq!(glyph(3).map(|g| (g.text, g.color)), Some(("!", RED)));
        assert_eq!(glyph(4).map(|g| (g.text, g.color)), Some(("!", GOLD)));
        assert_eq!(glyph(5).map(|g| (g.text, g.color)), Some(("?", GOLD)));
        assert_eq!(glyph(6).map(|g| (g.text, g.color)), Some(("✓", GREEN)));
        assert!(priority(5) < priority(4) && priority(4) < priority(1));
    }
}
