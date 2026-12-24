//! Port of gramps/plugins/textreport/placereport.py: the places of a filter or of a list, each with its details and the events or people that refer to it (`place_report`).
//!
//! Deviations (`port/notes.md`, M8): the people of an event come in the order they are found, each once, where Gramps puts them in a Python `set`, whose order changes from run to run; the places of the filter come in handle order before they are sorted (the `apply` deviation of the filters, M6); `CacheProxyDb` only caches reads and is not ported. Kept from Gramps: every place lists all its names with their languages, even a single name and an empty language, as Gramps does when Python runs without `-O` (`__debug__`).

use std::collections::BTreeMap;

use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::filters::{GenericFilter, Namespace, custom_filters};
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::pyvalue::PyValue;
use saga_calc::sort::Sort;
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::sagatype::SagaType;

use super::recordsreport::living_desc;
use super::{preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SANS_SERIF, FONT_SERIF, FontStyle, PARA_ALIGN_CENTER, ParagraphStyle, StyleSheet,
    TableCellStyle, TableStyle,
};
use crate::drawreport::ancestortree::report_error;
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::tr;

/// A read that Gramps tests for `None`: an object a proxy hides (a handle error) is `None`.
fn optional<T>(result: Result<T, DbError>) -> Result<Option<T>, ReportError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(DbError::Handle(_)) => Ok(None),
        Err(err) => Err(report_error(err)),
    }
}

/// The report as `PlaceReport.__init__` sets it up.
struct PlaceReport<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    lv: i64,
    living_desc: String,
    center: String,
    place_format: i64,
    sort: Sort<'a>,
    place_handles: Vec<Handle>,
}

