//! Port of gramps/plugins/textreport/custombooktext.py: the Custom Text of a book, three texts at the top, in the middle and at the bottom, the first marked in the table of contents.
//!
//! Deviations (`port/notes.md`, M8): a text with no line makes `self.top_text[0]` raise `IndexError` in Gramps; Saga returns a `ReportError` with Python's message. `get_subject` serves Gramps' book dialog only and is not ported.

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::pyvalue::PyValue;

use super::value_of;
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::tr;

/// The lines of a `TextOption`'s value: the items of its list, or the characters of a string, as Python indexes and iterates it.
fn lines(value: &PyValue) -> Vec<String> {
    match value.as_list() {
        Some(items) => items.iter().map(PyValue::py_str).collect(),
        None => value.py_str().chars().map(String::from).collect(),
    }
}

/// `text[0]`: the first line, `IndexError` when there is none.
fn first(text: &[String]) -> Result<&str, ReportError> {
    text.first()
        .map(String::as_str)
        .ok_or_else(|| ReportError::new("list index out of range", ""))
}

/// `CustomText(database, options, user)` then `write_report`, into `doc`.
pub fn write_report(
    _database: &dyn ReadDb,
    menu: &Menu,
    _name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let top_text = lines(&value_of(menu, "top"));
    let middle_text = lines(&value_of(menu, "mid"));
    let bottom_text = lines(&value_of(menu, "bot"));

    let mut mark_text = tr("Custom Text");
    if !first(&top_text)?.is_empty() {
        mark_text = format!("{} ({})", tr("Custom Text"), top_text[0]);
    } else if !first(&middle_text)?.is_empty() {
        mark_text = format!("{} ({})", tr("Custom Text"), middle_text[0]);
    } else if !first(&bottom_text)?.is_empty() {
        mark_text = format!("{} ({})", tr("Custom Text"), bottom_text[0]);
    }
    let mark = IndexMark::new(&mark_text, INDEX_TYPE_TOC, 1);
    doc.start_paragraph("CBT-Initial", None);
    for line in &top_text {
        doc.write_text(line, Some(&mark), false);
        doc.write_text("\n", None, false);
    }
    doc.end_paragraph();

    for (style, text) in [("CBT-Middle", &middle_text), ("CBT-Final", &bottom_text)] {
        doc.start_paragraph(style, None);
        for line in text {
            doc.write_text(line, None, false);
            doc.write_text("\n", None, false);
        }
        doc.end_paragraph();
    }
    Ok(())
}

/// `CustomTextOptions`.
#[derive(Debug, Clone, Default)]
pub struct CustomTextOptions;

impl OptionsClass for CustomTextOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Text");

        for (name, label, help) in [
            ("top", "Initial Text", "Text to display at the top"),
            ("mid", "Middle Text", "Text to display in the middle"),
            ("bot", "Final Text", "Text to display at the bottom"),
        ] {
            let mut option = MenuOption::text(&tr(label), &[""]);
            option.set_help(&tr(help));
            menu.add_option(&category_name, name, option);
        }
    }

    /// Make the default output style for the Custom Text report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        for (name, description) in [
            ("CBT-Initial", "Text to display at the top"),
            ("CBT-Middle", "Text to display in the middle"),
            ("CBT-Final", "Text to display at the bottom"),
        ] {
            let mut font = FontStyle::new();
            font.set_type_face(FONT_SANS_SERIF);
            font.set_size(12.0);
            font.set_bold(0);
            font.set_italic(0);
            let mut para = ParagraphStyle::new();
            para.set_font(&font);
            para.set_alignment(PARA_ALIGN_CENTER);
            para.set_padding(0.5);
            para.set_description(&tr(description));
            default_style.add_paragraph_style(name, &para);
        }
    }
}
