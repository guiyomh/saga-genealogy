//! The colours and sizes of the mockups (direction A + B: B's airy style, fir green on a light grey-green).

use gpui::App;
use gpui_component::Theme;

use crate::fonts;

/// The window background.
pub const BG: u32 = 0xf4f5f2;
/// Panels and cards.
pub const PANEL: u32 = 0xffffff;
/// The accent: fir green.
pub const ACCENT: u32 = 0x0f6a62;
/// A light tint of the accent, for the selected row.
pub const ACCENT_TINT: u32 = 0xdcebe8;
/// Hover background.
pub const HOVER: u32 = 0xeef2ee;
/// Body text.
pub const INK: u32 = 0x1d2521;
/// Secondary text.
pub const MUTED: u32 = 0x6b7570;
/// Lines and borders.
pub const LINE: u32 = 0xdfe3de;
/// Men, in lists and trees.
pub const MALE: u32 = 0x3b6ea8;
/// Women.
pub const FEMALE: u32 = 0xa8456b;

/// The colour of a person's gender mark.
pub fn gender_color(gender: i64) -> u32 {
    match gender {
        1 => MALE,
        0 => FEMALE,
        _ => MUTED,
    }
}

/// Apply Saga's font to gpui-component's theme.
pub fn apply(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.font_family = fonts::TEXT.into();
}
