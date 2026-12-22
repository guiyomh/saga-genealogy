//! Port of gramps/gen/plug/report/_reportbase.py.
//!
//! Gramps' `Report` is the base class of every report: it holds the database, the options and the document, and `set_locale` gives the report its translation, date displayer and name displayer. Here [`ReportBase`] holds the database and the locale; the document is the report's own, and [`ReportBase::open`] does what `Report.__init__` does to it (`port/notes.md`, M8).

use std::sync::Arc;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::{NameDisplay, NameFormat};
use saga_calc::grampslocale::{GrampsLocale, gramps_locale};
use saga_date::datedisplay::DateDisplay;
use saga_date::datehandler;
use saga_i18n::Translation;

use super::stdoptions::DEFAULT_TRANSLATION_STR;
use crate::docgen::Doc;

/// What `set_locale` gives a report: `self._`, `self._ldd` (and `self._get_date`), `self._name_display`, `self._locale`.
pub struct ReportLocale {
    pub locale: GrampsLocale,
    pub translation: Arc<dyn Translation>,
    pub ldd: Box<dyn DateDisplay>,
    pub name_display: NameDisplay,
}

impl ReportLocale {
    /// `self._(msgid)`: `sgettext` of the report's translation.
    pub fn tr(&self, msgid: &str) -> String {
        self.translation.sgettext(msgid, "")
    }

    /// `self._get_date(date)`.
    pub fn get_date(&self, date: &saga_date::date::Date) -> String {
        self.ldd.display(date)
    }
}

/// `Report`: the database a report reads and its locale.
pub struct ReportBase<'a> {
    pub database: &'a dyn ReadDb,
    /// Whether the report writes its own file (`output` was given), as opposed to a part of a book.
    pub standalone: bool,
    pub locale: Option<ReportLocale>,
}

impl<'a> ReportBase<'a> {
    /// `Report.__init__`: the document's creator is the researcher; it is opened when there is an output file.
    pub fn open(
        database: &'a dyn ReadDb,
        doc: &mut dyn Doc,
        output: Option<&str>,
    ) -> std::io::Result<Self> {
        let creator = database.get_researcher().get_name().to_owned();
        doc.set_creator(&creator);
        let standalone = match output {
            Some(output) if !output.is_empty() => {
                doc.open(output)?;
                true
            }
            _ => false,
        };
        Ok(ReportBase {
            database,
            standalone,
            locale: None,
        })
    }

    /// `set_locale(language)`: the locale of [`report_locale`], whose direction the document takes.
    pub fn set_locale(
        &mut self,
        language: &str,
        doc: &mut dyn Doc,
        name_formats: &[NameFormat],
        name_format: i64,
    ) -> &ReportLocale {
        let locale = report_locale(language, name_formats, name_format);
        doc.set_rtl_doc(locale.locale.rtl_locale);
        self.locale = Some(locale);
        self.locale.as_ref().expect("just set")
    }

    /// `end_report`: close the document of a standalone report.
    pub fn end_report(&self, doc: &mut dyn Doc) -> std::io::Result<()> {
        if self.standalone {
            doc.close()?;
        }
        Ok(())
    }
}

