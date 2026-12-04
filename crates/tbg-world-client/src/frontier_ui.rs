//! Shared Ancestral Frontier presentation tokens for the Bevy client.

use bevy::prelude::*;

pub(crate) const DEEP: Color = Color::srgb_u8(0x0b, 0x12, 0x0f);
pub(crate) const SURFACE: Color = Color::srgba_u8(0x14, 0x1e, 0x19, 0xfa);
pub(crate) const CARD: Color = Color::srgb_u8(0x1c, 0x28, 0x21);
pub(crate) const ELEVATED: Color = Color::srgb_u8(0x26, 0x33, 0x2a);
pub(crate) const BORDER: Color = Color::srgb_u8(0x39, 0x46, 0x3a);
pub(crate) const BRONZE: Color = Color::srgb_u8(0x89, 0x70, 0x44);
pub(crate) const GOLD: Color = Color::srgb_u8(0xd8, 0xad, 0x62);
pub(crate) const GOLD_BRIGHT: Color = Color::srgb_u8(0xf4, 0xca, 0x7b);
pub(crate) const IVORY: Color = Color::srgb_u8(0xf1, 0xe8, 0xd6);
pub(crate) const SECONDARY: Color = Color::srgb_u8(0xb5, 0xbc, 0xaf);
pub(crate) const MUTED: Color = Color::srgb_u8(0x9b, 0xa9, 0x9d);
pub(crate) const SELECTED: Color = Color::srgb_u8(0x3b, 0x2c, 0x15);
pub(crate) const SUCCESS: Color = Color::srgb_u8(0x97, 0xcd, 0x84);
pub(crate) const DANGER: Color = Color::srgb_u8(0xf4, 0x8d, 0x80);
pub(crate) const HEALTH: Color = Color::srgb_u8(0xba, 0x46, 0x39);
pub(crate) const MOUNT_HEALTH: Color = Color::srgb_u8(0x43, 0x7c, 0x35);
pub(crate) const EXPERIENCE: Color = Color::srgb_u8(0xe6, 0xaa, 0x42);
pub(crate) const SCRIM: Color = Color::srgba_u8(0x07, 0x0d, 0x09, 0xb8);

pub(crate) const RADIUS: f32 = 12.;
pub(crate) const RADIUS_SMALL: f32 = 6.;
pub(crate) const TEXT_SIZE: f32 = 15.;
pub(crate) const TITLE_SIZE: f32 = 30.;

pub(crate) fn radius() -> BorderRadius {
    BorderRadius::all(px(RADIUS))
}

pub(crate) fn small_radius() -> BorderRadius {
    BorderRadius::all(px(RADIUS_SMALL))
}

pub(crate) fn title_font(assets: &AssetServer) -> Handle<Font> {
    assets.load("ui/fonts/ui_title.ttf")
}
