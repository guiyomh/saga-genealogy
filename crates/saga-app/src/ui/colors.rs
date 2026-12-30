//! Colours that the pages use beside those of the theme.

pub(crate) const SUBTLE: u32 = 0xf7f8f6;
pub(crate) const RULE: u32 = 0xe3e6e2;
pub(crate) const TEXT_2: u32 = 0x3d474f;
pub(crate) const MUTED_2: u32 = 0x5d6670;
pub(crate) const PARTIAL: u32 = 0xd39b3a;
pub(crate) const NONE: u32 = 0xc2410c;
pub(crate) const NONE_TEXT: u32 = 0x9a3412;
pub(crate) const CHIP_BORDER: u32 = 0xb7d6cf;
pub(crate) const CHIP_TEXT: u32 = 0x0b4f49;
pub(crate) const BAR_OFF: u32 = 0xe3e6e2;
pub(crate) const PRIVATE: u32 = 0x9a5a12;

/// A colour of `#RRGGBB` or `#RRRRGGGGBBBB`.
pub fn parse_color(text: &str) -> Option<u32> {
    let digits = text.trim().trim_start_matches('#');
    let channel = |i: usize, width: usize| {
        u32::from_str_radix(digits.get(i * width..i * width + 2)?, 16).ok()
    };
    let width = match digits.len() {
        6 => 2,
        12 => 4,
        _ => return None,
    };
    Some((channel(0, width)? << 16) | (channel(1, width)? << 8) | channel(2, width)?)
}
/// The border and the ground of a zone where a photo is dropped.
pub(crate) const ZONE_BORDER: u32 = 0x9fb8b2;
pub(crate) const ZONE: u32 = 0xe8f1ef;
