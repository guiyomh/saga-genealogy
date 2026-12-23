//! Port of gramps/plugins/textreport/recordsreport.py: the records of the people of a filter and of their families (`records`), as `libs::librecords` finds them.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]), as `StatisticsChartOptions` does; `CacheProxyDb` only caches reads and is not ported.

use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::pyvalue::PyValue;

use super::{preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{FONT_SANS_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet};
use crate::drawreport::ancestortree::report_error;
pub use crate::graph::relgraph::PersonOfId;
use crate::libs::librecords::{
    CALLNAME_DONTUSE, CALLNAME_REPLACE, CALLNAME_UNDERLINE_ADD, HandleType, RECORDS, RecordValue,
    find_records,
};
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_filters, get_person_mark, pt2cm};
use crate::tr;

/// `self.filter.get_name(self._locale)`: a deferred filter's name translated in the report's language.
pub(crate) fn filter_name(
    filter: &saga_calc::filters::GenericFilter,
    locale: &ReportLocale,
) -> String {
    match &filter.name_pair {
        Some((message, name)) => {
            let message = locale.translation.gettext(message, "");
            if name.is_empty() {
                message
            } else {
                message.replacen("%s", name, 1)
            }
        }
        None => filter.name.clone(),
    }
}

/// `self.living_desc`: "(Living people: …)" with the description of the living people option's value.
pub(crate) fn living_desc(menu: &Menu, locale: &ReportLocale) -> String {
    let living_value = value_of(menu, "living_people");
    let desc = menu
        .get_option_by_name("living_people")
        .and_then(|o| {
            o.get_items(true)
                .iter()
                .find(|(value, _)| value.py_eq(&living_value))
                .map(|(_, description)| locale.tr(description))
        })
        .unwrap_or_default();
    locale
        .tr("(Living people: %(option_name)s)")
        .replacen("%(option_name)s", &desc, 1)
}

/// `RecordsReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    // `set_locale`, then the proxies (the living one takes the report's locale).
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };

        let lv = value_of(menu, "living_people")
            .as_int()
            .unwrap_or(LivingProxyDb::MODE_INCLUDE_ALL);
        let living = living_desc(menu, base.locale.as_ref().expect("set above"));

        let filter = menu
            .get_option_by_name("filter")
            .and_then(|o| o.get_filter())
            .cloned()
            .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;

        let top_size = value_of(menu, "top_size").as_int().unwrap_or(3);
        let callname = value_of(menu, "callname").as_int().unwrap_or(0);

        let footer = value_of(menu, "footer").py_str();

        let include = |varname: &str| value_of(menu, varname).truth();

        let nf = stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        // `write_report`.
        let records = find_records(
            db,
            Some(&filter),
            top_size,
            callname,
            locale.translation.as_ref(),
            Some(nf),
            lv,
        )?;

        super::heading(doc, &|s: &str| locale.tr(s), "Records Report", "");
        doc.start_paragraph("REC-Title", None);
        let title = locale.tr("Records");
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();

        doc.start_paragraph("REC-Subtitle", None);
        doc.write_text(&format!("({})", filter_name(&filter, locale)), None, false);
        doc.end_paragraph();
        if lv != LivingProxyDb::MODE_INCLUDE_ALL {
            doc.start_paragraph("REC-Subtitle", None);
            doc.write_text(&living, None, false);
            doc.end_paragraph();
        }

        for record in &records {
            if !include(record.varname) {
                continue;
            }

            doc.start_paragraph("REC-Heading", None);
            doc.write_text(&locale.tr(&record.text), None, false);
            doc.end_paragraph();

            let mut last_value: Option<i64> = None;
            let mut rank = 0;
            for (number, entry) in record.top.iter().enumerate() {
                let mut mark = None;
                let mut parent_marks = None;
                match entry.handle_type {
                    HandleType::Person => {
                        let person = db
                            .get_person_from_handle(&entry.handle)
                            .map_err(report_error)?;
                        mark = get_person_mark(db, Some(&person)).map_err(report_error)?;
                    }
                    HandleType::Family => {
                        let family = db
                            .get_family_from_handle(&entry.handle)
                            .map_err(report_error)?;
                        // librecords.py checks that the family has both a father and a mother and also that each one is in the filter if any filter was used, so we don't have to do any similar checking here, it's been done
                        let parent_mark = |handle: Option<&String>| -> Result<_, ReportError> {
                            let parent = db
                                .get_person_from_handle(handle.map_or("", |h| h.as_str()))
                                .map_err(report_error)?;
                            get_person_mark(db, Some(&parent)).map_err(report_error)
                        };
                        let f_mark = parent_mark(family.get_father_handle())?;
                        let m_mark = parent_mark(family.get_mother_handle())?;
                        parent_marks = Some((f_mark, m_mark));
                    }
                }
                // `value != last_value`: spans compare their number of days.
                let value = entry.value.as_int();
                if last_value != Some(value) {
                    last_value = Some(value);
                    rank = number;
                }
                doc.start_paragraph("REC-Normal", None);
                doc.write_text(
                    &locale
                        .tr("%(number)s. ")
                        .replace("%(number)s", &(rank + 1).to_string()),
                    None,
                    false,
                );
                doc.write_markup(
                    entry.text.get_string(),
                    entry.text.get_tags(),
                    mark.as_ref(),
                );
                if let Some((f_mark, m_mark)) = &parent_marks {
                    doc.write_text("", f_mark.as_ref(), false);
                    doc.write_text("", m_mark.as_ref(), false);
                }
                let tvalue = match &entry.value {
                    RecordValue::Span(span) => span.get_repr(false, locale.translation.as_ref()),
                    RecordValue::Number(n) => n.to_string(),
                };
                doc.write_text(&format!(" ({tvalue})"), None, false);
                doc.end_paragraph();
            }
        }

        doc.start_paragraph("REC-Footer", None);
        doc.write_text(&footer, None, false);
        doc.end_paragraph();
        Ok(())
    })
}

