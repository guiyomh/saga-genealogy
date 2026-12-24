//! Port of gramps/plugins/textreport/tableofcontents.py: the Table Of Contents of a book, a title marked in the table of contents, then the table itself, which the document writes (`TextDoc::insert_toc`) with the `TOC-*` styles defined here.
//!
//! `get_subject` serves Gramps' book dialog only and is not ported.

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;

use super::{preferences_name_format, value_of};
use crate::docgen::tablestyle::{TableCellStyle, TableStyle};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, ParagraphStyle, StyleSheet};
use crate::menu::Menu;
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::report_locale;
use crate::report::stdoptions;
use crate::tr;

/// `TableOfContents(database, options, user)` then `write_report`, into `doc`.
pub fn write_report(
    _database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    // `set_locale`.
    let trans = value_of(menu, "trans").py_str();
    let locale = report_locale(&trans, name_formats, preferences_name_format());
    doc.set_rtl_doc(locale.locale.rtl_locale);

    let mark = IndexMark::new(&locale.tr("Table Of Contents"), INDEX_TYPE_TOC, 1);
    let mut title = locale.tr("Contents");
    if doc.has_saga_look() {
        // Saga's table of contents does not list itself, and has the user's word in French (Gramps has "Contenus").
        if title == "Contenus" {
            title = "Sommaire".to_owned();
        }
    } else {
        doc.start_paragraph("TOC-Title", None);
        doc.write_text("", Some(&mark), false);
        doc.end_paragraph();
    }
    doc.set_toc_title(&title);
    doc.insert_toc();
    Ok(())
}

/// `TableOfContentsOptions`.
#[derive(Debug, Clone, Default)]
pub struct TableOfContentsOptions;

impl OptionsClass for TableOfContentsOptions {
    /// Add the options for this report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");
        stdoptions::add_localization_option(menu, &category_name);
    }

    /// Make the default output style for the TableOfContents report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(14.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_bottom_margin(0.25);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("TOC-Title", &para);

        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(2);
        table.set_column_width(0, 80);
        table.set_column_width(1, 20);
        default_style.add_table_style("TOC-Table", &table);

        let cell = TableCellStyle::new();
        default_style.add_cell_style("TOC-Cell", &cell);

        for (name, first_indent, description) in [
            (
                "TOC-Heading1",
                None,
                "The style used for first level headings.",
            ),
            (
                "TOC-Heading2",
                Some(0.5),
                "The style used for second level headings.",
            ),
            (
                "TOC-Heading3",
                Some(1.0),
                "The style used for third level headings.",
            ),
        ] {
            let mut para = ParagraphStyle::new();
            para.set_font(&font);
            if let Some(first_indent) = first_indent {
                para.set_first_indent(first_indent);
            }
            para.set_description(&tr(description));
            default_style.add_paragraph_style(name, &para);
        }
    }
}
