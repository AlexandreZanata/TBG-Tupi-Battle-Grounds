//! Applies the resolved quality configuration to decorative vegetation.

use super::graphics::Detail;

/// Static range and density change once on region entry or a detail selection.
pub(in crate::game) fn dress(
    detail: Detail,
    placements: &mut Vec<crate::scenery::statics::Placement>,
) {
    let configuration = detail.configuration();
    placements.retain_mut(|p| {
        let Some(range) = &mut p.presentation.visible_until else {
            return true;
        };
        *range *= configuration.vegetation_distance;
        // Thinning only applies to short-range walk-through cover without a shadow.
        if !p.presentation.shadows && configuration.cover_skip_quarters > 0 {
            let at = p.transform.translation;
            let hash = at.x.to_bits().wrapping_mul(0x9e3779b9) ^ at.z.to_bits().rotate_left(11);
            return hash % 4 >= u32::from(configuration.cover_skip_quarters);
        }
        true
    });
}
