//! Port of gramps/gen/plug/docgen/paperstyle.py.

use crate::trc;

pub const PAPER_PORTRAIT: i64 = 0;
pub const PAPER_LANDSCAPE: i64 = 1;

/// `PaperSize`: a paper's name and size in centimetres, and the translated name of the three Gramps translates.
#[derive(Debug, Clone, PartialEq)]
pub struct PaperSize {
    pub name: String,
    pub height: f64,
    pub width: f64,
    pub trans_pname: Option<String>,
}

impl PaperSize {
    /// `PaperSize(name, height, width)`.
    pub fn new(name: &str, height: f64, width: f64) -> Self {
        let trans_pname = match name {
            "Letter" => Some(trc("Letter", "paper size")),
            "Legal" => Some(trc("Legal", "paper size")),
            "Custom Size" => Some(trc("Custom Size", "")),
            _ => None,
        };
        PaperSize {
            name: name.to_owned(),
            height,
            width,
            trans_pname,
        }
    }
    pub fn get_name(&self) -> &str {
        &self.name
    }
    pub fn get_height(&self) -> f64 {
        self.height
    }
    pub fn set_height(&mut self, height: f64) {
        self.height = height;
    }
    pub fn get_width(&self) -> f64 {
        self.width
    }
    pub fn set_width(&mut self, width: f64) {
        self.width = width;
    }
    pub fn get_height_inches(&self) -> f64 {
        self.height / 2.54
    }
    pub fn get_width_inches(&self) -> f64 {
        self.width / 2.54
    }
}

/// `PaperStyle`: a paper size turned to the orientation, and the margins in centimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct PaperStyle {
    size: PaperSize,
    orientation: i64,
    lmargin: f64,
    rmargin: f64,
    tmargin: f64,
    bmargin: f64,
}

impl PaperStyle {
    /// `PaperStyle(size, orientation, lmargin, rmargin, tmargin, bmargin)`: Gramps' default margins are 2.54.
    pub fn new(
        size: &PaperSize,
        orientation: i64,
        lmargin: f64,
        rmargin: f64,
        tmargin: f64,
        bmargin: f64,
    ) -> Self {
        let size = if orientation == PAPER_PORTRAIT {
            PaperSize::new(size.get_name(), size.get_height(), size.get_width())
        } else {
            PaperSize::new(size.get_name(), size.get_width(), size.get_height())
        };
        PaperStyle {
            size,
            orientation,
            lmargin,
            rmargin,
            tmargin,
            bmargin,
        }
    }
    pub fn get_size(&self) -> &PaperSize {
        &self.size
    }
    pub fn get_orientation(&self) -> i64 {
        self.orientation
    }
    pub fn get_usable_width(&self) -> f64 {
        self.size.get_width() - (self.rmargin + self.lmargin)
    }
    pub fn get_usable_height(&self) -> f64 {
        self.size.get_height() - (self.tmargin + self.bmargin)
    }
    pub fn get_right_margin(&self) -> f64 {
        self.rmargin
    }
    pub fn get_left_margin(&self) -> f64 {
        self.lmargin
    }
    pub fn get_top_margin(&self) -> f64 {
        self.tmargin
    }
    pub fn get_bottom_margin(&self) -> f64 {
        self.bmargin
    }
}
