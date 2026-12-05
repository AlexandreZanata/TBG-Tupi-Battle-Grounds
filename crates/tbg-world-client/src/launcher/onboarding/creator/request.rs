//! The appearance fields the creator adds to account requests (ADR-0047): `onboard` for a new
//! explorer and `identity` for an existing one. Every key read from the creator is chosen here.

use super::state::Creator;
use crate::appearance::catalog::catalog;

/// Legacy look sent for presets that have no baked roster human of their own.
const LEGACY_FALLBACK: &str = "human_base";

/// `appearance` keeps the legacy roster id older servers expect (the preset's legacy look, else
/// `human_base`); `identity` is the recipe from [`identity`]. `None` when the draft does not
/// validate, which the creator never produces.
pub(in crate::launcher) fn onboard_fields(
    creator: &Creator,
) -> Option<[(&'static str, String); 2]> {
    let identity = identity(creator)?;
    let legacy = catalog()
        .presets
        .get(usize::from(creator.recipe().preset))
        .and_then(|preset| preset.legacy_appearance.as_deref())
        .unwrap_or(LEGACY_FALLBACK);
    Some([("appearance", legacy.to_owned()), ("identity", identity)])
}

/// The draft as the `identity` value of `onboard` and of the one-time `identity` action: 96
/// lowercase hex digits, only for a recipe the shipped catalog accepts.
pub(in crate::launcher) fn identity(creator: &Creator) -> Option<String> {
    let recipe = creator.recipe();
    recipe.validate(&catalog().limits()).ok()?;
    Some(recipe.to_hex())
}
