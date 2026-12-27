//! The style model and the document interfaces of reports: port of gramps/gen/plug/docgen/.
//!
//! `fontscale.py` (approximate string widths) and `treedoc.py` (LaTeX tree output) are not ported: Saga measures text with the real fonts in `saga-chart`, and no report of Gramps 6.0.8 uses `treedoc` (`port/notes.md`, M8). `graphdoc.py`'s `GVDoc` comes with the graph reports.

pub mod asciidoc;
pub mod basedoc;
pub mod docbackend;
pub mod drawdoc;
pub mod fontstyle;
pub mod format;
pub mod graphdoc;
pub mod graphicstyle;
pub mod htmldoc;
pub mod paperstyle;
pub mod paragraphstyle;
pub mod pdfdoc;
pub mod recording;
pub mod replay;
pub mod stylesheet;
pub mod tablestyle;
pub mod textdoc;

pub use basedoc::{BaseDoc, Doc};
pub use drawdoc::DrawDoc;
pub use fontstyle::{FONT_MONOSPACE, FONT_SANS_SERIF, FONT_SERIF, FontStyle};
pub use format::DocFormat;
pub use graphicstyle::{DASHED, DOTTED, GraphicsStyle, SOLID};
pub use paperstyle::{PAPER_LANDSCAPE, PAPER_PORTRAIT, PaperSize, PaperStyle};
pub use paragraphstyle::{
    PARA_ALIGN_CENTER, PARA_ALIGN_JUSTIFY, PARA_ALIGN_LEFT, PARA_ALIGN_RIGHT, ParaSet,
    ParagraphStyle,
};
pub use stylesheet::{StyleSheet, StyleSheetList};
pub use tablestyle::{TableCellStyle, TableStyle};
pub use textdoc::{
    INDEX_TYPE_ALP, INDEX_TYPE_TOC, IndexMark, LOCAL_HYPERLINK, LOCAL_TARGET, TextDoc, URL_PATTERN,
};

/// An RGB colour, as Gramps' style tuples hold it.
pub type Rgb = (u8, u8, u8);