/// What `set_locale(language)` gives a report: the locale of the interface for "default", of the language's date displayer when there is one, else a locale of that language. `name_formats` are the tree's own name formats (`database.name_formats`), `name_format` the preference `preferences.name-format`.
pub fn report_locale(
    language: &str,
    name_formats: &[NameFormat],
    name_format: i64,
) -> ReportLocale {
    let glocale = gramps_locale();
    let locale = if language == DEFAULT_TRANSLATION_STR {
        glocale.clone()
    } else if datehandler::display_class(language).is_some() {
        // `LANG_TO_DISPLAY[main_locale[language]]._locale`.
        let main = datehandler::main_locale(language).unwrap_or(language);
        GrampsLocale::new(Some(&registration_locale(main)), None, glocale)
    } else {
        GrampsLocale::new(Some(language), None, glocale)
    };
    let translation = locale.translation.clone();
    let date_format = saga_calc::config::config()
        .get("preferences.date-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0)
        .max(0) as usize;
    let ldd = locale_date_displayer(&locale, date_format);
    let mut name_display = NameDisplay::new(Some(&locale));
    name_display.set_name_format(name_formats);
    name_display.set_default_format(name_format);
    ReportLocale {
        locale,
        translation,
        ldd,
        name_display,
    }
}

/// The tree's own name formats (`database.name_formats`, read from its metadata as `[number, name, format, active]` lists), as `set_name_format` takes them.
pub fn tree_name_formats(values: &[serde_json::Value]) -> Vec<NameFormat> {
    values
        .iter()
        .filter_map(|v| {
            let entry = v.as_array()?;
            Some((
                entry.first()?.as_i64()?,
                entry.get(1)?.as_str()?.to_owned(),
                entry.get(2)?.as_str()?.to_owned(),
                entry.get(3)?.as_bool().unwrap_or(true),
            ))
        })
        .collect()
}

/// The locale a date displayer class is registered with (`display_class._locale` of `register_datehandler`): the first locale of its entry. The "C" displayer is `DateDisplayEn`, last registered for `en_US`.
pub(crate) fn registration_locale(key: &str) -> String {
    if key == "C" {
        return "en_US".to_owned();
    }
    datehandler::main_locale(key).unwrap_or(key).to_owned()
}

/// A displayer of the class registered for `key`, created without `blocale`, so with the locale of its registration.
fn class_displayer(key: &str, format: usize) -> Option<Box<dyn DateDisplay>> {
    let class = datehandler::display_class(key)?;
    let reg = registration_locale(key);
    let locale = GrampsLocale::new(Some(&reg), None, gramps_locale());
    let dhformat = datehandler::dhformat_for(&reg);
    Some(class(saga_date::datedisplay::DisplayBase::new(
        dhformat,
        format,
        locale.translation.clone(),
    )))
}

fn same_locale(a: &GrampsLocale, b: &GrampsLocale) -> bool {
    a.lang == b.lang && a.calendar == b.calendar && a.language == b.language
}

/// `GrampsLocale.date_displayer` with the format `preferences.date-format`: the displayer registered for the locale's calendar (or its language), else the first locale's class with this locale's format and translation, else the "C" class.
pub fn locale_date_displayer(locale: &GrampsLocale, format: usize) -> Box<dyn DateDisplay> {
    let calendar = locale.calendar.as_str();
    let short: String = calendar.chars().take(2).collect();
    if let Some(dd) = class_displayer(calendar, format) {
        return dd;
    }
    if !calendar.is_empty() {
        if let Some(dd) = class_displayer(&short, format) {
            return dd;
        }
    }
    let first = gramps_locale();
    let with_blocale = |key: &str| {
        datehandler::display_class(key).map(|class| {
            class(saga_date::datedisplay::DisplayBase::new(
                datehandler::dhformat_for(calendar),
                format,
                locale.translation.clone(),
            ))
        })
    };
    if !same_locale(locale, first) {
        let first_short: String = first.calendar.chars().take(2).collect();
        if let Some(dd) = with_blocale(&first.calendar) {
            return dd;
        }
        if !first.calendar.is_empty() {
            if let Some(dd) = with_blocale(&first_short) {
                return dd;
            }
        }
    }
    with_blocale("C").expect("the C displayer exists")
}

/// `get_date_formats(flocale)` of gramps/gen/datehandler/_dateutils.py: the formats of the displayer class of the locale's `lang` (else of "C"), translated with the locale's translation.
pub fn locale_date_formats(locale: &GrampsLocale) -> Vec<String> {
    let formats = class_displayer(&locale.lang, 0)
        .or_else(|| class_displayer("C", 0))
        .expect("the C displayer exists")
        .formats();
    formats
        .iter()
        .map(|f| locale.translation.sgettext(f, ""))
        .collect()
}