impl PlaceReport<'_> {
    /// `write_report`.
    fn write_report(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        // Write the title line. Set in INDEX marker so that this section will be identified as a major category if this is included in a Book report.
        let title = self.locale.tr("Place Report");
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        super::heading(doc, &|s: &str| self.locale.tr(s), "Place Report", "");
        doc.start_paragraph("PLC-ReportTitle", None);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();
        if self.lv != LivingProxyDb::MODE_INCLUDE_ALL {
            doc.start_paragraph("PLC-ReportSubtitle", None);
            doc.write_text(&self.living_desc, None, false);
            doc.end_paragraph();
        }
        self.write_all_places(doc)
    }

    /// `__write_all_places`: each of the selected places.
    fn write_all_places(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        for (index, handle) in self.place_handles.iter().enumerate() {
            self.write_place(doc, handle, index + 1)?;
            match self.center.as_str() {
                "Event" => self.write_referenced_events(doc, handle)?,
                "Person" => self.write_referenced_persons(doc, handle)?,
                center => {
                    // Gramps raises `AttributeError`.
                    return Err(ReportError::new(&format!("no such center: '{center}'"), ""));
                }
            }
        }
        Ok(())
    }

    /// `__write_place`: the details of a single place.
    fn write_place(
        &self,
        doc: &mut dyn TextDoc,
        handle: &str,
        place_nbr: usize,
    ) -> Result<(), ReportError> {
        let t = |msgid: &str| self.locale.tr(msgid);
        let place = self
            .db
            .get_place_from_handle(handle)
            .map_err(report_error)?;

        let mut place_details = vec![
            saga_i18n::saga_words("Gramps ID: %s ", &t("Gramps ID: %s ")).replacen(
                "%s",
                place.saga_id.as_deref().unwrap_or(""),
                1,
            ),
        ];
        for (name, place_type) in saga_calc::location::get_location_list(self.db, &place, None, "")
            .map_err(report_error)?
        {
            // Translators: needed for French, ignore otherwise
            place_details.push(
                t("%(str1)s: %(str2)s")
                    .replace("%(str1)s", &t(&place_type.xml_str()))
                    .replace("%(str2)s", &name),
            );
        }

        let mut place_names = String::new();
        // `if len(all_names) > 1 or __debug__`: Gramps runs with `__debug__`.
        for place_name in place.get_all_names() {
            if !place_names.is_empty() {
                // Translators: needed for Arabic, ignore otherwise
                place_names += &t(", ");
            }
            place_names += place_name.get_value();
            place_names += &format!(" ({})", place_name.get_language());
        }
        place_details.push(
            self.locale
                .translation
                .sgettext("All Names: %s", "places")
                .replacen("%s", &place_names, 1),
        );
        doc.about("place", handle);
        doc.start_paragraph("PLC-PlaceTitle", None);
        let place_title = saga_calc::display_place::displayer()
            .display(self.db, Some(&place), None, self.place_format)
            .map_err(report_error)?;
        doc.write_text(&format!("{place_nbr}. {place_title}"), None, false);
        doc.end_paragraph();

        for item in &place_details {
            doc.start_paragraph("PLC-PlaceDetails", None);
            doc.write_text(item, None, false);
            doc.end_paragraph();
        }
        Ok(())
    }

    /// The events that refer to the place, sorted by date.
    fn event_handles(&self, handle: &str, sort: bool) -> Result<Vec<Handle>, ReportError> {
        let mut event_handles: Vec<Handle> = self
            .db
            .find_backlink_handles(handle, Some(&["Event"]))
            .into_iter()
            .map(|(_, h)| h)
            .collect();
        if sort {
            self.sort_by_date(&mut event_handles)?;
        }
        Ok(event_handles)
    }

    /// `sort(key=self.sort.by_date_key)`.
    fn sort_by_date(&self, handles: &mut Vec<Handle>) -> Result<(), ReportError> {
        let mut keyed = handles
            .iter()
            .map(|h| Ok((self.sort.by_date_key(h).map_err(report_error)?, h.clone())))
            .collect::<Result<Vec<_>, ReportError>>()?;
        keyed.sort_by_key(|(key, _)| *key);
        *handles = keyed.into_iter().map(|(_, h)| h).collect();
        Ok(())
    }

    /// The event's date, translated type and description.
    fn event_texts(&self, event: &saga_model::event::Event) -> (String, String, String) {
        let date = self.locale.get_date(event.get_date_object());
        let descr = event.description.clone();
        // `self._(self._get_type(event.get_type()))`: the untranslated type, translated.
        let event_type = self.locale.tr(&event.r#type.xml_str());
        (date, event_type, descr)
    }

    /// The header of the table: the section title and the column titles.
    fn start_table(&self, doc: &mut dyn TextDoc, section: &str, style: &str, columns: [&str; 4]) {
        doc.start_paragraph("PLC-Section", None);
        doc.write_text(&self.locale.tr(section), None, false);
        doc.end_paragraph();
        doc.start_table("EventTable", style);
        doc.start_row();
        for title in columns {
            doc.start_cell("PLC-TableColumn", 1);
            doc.start_paragraph("PLC-ColumnTitle", None);
            doc.write_text(&self.locale.tr(title), None, false);
            doc.end_paragraph();
            doc.end_cell();
        }
        doc.end_row();
    }

    /// A row of the table.
    fn write_row(doc: &mut dyn TextDoc, details: [&str; 4]) {
        doc.start_row();
        for detail in details {
            doc.start_cell("PLC-Cell", 1);
            doc.start_paragraph("PLC-Details", None);
            doc.write_text(&format!("{detail} "), None, false);
            doc.end_paragraph();
            doc.end_cell();
        }
        doc.end_row();
    }

    /// `__write_referenced_events`: each of the events related to the place.
    fn write_referenced_events(
        &self,
        doc: &mut dyn TextDoc,
        handle: &str,
    ) -> Result<(), ReportError> {
        let event_handles = self.event_handles(handle, true)?;

        if !event_handles.is_empty() {
            self.start_table(
                doc,
                "Events that happened at this place",
                "PLC-EventTable",
                ["Date", "Type of Event", "Person", "Description"],
            );
        }

        for evt_handle in &event_handles {
            // will be None if marked private
            let Some(event) = optional(self.db.get_event_from_handle(evt_handle))? else {
                continue;
            };
            let (date, event_type, descr) = self.event_texts(&event);

            let mut person_list: Vec<Handle> = Vec::new();
            let ref_handles = self.db.find_backlink_handles(evt_handle, None);
            if ref_handles.is_empty() {
                // since the backlink may point to private data, ignore an event with no backlinks
                continue;
            }
            for (ref_type, ref_handle) in &ref_handles {
                if ref_type == "Person" {
                    person_list.push(ref_handle.clone());
                } else {
                    let family = self
                        .db
                        .get_family_from_handle(ref_handle)
                        .map_err(report_error)?;
                    if let Some(father) = family.get_father_handle().filter(|h| !h.is_empty()) {
                        person_list.push(father.clone());
                    }
                    if let Some(mother) = family.get_mother_handle().filter(|h| !h.is_empty()) {
                        person_list.push(mother.clone());
                    }
                }
            }

            let mut people = String::new();
            // `list(set(person_list))`: each person once, in the order they were found.
            let mut unique: Vec<Handle> = Vec::new();
            for p_handle in person_list {
                if !unique.contains(&p_handle) {
                    unique.push(p_handle);
                }
            }
            for p_handle in &unique {
                if let Some(person) = optional(self.db.get_person_from_handle(p_handle))? {
                    let person_name = self
                        .locale
                        .name_display
                        .display(&person)
                        .map_err(report_error)?;
                    let id = person.saga_id.as_deref().unwrap_or("");
                    if people.is_empty() {
                        people = format!("{person_name} ({id})");
                    } else {
                        people = self
                            .locale
                            .tr("%(persons)s and %(name)s (%(id)s)")
                            .replace("%(persons)s", &people)
                            .replace("%(name)s", &person_name)
                            .replace("%(id)s", id);
                    }
                }
            }

            doc.about("event", evt_handle);
            Self::write_row(doc, [&date, &event_type, &people, &descr]);
        }

        if !event_handles.is_empty() {
            doc.end_table();
        }
        Ok(())
    }

    /// The name and Gramps ID of a person, as the report writes them.
    fn name_entry(&self, handle: &str) -> Result<(String, String), ReportError> {
        let person = self
            .db
            .get_person_from_handle(handle)
            .map_err(report_error)?;
        let name = self
            .locale
            .name_display
            .display(&person)
            .map_err(report_error)?;
        Ok((name, person.saga_id.clone().unwrap_or_default()))
    }

    /// `__write_referenced_persons`: each of the people related to the place.
    fn write_referenced_persons(
        &self,
        doc: &mut dyn TextDoc,
        handle: &str,
    ) -> Result<(), ReportError> {
        let event_handles = self.event_handles(handle, false)?;

        if !event_handles.is_empty() {
            self.start_table(
                doc,
                "People associated with this place",
                "PLC-PersonTable",
                ["Person", "Type of Event", "Description", "Date"],
            );
        }

        let mut person_dict: BTreeMap<String, Vec<Handle>> = BTreeMap::new();
        for evt_handle in &event_handles {
            let ref_handles = self.db.find_backlink_handles(evt_handle, None);
            for (ref_type, ref_handle) in &ref_handles {
                let name_entry = if ref_type == "Person" {
                    let (name, id) = self.name_entry(ref_handle)?;
                    format!("{name} ({id})")
                } else {
                    let family = self
                        .db
                        .get_family_from_handle(ref_handle)
                        .map_err(report_error)?;
                    let f_handle = family.get_father_handle().filter(|h| !h.is_empty());
                    let m_handle = family.get_mother_handle().filter(|h| !h.is_empty());
                    match (f_handle, m_handle) {
                        (Some(f_handle), Some(m_handle)) => {
                            let (father_name, father_id) = self.name_entry(f_handle)?;
                            let (mother_name, mother_id) = self.name_entry(m_handle)?;
                            self.locale
                                .tr("%(father)s (%(father_id)s) and %(mother)s (%(mother_id)s)")
                                .replace("%(father_id)s", &father_id)
                                .replace("%(mother_id)s", &mother_id)
                                .replace("%(father)s", &father_name)
                                .replace("%(mother)s", &mother_name)
                        }
                        (Some(p_handle), None) | (None, Some(p_handle)) => {
                            let (name, id) = self.name_entry(p_handle)?;
                            format!("{name} ({id})")
                        }
                        // No parents - bug #7299
                        (None, None) => continue,
                    }
                };

                person_dict
                    .entry(name_entry)
                    .or_default()
                    .push(evt_handle.clone());
            }
        }

        // `keys.sort()`: the strings by code point, as Rust orders them.
        for (entry, handles) in &mut person_dict {
            let mut people = entry.clone();
            self.sort_by_date(handles)?;
            for evt_handle in handles.iter() {
                let (date, event_type, descr) =
                    match optional(self.db.get_event_from_handle(evt_handle))? {
                        Some(event) => self.event_texts(&event),
                        None => (String::new(), String::new(), String::new()),
                    };
                doc.about("event", evt_handle);
                Self::write_row(doc, [&people, &event_type, &descr, &date]);
                people = String::new(); // do not repeat the name on the next event
            }
        }

        if !event_handles.is_empty() {
            doc.end_table();
        }
        Ok(())
    }
}

