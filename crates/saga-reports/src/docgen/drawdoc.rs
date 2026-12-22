//! Port of gramps/gen/plug/docgen/drawdoc.py.
//!
//! Deviation (`port/notes.md`, M8): Gramps measures strings with the tables of `fontscale.py`; here [`DrawDoc::string_width`] has no default, and each document measures with its own fonts (`saga-chart`'s for Saga's).

use super::basedoc::Doc;
use super::fontstyle::FontStyle;
use super::textdoc::IndexMark;

/// `DrawDoc`: what a drawn report draws, in centimetres.
pub trait DrawDoc: Doc {
    fn start_page(&mut self);
    fn end_page(&mut self);

    /// `get_usable_width`: the paper's width less its left and right margins.
    fn get_usable_width(&self) -> f64 {
        let paper = self
            .base()
            .paper
            .as_ref()
            .expect("a drawing document has a paper");
        paper.get_size().get_width() - (paper.get_right_margin() + paper.get_left_margin())
    }

    /// `get_usable_height`.
    fn get_usable_height(&self) -> f64 {
        let paper = self
            .base()
            .paper
            .as_ref()
            .expect("a drawing document has a paper");
        paper.get_size().get_height() - (paper.get_top_margin() + paper.get_bottom_margin())
    }

    /// `string_width(fontstyle, text)`, in points.
    fn string_width(&self, fontstyle: &FontStyle, text: &str) -> f64;

    /// `string_multiline_width`: the widest of the lines.
    fn string_multiline_width(&self, fontstyle: &FontStyle, text: &str) -> f64 {
        text.lines()
            .map(|line| self.string_width(fontstyle, line))
            .fold(0.0, f64::max)
    }

    fn draw_path(&mut self, style: &str, path: &[(f64, f64)]);
    #[allow(clippy::too_many_arguments)]
    fn draw_box(
        &mut self,
        style: &str,
        text: &str,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        mark: Option<&IndexMark>,
    );
    fn draw_text(&mut self, style: &str, text: &str, x1: f64, y1: f64, mark: Option<&IndexMark>);
    fn center_text(&mut self, style: &str, text: &str, x1: f64, y1: f64, mark: Option<&IndexMark>);
    /// `rotate_text(style, text, x, y, angle, mark=None)`: `text` is a list of lines.
    #[allow(clippy::too_many_arguments)]
    fn rotate_text(
        &mut self,
        style: &str,
        text: &[String],
        x: f64,
        y: f64,
        angle: f64,
        mark: Option<&IndexMark>,
    );
    fn draw_line(&mut self, style: &str, x1: f64, y1: f64, x2: f64, y2: f64);
}