/// `RecordsReportOptions`.
#[derive(Clone)]
pub struct RecordsReportOptions {
    person_of_id: PersonOfId,
}

impl RecordsReportOptions {
    /// `RecordsReportOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        RecordsReportOptions { person_of_id }
    }

    /// `__update_filters`: the filters of the filter person, named in the option's name format.
    fn update_filters(menu: &mut Menu, person_of_id: &PersonOfId) {
        let gid = value_of(menu, "pid").py_str();
        let person = person_of_id(&gid);
        let nfv = value_of(menu, "name_format").as_int().unwrap_or(0);
        // `get_person_filters(person, include_single=False, name_format=nfv)`: the name in the format `nfv`.
        let name = person.as_ref().map(|person| {
            let mut displayer = saga_calc::display_name::displayer();
            let real_format = displayer.get_default_format();
            displayer.set_default_format(nfv);
            let name = displayer.display(person).unwrap_or_default();
            displayer.set_default_format(real_format);
            name
        });
        let pid = person
            .as_ref()
            .map(|p| p.gramps_id.clone().unwrap_or_default());
        let filter_list = get_person_filters(name.as_deref().zip(pid.as_deref()), false);
        menu.set_filters("filter", filter_list);
    }

    /// `__filter_changed`: if the filter is not specific to a person, disable the person option.
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter");
        // "Entire Database" (as "include_single=False"); the other filters need a center person (assume custom ones too)
        menu.set_available("pid", filter_value.as_int() != Some(0));
    }
}

impl OptionsClass for RecordsReportOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut filter = MenuOption::filter(&tr("Filter"), 0);
        filter.set_help(&tr("Determines what people are included in the report."));
        menu.add_option(&category_name, "filter", filter);
        menu.connect(
            "filter",
            Signal::ValueChanged,
            Rc::new(Self::filter_changed),
        );

        let mut pid = MenuOption::person(&tr("Filter Person"));
        pid.set_help(&tr("The center person for the filter"));
        menu.add_option(&category_name, "pid", pid);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "pid",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        let top_size = MenuOption::number(
            &tr("Number of ranks to display"),
            PyValue::Int(3),
            PyValue::Int(1),
            PyValue::Int(100),
            PyValue::Int(1),
        );
        menu.add_option(&category_name, "top_size", top_size);

        let mut callname =
            MenuOption::enumerated_list(&tr("Use call name"), PyValue::Int(CALLNAME_DONTUSE));
        callname.set_items(
            vec![
                (PyValue::Int(CALLNAME_DONTUSE), tr("Don't use call name")),
                (
                    PyValue::Int(CALLNAME_REPLACE),
                    tr("Replace first names with call name"),
                ),
                (
                    PyValue::Int(CALLNAME_UNDERLINE_ADD),
                    tr("Underline call name in first names / add call name to first name"),
                ),
            ],
            false,
        );
        menu.add_option(&category_name, "callname", callname);

        let footer = MenuOption::string(&tr("Footer text"), "");
        menu.add_option(&category_name, "footer", footer);

        let category_name = tr("Report Options (2)");

        stdoptions::add_name_format_option(menu, &category_name);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "name_format",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        Self::update_filters(menu, &self.person_of_id);

        stdoptions::add_private_data_option(menu, &category_name, true);

        stdoptions::add_living_people_option(
            menu,
            &category_name,
            LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );

        stdoptions::add_localization_option(menu, &category_name);

        let p_count = RECORDS
            .iter()
            .filter(|(_, varname, _)| varname.starts_with("person"))
            .count();
        let p_half = p_count / 2;
        let mut p_idx = 0;
        let mut category_name = category_name;
        for (text, varname, default) in RECORDS {
            let option = MenuOption::boolean(&tr(text), default);
            if varname.starts_with("person") {
                category_name = if p_idx >= p_half {
                    tr("Person 2")
                } else {
                    tr("Person 1")
                };
                p_idx += 1;
            } else if varname.starts_with("family") {
                category_name = tr("Family");
            }
            menu.add_option(&category_name, varname, option);
        }
    }

    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // Paragraph Styles
        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(16.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("REC-Title", &para);

        let mut font = FontStyle::new();
        font.set_type_face(FONT_SANS_SERIF);
        font.set_size(12.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_description(&tr("The style used for the subtitle."));
        default_style.add_paragraph_style("REC-Subtitle", &para);

        let mut font = FontStyle::new();
        font.set_size(12.0);
        font.set_bold(1);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_top_margin(pt2cm(6.0));
        para.set_description(&tr("The style used for the section headers."));
        default_style.add_paragraph_style("REC-Heading", &para);

        let mut font = FontStyle::new();
        font.set_size(10.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_left_margin(0.5);
        para.set_description(&tr("The basic style used for the text display."));
        default_style.add_paragraph_style("REC-Normal", &para);

        let mut font = FontStyle::new();
        font.set_size(8.0);
        let mut para = ParagraphStyle::new();
        para.set_font(&font);
        para.set_alignment(PARA_ALIGN_CENTER);
        para.set_top_border(1);
        para.set_top_margin(pt2cm(8.0));
        para.set_description(&tr("The style used for the footer."));
        default_style.add_paragraph_style("REC-Footer", &para);
    }
}
