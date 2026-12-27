//! The text reports: port of gramps/plugins/textreport/.
//!
//! Each report writes Gramps' sequence of `TextDoc` calls into any [`TextDoc`](crate::docgen::TextDoc): plain text (`docgen::asciidoc`), HTML (`docgen::htmldoc`) or PDF (`docgen::pdfdoc`). Its `write_report` takes the database, the report's menu and the tree's name formats, as the drawn reports' `run` do, and returns Gramps' `ReportError` when the report cannot be written.

pub mod alphabeticalindex;
pub mod ancestorreport;
pub mod birthdayreport;
pub mod custombooktext;
pub mod descendreport;
pub mod detancestralreport;
pub mod detdescendantreport;
pub mod endoflinereport;
pub mod familygroup;
pub mod indivcomplete;
pub mod kinshipreport;
pub mod notelinkreport;
pub mod numberofancestorsreport;
pub mod placereport;
pub mod recordsreport;
pub mod simplebooktitle;
pub mod summary;
pub mod tableofcontents;
pub mod tagreport;

use crate::docgen::DocFormat;
use crate::menu::Menu;
use saga_calc::pyvalue::PyValue;

/// The value of a menu option, `None` when the menu has no such option.
pub(crate) fn value_of(menu: &Menu, name: &str) -> PyValue {
    menu.get_option_by_name(name)
        .map(|o| o.get_value().clone())
        .unwrap_or(PyValue::None)
}

/// Tell the document which report comes and who it is about ([`TextDoc::set_heading`](crate::docgen::TextDoc::set_heading)): the report's registered name and the foot of the pages, translated by `tr`, the report's own language.
pub(crate) fn heading(
    doc: &mut dyn crate::docgen::TextDoc,
    tr: &dyn Fn(&str) -> String,
    name: &str,
    subject: &str,
) {
    doc.set_heading(&tr(name), subject, &foot(tr));
}

/// The foot of the pages: "Produced with Saga".
pub(crate) fn foot(tr: &dyn Fn(&str) -> String) -> String {
    use crate::drawreport::calendarreport::{TITLE2, saga_title};
    saga_title(tr(TITLE2))
}

/// A handle as Python tests it: `None` and the empty string are false.
pub(crate) fn non_empty(handle: &Option<String>) -> Option<&String> {
    handle.as_ref().filter(|h| !h.is_empty())
}

/// `config.get("preferences.name-format")`: the name format of the preferences.
pub(crate) fn preferences_name_format() -> i64 {
    saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0)
}

/// The text formats Saga writes, by extension, with the description of their registration (gramps/plugins/docgen/docgen.gpr.py), in Gramps' order. ODF, RTF and LaTeX stay `later` (`port/plans/etape-8.md`).
pub const TEXT_FORMATS: [(DocFormat, &str); 3] = [
    (
        DocFormat::Txt,
        "Generates documents in plain text format (.txt).",
    ),
    (DocFormat::Html, "Generates documents in HTML format."),
    (DocFormat::Pdf, "Generates documents in PDF format (.pdf)."),
];

/// Write a text report into a new document of `format` (one of [`TEXT_FORMATS`]) at `filename`, as `cl_report` does: the document made with the style sheet and the paper (and, for plain text, its document options), the `css` file of HTML, the researcher `creator` as its creator, opened, written by `write`, closed. A report error comes back as its two messages; an error of the file as the first.
#[allow(clippy::too_many_arguments)]
pub fn write_document(
    format: DocFormat,
    style_sheet: &crate::docgen::StyleSheet,
    paper: &crate::docgen::PaperStyle,
    doc_options: Option<&crate::report::options::DocOptions>,
    css: &str,
    creator: &str,
    filename: &str,
    write: &mut dyn FnMut(
        &mut dyn crate::docgen::TextDoc,
    ) -> Result<(), crate::report::ReportError>,
) -> Result<(), (String, String)> {
    let mut doc: Box<dyn crate::docgen::TextDoc> = match format {
        DocFormat::Html => {
            let mut doc = crate::docgen::htmldoc::HtmlDoc::new(style_sheet, Some(paper.clone()));
            doc.set_css_filename(css);
            Box::new(doc)
        }
        DocFormat::Pdf => Box::new(crate::docgen::pdfdoc::PdfDoc::new(
            style_sheet,
            Some(paper.clone()),
        )),
        // A text report has no SVG: asked for one, it is written as plain text, as any format it does not have.
        DocFormat::Txt | DocFormat::Svg => Box::new(crate::docgen::asciidoc::AsciiDoc::new(
            style_sheet,
            Some(paper.clone()),
            doc_options,
        )),
    };
    let io = |e: std::io::Error| (e.to_string(), String::new());
    // `Report.__init__`: the researcher is the creator, then the document is opened.
    doc.set_creator(creator);
    doc.open(filename).map_err(io)?;
    doc.init();
    write(doc.as_mut()).map_err(|e| (e.messages().0.to_owned(), e.messages().1.to_owned()))?;
    doc.close().map_err(io)
}
