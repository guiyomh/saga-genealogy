//! The colours and sizes of the mockups (direction A + B: B's airy style, fir green on a light grey-green).

use gpui::App;
use gpui_component::Theme;
use saga_model::person::Gender;

use crate::ui::fonts;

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
/// Men, in lists and trees: slate, rather than Gramps' blue.
pub const MALE: u32 = 0x56627a;
/// Women: terracotta, rather than Gramps' pink.
pub const FEMALE: u32 = 0xb26b45;
/// Another gender: plum.
pub const OTHER: u32 = 0x7b6896;
/// A deletion's link ("Delete Person…", "Delete Family…"): the orange red of "no source".
pub const DANGER: u32 = 0xc2410c;

/// The colour of a person's gender mark.
pub fn gender_color(gender: Gender) -> u32 {
    match gender {
        Gender::Male => MALE,
        Gender::Female => FEMALE,
        Gender::Other => OTHER,
        Gender::Unknown => MUTED,
    }
}

/// The fill and border of a person's box in the tree, Saga's palette in place of Gramps' `colors.*` preferences (see `port/notes.md`, M7): a light tint of the gender's colour, with that colour as border while the person is alive and a dark one after.
pub fn tree_box(alive: bool, gender: Gender) -> (u32, u32) {
    let fill = match gender {
        Gender::Male => 0xe2e6ee,
        Gender::Female => 0xf5e6da,
        Gender::Other => 0xebe5f1,
        Gender::Unknown => 0xe9ebe6,
    };
    let border = if alive {
        gender_color(gender)
    } else {
        0x3a423e
    };
    (fill, border)
}

/// The icon of a gender, for men and women.
pub fn gender_icon(gender: Gender) -> Option<&'static str> {
    match gender {
        Gender::Male => Some("male"),
        Gender::Female => Some("female"),
        Gender::Other | Gender::Unknown => None,
    }
}

/// Apply Saga's font to gpui-component's theme.
pub fn apply(cx: &mut App) {
    let theme = Theme::global_mut(cx);
    theme.font_family = fonts::TEXT.into();
}
