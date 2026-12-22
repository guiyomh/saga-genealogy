//! Port of gramps/plugins/cite/legacy.py.
//!
//! The legacy citation formatter, Gramps' default: a source as its author, quoted title, publication information and abbreviation; a reference as its page and date, with its confidence when it is not normal.

use std::sync::Arc;

use saga_calc::dbread::ReadDb;
use saga_db::DbError;
use saga_model::citation::Citation;
use saga_model::src::Source;

use crate::report::ReportError;
use crate::report::bibliography::Bibliography;
use crate::report::reportbase::ReportLocale;

/// One reference of a formatted source: `[ref, key, text]`.
#[derive(Debug, Clone)]
pub struct FormattedRef {
    pub reference: Arc<Citation>,
    pub key: String,
    pub text: String,
}

/// One source of the bibliography, formatted: `[[source, src], refs]`. The source is `None` when the database does not give it (a proxy hides it).
#[derive(Debug, Clone)]
pub struct FormattedCitation {
    pub source: Option<Source>,
    pub text: String,
    pub refs: Vec<FormattedRef>,
}

/// `Formatter`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Formatter;

impl Formatter {
    /// `Formatter()`.
    pub fn new() -> Self {
        Formatter
    }

    /// `format(bibliography, db, elocale)`: each source of the bibliography and its references, as text.
    pub fn format(
        &self,
        bibliography: &Bibliography,
        db: &dyn ReadDb,
        elocale: &ReportLocale,
    ) -> Result<Vec<FormattedCitation>, ReportError> {
        let mut result = Vec::new();
        for citation in bibliography.get_citation_list() {
            let source = match citation.get_source_handle() {
                Some(handle) => match db.get_source_from_handle(handle) {
                    Ok(source) => Some(source),
                    Err(DbError::Handle(_)) => None,
                    Err(err) => return Err(ReportError::new(&err.to_string(), "")),
                },
                None => None,
            };
            let src = format_source_text(source.as_ref(), elocale);
            let refs = citation
                .get_ref_list()
                .iter()
                .map(|(key, reference)| FormattedRef {
                    reference: reference.clone(),
                    key: key.clone(),
                    text: format_ref_text(Some(reference), key, elocale),
                })
                .collect();
            result.push(FormattedCitation {
                source,
                text: src,
                refs,
            });
        }
        Ok(result)
    }
}

/// `_format_source_text(source, elocale)`.
pub fn format_source_text(source: Option<&Source>, elocale: &ReportLocale) -> String {
    let Some(source) = source else {
        return String::new();
    };
    let trans_text = |msgid: &str| elocale.translation.gettext(msgid, "");

    let mut src_txt = String::new();

    if !source.author.is_empty() {
        src_txt += &source.author;
    }

    if !source.title.is_empty() {
        if !src_txt.is_empty() {
            // Translators: needed for Arabic, ignore otherwise
            src_txt += &trans_text(", ");
        }
        // Translators: used in French+Russian, ignore otherwise
        src_txt += &trans_text("\"%s\"").replacen("%s", &source.title, 1);
    }

    if !source.pubinfo.is_empty() {
        if !src_txt.is_empty() {
            // Translators: needed for Arabic, ignore otherwise
            src_txt += &trans_text(", ");
        }
        src_txt += &source.pubinfo;
    }

    if !source.abbrev.is_empty() {
        if !src_txt.is_empty() {
            // Translators: needed for Arabic, ignore otherwise
            src_txt += &trans_text(", ");
        }
        src_txt += &format!("({})", source.abbrev);
    }

    src_txt
}

/// `_format_ref_text(ref, key, elocale)`: the key is unused, as in Gramps.
pub fn format_ref_text(reference: Option<&Citation>, _key: &str, elocale: &ReportLocale) -> String {
    let Some(reference) = reference else {
        return String::new();
    };

    let date = &reference.date;
    let mut ref_txt = if !date.is_empty() {
        if !reference.page.is_empty() {
            format!("{} - {}", reference.page, elocale.get_date(date))
        } else {
            elocale.get_date(date)
        }
    } else {
        reference.page.clone()
    };

    // Print only confidence level if it is not Normal
    if reference.confidence != Citation::CONF_NORMAL {
        let conf = saga_calc::string::conf_strings()
            .into_iter()
            .find(|(level, _)| *level == reference.confidence)
            .map(|(_, name)| name)
            .unwrap_or_default();
        ref_txt += &format!(" [{}]", elocale.translation.gettext(&conf, ""));
    }

    ref_txt
}