/// `__get_place_handles`: the handles of the places of a string of Gramps IDs.
fn get_place_handles(db: &dyn ReadDb, places: &str) -> Result<Vec<Handle>, ReportError> {
    let mut place_handles = Vec::new();
    for place_gid in places.split_whitespace() {
        // place can be None if option is gid of other fam tree
        if let Some(place) = db.get_place_from_saga_id(place_gid).map_err(report_error)? {
            place_handles.push(place.handle.clone().unwrap_or_default());
        }
    }
    Ok(place_handles)
}

/// `PlaceReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    // `set_locale`, `run_date_format_option`, then the proxies (the living one takes the report's locale).
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_date_format_option(&mut base, menu);

        let lv = value_of(menu, "living_people")
            .as_int()
            .unwrap_or(LivingProxyDb::MODE_INCLUDE_ALL);
        let living = living_desc(menu, base.locale.as_ref().expect("set above"));

        let places = value_of(menu, "places").py_str();
        let center = value_of(menu, "center").py_str();

        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");

        let place_format = value_of(menu, "place_format").as_int().unwrap_or(-1);

        let filter = menu
            .get_option_by_name("filter")
            .and_then(|o| o.get_filter())
            .cloned()
            .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;

        let sort = Sort::new(db);

        let mut place_handles = Vec::new();
        if !filter.get_name().is_empty() {
            // Use the selected filter to provide a list of place handles
            let plist: Vec<Handle> = db.iter_place_handles().collect();
            place_handles = filter
                .apply(db, Some(&plist), false)
                .map_err(report_error)?;
        }

        if !places.is_empty() {
            // Add places selected individually
            place_handles.extend(get_place_handles(db, &places)?);
        }

        if place_handles.is_empty() {
            return Err(ReportError::new(
                &tr("Place Report"),
                &tr("Please select at least one place before running this."),
            ));
        }

        let mut keyed = place_handles
            .into_iter()
            .map(|h| Ok((sort.by_place_title_key(&h).map_err(report_error)?, h)))
            .collect::<Result<Vec<_>, ReportError>>()?;
        keyed.sort_by(|a, b| a.0.cmp(&b.0));
        let place_handles = keyed.into_iter().map(|(_, h)| h).collect();

        let report = PlaceReport {
            db,
            locale,
            lv,
            living_desc: living,
            center,
            place_format,
            sort,
            place_handles,
        };
        report.write_report(doc)
    })
}

