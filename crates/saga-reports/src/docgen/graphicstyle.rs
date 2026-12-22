//! Port of gramps/gen/plug/docgen/graphicstyle.py.

use super::Rgb;

pub const SOLID: i64 = 0;
pub const DASHED: i64 = 1;
pub const DOTTED: i64 = 2;

/// `line_style_names`.
pub const LINE_STYLE_NAMES: [&str; 3] = ["solid", "dashed", "dotted"];

/// `_DASH_ARRAY`.
const DASH_ARRAY: [[i64; 2]; 3] = [[1, 0], [2, 4], [1, 2]];

/// `get_line_style_by_name`: the dash array of a style name, solid for an unknown name.
pub fn get_line_style_by_name(style_name: &str) -> [i64; 2] {
    let which = LINE_STYLE_NAMES
        .iter()
        .position(|name| *name == style_name)
        .unwrap_or(0);
    DASH_ARRAY[which]
}

/// `GraphicsStyle`: the style of a drawn shape: its paragraph style for text, shadow, line width and style, colours.
#[derive(Debug, Clone, PartialEq)]
pub struct GraphicsStyle {
    pub para_name: String,
    pub shadow: i64,
    pub shadow_space: f64,
    pub color: Rgb,
    pub fill_color: Rgb,
    pub lwidth: f64,
    pub lstyle: i64,
    pub description: String,
}

impl Default for GraphicsStyle {
    fn default() -> Self {
        GraphicsStyle {
            para_name: String::new(),
            shadow: 0,
            shadow_space: 0.2,
            lwidth: 0.5,
            color: (0, 0, 0),
            fill_color: (255, 255, 255),
            lstyle: SOLID,
            description: String::new(),
        }
    }
}

impl GraphicsStyle {
    pub fn new() -> Self {
        GraphicsStyle::default()
    }
    pub fn set_description(&mut self, text: &str) {
        self.description = text.to_owned();
    }
    pub fn get_description(&self) -> &str {
        &self.description
    }
    pub fn set_line_width(&mut self, val: f64) {
        self.lwidth = val;
    }
    pub fn get_line_width(&self) -> f64 {
        self.lwidth
    }
    pub fn get_line_style(&self) -> i64 {
        self.lstyle
    }
    pub fn set_line_style(&mut self, val: i64) {
        self.lstyle = val;
    }
    /// `get_dash_style(val)`: the dash array of `val`, or of the style's line style; solid when out of range.
    pub fn get_dash_style(&self, val: Option<i64>) -> [i64; 2] {
        let val = val.unwrap_or(self.lstyle);
        usize::try_from(val)
            .ok()
            .and_then(|i| DASH_ARRAY.get(i))
            .copied()
            .unwrap_or(DASH_ARRAY[0])
    }
    /// `get_dash_style_name(val)`.
    pub fn get_dash_style_name(&self, val: Option<i64>) -> &'static str {
        let val = val.unwrap_or(self.lstyle);
        usize::try_from(val)
            .ok()
            .and_then(|i| LINE_STYLE_NAMES.get(i))
            .copied()
            .unwrap_or(LINE_STYLE_NAMES[0])
    }
    pub fn set_paragraph_style(&mut self, val: &str) {
        self.para_name = val.to_owned();
    }
    /// `set_shadow(val, space=0.2)`.
    pub fn set_shadow(&mut self, val: i64, space: f64) {
        self.shadow = val;
        self.shadow_space = space;
    }
    pub fn get_shadow_space(&self) -> f64 {
        self.shadow_space
    }
    pub fn set_color(&mut self, val: Rgb) {
        self.color = val;
    }
    pub fn set_fill_color(&mut self, val: Rgb) {
        self.fill_color = val;
    }
    pub fn get_paragraph_style(&self) -> &str {
        &self.para_name
    }
    pub fn get_shadow(&self) -> i64 {
        self.shadow
    }
    pub fn get_color(&self) -> Rgb {
        self.color
    }
    pub fn get_fill_color(&self) -> Rgb {
        self.fill_color
    }
}
