//! The appearance fields the creator adds to the `onboard` request (ADR-0044). The account
//! contract is still settling, so every key it reads from the creator is chosen here.

use super::state::Creator;
use crate::appearance::catalog::catalog;

/// Legacy look sent for presets that have no baked roster human of their own.
const LEGACY_FALLBACK: &str = "human_base";

/// `appearance` keeps the legacy roster id older servers expect (the preset's legacy look, else
/// `human_base`); `identity` is the recipe as 96 lowercase hex digits. `None` when the draft
/// does not validate, which the creator never produces.
pub(in crate::launcher) fn onboard_fields(
    creator: &Creator,
) -> Option<[(&'static str, String); 2]> {
    let recipe = creator.recipe();
    recipe.validate(&catalog().limits()).ok()?;
    let legacy = catalog()
        .presets
        .get(usize::from(recipe.preset))
        .and_then(|preset| preset.legacy_appearance.as_deref())
        .unwrap_or(LEGACY_FALLBACK);
    Some([
        ("appearance", legacy.to_owned()),
        ("identity", recipe.to_hex()),
    ])
}