/// `PlaceOptions`.
#[derive(Debug, Clone, Default)]
pub struct PlaceOptions;

impl OptionsClass for PlaceOptions {
    /// Add options to the menu for the place report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        // Reload filters to pick any new ones
        let mut filter = MenuOption::filter(&tr("Select using filter"), 0);
        filter.set_help(&tr("Select places using a filter"));
        menu.add_option(&category_name, "filter", filter);
        let mut filter_list = vec![GenericFilter::new(Namespace::Person)];
        if let Some(custom) = custom_filters() {
            filter_list.extend(custom.get_filters("Place").iter().map(|f| (**f).clone()));
        }
        menu.set_filters("filter", filter_list);

        let mut places = MenuOption::place_list(&tr("Select places individually"));
        places.set_help(&tr("List of places to report on"));
        menu.add_option(&category_name, "places", places);

        let mut center =
            MenuOption::enumerated_list(&tr("Center on"), PyValue::Str("Event".into()));
        center.set_items(
            vec![
                (PyValue::Str("Event".into()), tr("Event")),
                (PyValue::Str("Person".into()), tr("Person")),
            ],
            false,
        );
        center.set_help(&tr("If report is event or person centered"));
        menu.add_option(&category_name, "center", center);

        let category_name = tr("Report Options (2)");

