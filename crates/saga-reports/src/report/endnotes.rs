//! Port of gramps/gen/plug/report/endnotes.py.
//!
//! Provide utilities for printing endnotes in text reports: the endnote styles, the citation numbers of an object (`cite_source`) and the endnotes themselves (`write_endnotes`), formatted by the citation formatter the preferences name ([`crate::cite::get_cite`]).
//!
//! Gramps' `elocale` is a `GrampsLocale`, of which these functions use the translation and `get_date`; Saga's is the report's [`ReportLocale`], whose `get_date` is the same displayer (`set_locale` gives `self._ldd = locale.date_displayer`).

use std::sync::Arc;

use saga_calc::dbread::ReadDb;
use saga_db::DbError;
use saga_model::citationbase::CitationBase;
use saga_model::grampstype::GrampsType;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;

use super::ReportError;
use super::bibliography::Bibliography;
use super::reportbase::ReportLocale;
use crate::docgen::fontstyle::{FONT_SANS_SERIF, FontStyle};
use crate::docgen::paragraphstyle::{ParaSet, ParagraphStyle};
use crate::docgen::stylesheet::StyleSheet;
use crate::docgen::textdoc::TextDoc;
use crate::tr;

fn db_error(err: DbError) -> ReportError {
    ReportError::new(&err.to_string(), "")
}

/// `add_endnote_styles(style_sheet)`: the paragraph styles of the endnotes.
pub fn add_endnote_styles(style_sheet: &mut StyleSheet) {
    let mut font = FontStyle::new();
    font.set(Some(FONT_SANS_SERIF), Some(14.0), Some(1), None, None, None);
    let mut para = ParagraphStyle::new();
    para.set_font(&font);
    para.set_header_level(2);
    para.set_top_margin(0.2);
    para.set_bottom_margin(0.2);
    para.set_description(&tr("The style used for the generation header."));
    style_sheet.add_paragraph_style("Endnotes-Header", &para);

    let mut para = ParagraphStyle::new();
    para.set(ParaSet {
        first_indent: Some(-0.75),
        lmargin: Some(0.75),
        ..ParaSet::default()
    });
    para.set_top_margin(0.2);
    para.set_bottom_margin(0.0);
    para.set_description(&tr("The basic style used for the endnotes source display."));
    style_sheet.add_paragraph_style("Endnotes-Source", &para);

    let mut para = ParagraphStyle::new();
    para.set(ParaSet {
        lmargin: Some(0.75),
        ..ParaSet::default()
    });
    para.set_top_margin(0.2);
    para.set_bottom_margin(0.0);
    para.set_description(&tr("The basic style used for the endnotes notes display."));
    style_sheet.add_paragraph_style("Endnotes-Source-Notes", &para);

    let mut para = ParagraphStyle::new();
    para.set(ParaSet {
        first_indent: Some(-0.9),
        lmargin: Some(1.9),
        ..ParaSet::default()
    });
    para.set_top_margin(0.2);
    para.set_bottom_margin(0.0);
    para.set_description(&tr(
        "The basic style used for the endnotes reference display.",
    ));
    style_sheet.add_paragraph_style("Endnotes-Ref", &para);

    let mut para = ParagraphStyle::new();
    para.set(ParaSet {
        lmargin: Some(1.9),
        ..ParaSet::default()
    });
    para.set_top_margin(0.2);
    para.set_bottom_margin(0.0);
    para.set_description(&tr(
        "The basic style used for the endnotes reference notes display.",
    ));
    style_sheet.add_paragraph_style("Endnotes-Ref-Notes", &para);
}

/// `cite_source(bibliography, database, obj, elocale=glocale)`: add the citations of `obj` to the bibliography and return their numbers, as "1a, 2" (the separator translated).
pub fn cite_source(
    bibliography: &mut Bibliography,
    database: &dyn ReadDb,
    obj: &dyn CitationBase,
    elocale: &ReportLocale,
) -> Result<String, ReportError> {
    let trans_text = |msgid: &str| elocale.translation.gettext(msgid, "");

    let mut txt = String::new();
    let mut first = true;
    for reference in obj.get_citation_list() {
        if !first {
            // Translators: needed for Arabic, ignore otherwise
            txt += &trans_text(", ");
        }
        first = false;
        let citation = database
            .get_citation_from_handle(reference)
            .map_err(db_error)?;
        let (cindex, key) = bibliography.add_reference(Arc::new(citation));
        txt += &format!("{}", cindex + 1);
        txt += &key;
    }
    Ok(txt)
}

/// `write_endnotes(bibliography, database, doc, printnotes=False, links=False, elocale=glocale)`: write every entry of the bibliography as endnotes, with the notes of the sources and references when `printnotes`, the URLs clickable when `links`.
///
/// Gramps fails when the preference names no citation formatter (`get_cite` returns `None`); Saga returns a `ReportError`.
pub fn write_endnotes(
    bibliography: &Bibliography,
    database: &dyn ReadDb,
    doc: &mut dyn TextDoc,
    printnotes: bool,
    links: bool,
    elocale: &ReportLocale,
) -> Result<(), ReportError> {
    if bibliography.get_citation_count() == 0 {
        return Ok(());
    }

    let trans_text = |msgid: &str| elocale.translation.gettext(msgid, "");

    doc.start_paragraph("Endnotes-Header", None);
    doc.write_text(&trans_text("Endnotes"), None, false);
    doc.end_paragraph();

    let cite = crate::cite::get_cite()
        .ok_or_else(|| ReportError::new("'NoneType' object has no attribute 'format'", ""))?;
    for (index, citation) in cite
        .format(bibliography, database, elocale)?
        .into_iter()
        .enumerate()
    {
        let cindex = index + 1;

        doc.start_paragraph("Endnotes-Source", Some(&format!("{cindex}.")));
        doc.write_text(&citation.text, None, links);
        doc.end_paragraph();

        if printnotes {
            // Gramps fails on a source the database does not give (`None.get_note_list()`); Saga prints no notes for it.
            if let Some(source) = &citation.source {
                print_notes(source, database, doc, "Endnotes-Source-Notes", links)?;
            }
        }

        for formatted in &citation.refs {
            // Translators: needed for French, ignore otherwise
            let leader = trans_text("%s:").replacen("%s", &formatted.key, 1);
            doc.start_paragraph("Endnotes-Ref", Some(&leader));
            doc.write_text(&formatted.text, None, links);
            doc.end_paragraph();

            if printnotes {
                print_notes(
                    formatted.reference.as_ref(),
                    database,
                    doc,
                    "Endnotes-Ref-Notes",
                    links,
                )?;
            }
        }
    }
    Ok(())
}

/// `_print_notes(obj, db, doc, style, links)`.
fn print_notes(
    obj: &dyn NoteBase,
    db: &dyn ReadDb,
    doc: &mut dyn TextDoc,
    style: &str,
    links: bool,
) -> Result<(), ReportError> {
    for notehandle in obj.get_note_list() {
        let note = db.get_note_from_handle(notehandle).map_err(db_error)?;
        let contains_html = note.r#type.value() == NoteType::HTML_CODE;
        doc.write_styled_note(
            note.get_styledtext(),
            note.format,
            style,
            contains_html,
            links,
        );
    }
    Ok(())
}
