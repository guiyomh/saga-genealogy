//! Port of gramps/gen/plug/docgen/fontstyle.py.

use super::Rgb;

/// Sans serif font face.
pub const FONT_SANS_SERIF: i64 = 0;
/// Serif font face.
pub const FONT_SERIF: i64 = 1;
/// Monospace font face.
pub const FONT_MONOSPACE: i64 = 2;

/// `FontStyle`: a font face, size, colour, and whether it is italic, bold or underlined. Gramps' 0 and 1 flags are kept as integers, as its style files write them.
#[derive(Debug, Clone, PartialEq)]
pub struct FontStyle {
    pub face: i64,
    /// The size in points; Gramps' reports give integers, the fan chart computes fractional sizes.
    pub size: f64,
    pub italic: i64,
    pub bold: i64,
    pub color: Rgb,
    pub under: i64,
}

impl Default for FontStyle {
    fn default() -> Self {
        FontStyle {
            face: FONT_SERIF,
            size: 12.0,
            italic: 0,
            bold: 0,
            color: (0, 0, 0),
            under: 0,
        }
    }
}

impl FontStyle {
    /// `FontStyle()`.
    pub fn new() -> Self {
        FontStyle::default()
    }

    /// `set(face, size, italic, bold, underline, color)`: each given value.
    pub fn set(
        &mut self,
        face: Option<i64>,
        size: Option<f64>,
        italic: Option<i64>,
        bold: Option<i64>,
        underline: Option<i64>,
        color: Option<Rgb>,
    ) {
        if let Some(face) = face {
            self.set_type_face(face);
        }
        if let Some(size) = size {
            self.set_size(size);
        }
        if let Some(italic) = italic {
            self.set_italic(italic);
        }
        if let Some(bold) = bold {
            self.set_bold(bold);
        }
        if let Some(underline) = underline {
            self.set_underline(underline);
        }
        if let Some(color) = color {
            self.set_color(color);
        }
    }

    pub fn set_italic(&mut self, val: i64) {
        self.italic = val;
    }
    pub fn get_italic(&self) -> i64 {
        self.italic
    }
    pub fn set_bold(&mut self, val: i64) {
        self.bold = val;
    }
    pub fn get_bold(&self) -> i64 {
        self.bold
    }
    pub fn set_color(&mut self, val: Rgb) {
        self.color = val;
    }
    pub fn get_color(&self) -> Rgb {
        self.color
    }
    pub fn set_size(&mut self, val: f64) {
        self.size = val;
    }
    pub fn get_size(&self) -> f64 {
        self.size
    }
    pub fn set_type_face(&mut self, val: i64) {
        self.face = val;
    }
    pub fn get_type_face(&self) -> i64 {
        self.face
    }
    pub fn set_underline(&mut self, val: i64) {
        self.under = val;
    }
    pub fn get_underline(&self) -> i64 {
        self.under
    }
}