        stdoptions::add_name_format_option(menu, &category_name);

        stdoptions::add_place_format_option(menu, &category_name);

        stdoptions::add_private_data_option(menu, &category_name, true);

        stdoptions::add_living_people_option(
            menu,
            &category_name,
            LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );

        stdoptions::add_localization_option(menu, &category_name);

        stdoptions::add_date_format_option(menu, &category_name, "trans");
    }

    /// Make the default output style for the Place report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let paragraph = |default_style: &mut StyleSheet,
                         name: &str,
                         face: i64,
                         size: f64,
                         bold: i64,
                         set: &dyn Fn(&mut ParagraphStyle),
                         description: &str| {
            let mut font = FontStyle::new();
            font.set_type_face(face);
            font.set_size(size);
            font.set_bold(bold);
            let mut para = ParagraphStyle::new();
            para.set_font(&font);
            set(&mut para);
            para.set_description(&tr(description));
            default_style.add_paragraph_style(name, &para);
        };
        let title = |para: &mut ParagraphStyle| {
            para.set_header_level(1);
            para.set_top_margin(0.25);
            para.set_bottom_margin(0.25);
            para.set_alignment(PARA_ALIGN_CENTER);
        };
        // `__report_title_style`
        paragraph(
            default_style,
            "PLC-ReportTitle",
            FONT_SANS_SERIF,
            16.0,
            1,
            &title,
            "The style used for the title.",
        );
        // `__report_subtitle_style`
        paragraph(
            default_style,
            "PLC-ReportSubtitle",
            FONT_SANS_SERIF,
            12.0,
            1,
            &title,
            "The style used for the subtitle.",
        );
        // `__place_title_style`
        paragraph(
            default_style,
            "PLC-PlaceTitle",
            FONT_SERIF,
            12.0,
            1,
            &|para| {
                para.set_first_indent(-1.5);
                para.set_left_margin(1.5);
                para.set_top_margin(0.75);
                para.set_bottom_margin(0.25);
            },
            "The style used for the section headers.",
        );
        // `__place_details_style`
        paragraph(
            default_style,
            "PLC-PlaceDetails",
            FONT_SERIF,
            10.0,
            0,
            &|para| {
                para.set_first_indent(0.0);
                para.set_left_margin(1.5);
            },
            "The style used for details.",
        );
        // `__column_title_style`
        paragraph(
            default_style,
            "PLC-ColumnTitle",
            FONT_SERIF,
            10.0,
            1,
            &|para| {
                para.set_first_indent(0.0);
                para.set_left_margin(0.0);
            },
            "The basic style used for table headings.",
        );
        // `__section_style`
        paragraph(
            default_style,
            "PLC-Section",
            FONT_SERIF,
            10.0,
            0,
            &|para| {
                para.set_first_indent(-1.5);
                para.set_left_margin(1.5);
                para.set_top_margin(0.5);
                para.set_bottom_margin(0.25);
            },
            "The basic style used for the text display.",
        );

        // `__event_table_style`
        let mut table = TableStyle::new();
        table.set_width(100);
        table.set_columns(4);
        for (i, width) in [25, 15, 35, 25].into_iter().enumerate() {
            table.set_column_width(i, width);
        }
        default_style.add_table_style("PLC-EventTable", &table);
        table.set_width(100);
        table.set_columns(4);
        for (i, width) in [35, 15, 25, 25].into_iter().enumerate() {
            table.set_column_width(i, width);
        }
        default_style.add_table_style("PLC-PersonTable", &table);

        // `__details_style`
        paragraph(
            default_style,
            "PLC-Details",
            FONT_SERIF,
            10.0,
            0,
            &|_| {},
            "The style used for the items and values.",
        );

        // `__cell_style`
        let cell = TableCellStyle::new();
        default_style.add_cell_style("PLC-Cell", &cell);

        // `__table_column_style`
        let mut cell = TableCellStyle::new();
        cell.set_bottom_border(1);
        default_style.add_cell_style("PLC-TableColumn", &cell);
    }
}
