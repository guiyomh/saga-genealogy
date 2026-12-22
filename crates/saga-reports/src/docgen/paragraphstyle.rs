//! Port of gramps/gen/plug/docgen/paragraphstyle.py.

use super::Rgb;
use super::fontstyle::FontStyle;

pub const PARA_ALIGN_CENTER: i64 = 0;
pub const PARA_ALIGN_LEFT: i64 = 1;
pub const PARA_ALIGN_RIGHT: i64 = 2;
pub const PARA_ALIGN_JUSTIFY: i64 = 3;

/// `ParagraphStyle`: a font, margins and indents in centimetres, alignment, borders, padding, background, header level and tab stops. `ParagraphStyle(source)` is `clone`.
#[derive(Debug, Clone, PartialEq)]
pub struct ParagraphStyle {
    pub font: FontStyle,
    pub rmargin: f64,
    pub lmargin: f64,
    pub first_indent: f64,
    pub tmargin: f64,
    pub bmargin: f64,
    pub align: i64,
    pub level: i64,
    pub top_border: i64,
    pub bottom_border: i64,
    pub right_border: i64,
    pub left_border: i64,
    pub pad: f64,
    pub bgcolor: Rgb,
    pub description: String,
    pub tabs: Vec<f64>,
}

impl Default for ParagraphStyle {
    fn default() -> Self {
        ParagraphStyle {
            font: FontStyle::default(),
            rmargin: 0.0,
            lmargin: 0.0,
            first_indent: 0.0,
            tmargin: 0.0,
            bmargin: 0.0,
            align: PARA_ALIGN_LEFT,
            level: 0,
            top_border: 0,
            bottom_border: 0,
            right_border: 0,
            left_border: 0,
            pad: 0.0,
            bgcolor: (255, 255, 255),
            description: String::new(),
            tabs: Vec::new(),
        }
    }
}

impl ParagraphStyle {
    /// `ParagraphStyle()`.
    pub fn new() -> Self {
        ParagraphStyle::default()
    }

    pub fn set_description(&mut self, text: &str) {
        self.description = text.to_owned();
    }
    pub fn get_description(&self) -> &str {
        &self.description
    }
    pub fn set_header_level(&mut self, level: i64) {
        self.level = level;
    }
    pub fn get_header_level(&self) -> i64 {
        self.level
    }
    /// `set_font`: a copy of `font`.
    pub fn set_font(&mut self, font: &FontStyle) {
        self.font = font.clone();
    }
    pub fn get_font(&self) -> &FontStyle {
        &self.font
    }
    /// The font, to change it in place, as Gramps' `get_font()` returns the style's own font.
    pub fn font_mut(&mut self) -> &mut FontStyle {
        &mut self.font
    }
    pub fn set_padding(&mut self, val: f64) {
        self.pad = val;
    }
    pub fn get_padding(&self) -> f64 {
        self.pad
    }
    pub fn set_top_border(&mut self, val: i64) {
        self.top_border = val;
    }
    pub fn get_top_border(&self) -> i64 {
        self.top_border
    }
    pub fn set_bottom_border(&mut self, val: i64) {
        self.bottom_border = val;
    }
    pub fn get_bottom_border(&self) -> i64 {
        self.bottom_border
    }
    pub fn set_left_border(&mut self, val: i64) {
        self.left_border = val;
    }
    pub fn get_left_border(&self) -> i64 {
        self.left_border
    }
    pub fn set_right_border(&mut self, val: i64) {
        self.right_border = val;
    }
    pub fn get_right_border(&self) -> i64 {
        self.right_border
    }
    pub fn get_background_color(&self) -> Rgb {
        self.bgcolor
    }
    pub fn set_background_color(&mut self, color: Rgb) {
        self.bgcolor = color;
    }
    pub fn set_alignment(&mut self, align: i64) {
        self.align = align;
    }
    pub fn get_alignment(&self) -> i64 {
        self.align
    }
    /// `get_alignment_text`.
    pub fn get_alignment_text(&self) -> &'static str {
        match self.align {
            PARA_ALIGN_LEFT => "left",
            PARA_ALIGN_CENTER => "center",
            PARA_ALIGN_RIGHT => "right",
            PARA_ALIGN_JUSTIFY => "justify",
            _ => "unknown",
        }
    }
    pub fn set_left_margin(&mut self, value: f64) {
        self.lmargin = value;
    }
    pub fn set_right_margin(&mut self, value: f64) {
        self.rmargin = value;
    }
    pub fn set_first_indent(&mut self, value: f64) {
        self.first_indent = value;
    }
    pub fn set_top_margin(&mut self, value: f64) {
        self.tmargin = value;
    }
    pub fn set_bottom_margin(&mut self, value: f64) {
        self.bmargin = value;
    }
    pub fn get_left_margin(&self) -> f64 {
        self.lmargin
    }
    pub fn get_right_margin(&self) -> f64 {
        self.rmargin
    }
    pub fn get_first_indent(&self) -> f64 {
        self.first_indent
    }
    pub fn get_top_margin(&self) -> f64 {
        self.tmargin
    }
    pub fn get_bottom_margin(&self) -> f64 {
        self.bmargin
    }
    pub fn set_tabs(&mut self, tab_stops: Vec<f64>) {
        self.tabs = tab_stops;
    }
    pub fn get_tabs(&self) -> &[f64] {
        &self.tabs
    }
}

/// The keyword arguments of `ParagraphStyle.set`.
#[derive(Debug, Clone, Default)]
pub struct ParaSet {
    pub rmargin: Option<f64>,
    pub lmargin: Option<f64>,
    pub first_indent: Option<f64>,
    pub tmargin: Option<f64>,
    pub bmargin: Option<f64>,
    pub align: Option<i64>,
    pub tborder: Option<i64>,
    pub bborder: Option<i64>,
    pub rborder: Option<i64>,
    pub lborder: Option<i64>,
    pub pad: Option<f64>,
    pub bgcolor: Option<Rgb>,
    pub font: Option<FontStyle>,
}

impl ParagraphStyle {
    /// `set(**kwargs)`, in Gramps' order.
    pub fn set(&mut self, args: ParaSet) {
        if let Some(font) = args.font {
            self.font = font;
        }
        if let Some(pad) = args.pad {
            self.set_padding(pad);
        }
        if let Some(v) = args.tborder {
            self.set_top_border(v);
        }
        if let Some(v) = args.bborder {
            self.set_bottom_border(v);
        }
        if let Some(v) = args.rborder {
            self.set_right_border(v);
        }
        if let Some(v) = args.lborder {
            self.set_left_border(v);
        }
        if let Some(v) = args.bgcolor {
            self.set_background_color(v);
        }
        if let Some(v) = args.align {
            self.set_alignment(v);
        }
        if let Some(v) = args.rmargin {
            self.set_right_margin(v);
        }
        if let Some(v) = args.lmargin {
            self.set_left_margin(v);
        }
        if let Some(v) = args.first_indent {
            self.set_first_indent(v);
        }
        if let Some(v) = args.tmargin {
            self.set_top_margin(v);
        }
        if let Some(v) = args.bmargin {
            self.set_bottom_margin(v);
        }
    }
}
