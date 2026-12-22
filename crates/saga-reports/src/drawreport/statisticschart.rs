//! Port of gramps/plugins/drawreport/statisticschart.py: the statistics charts (`statistics_chart`).
//!
//! The selection and content are Gramps': the people of the filter, gender and birth years (`Extract.collect_data`), the values each chart counts (the extractors of `Extract`), their sorting (`index_items`), which charts are pies and which are bars, and every text Gramps writes (headings, filter name, living people, legend, item labels), recorded as [`Statistics`]. The drawing is Saga's (`port/notes.md`, M8): `draw_wedge`, `draw_pie_chart`, `draw_legend` and the layout of `output_piechart` and `output_barchart` are not ported, nor the page breaks of a long bar chart, which follow from that layout; Saga draws each chart whole.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]), as `RelGraphOptions` does; `CacheProxyDb` only caches reads and is not ported.

use std::collections::HashMap;
use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::pyvalue::PyValue;
use saga_date::date::{Calendar, Date};
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;

use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark};
use crate::docgen::{
    FONT_SANS_SERIF, FONT_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, PARA_ALIGN_LEFT,
    ParagraphStyle, StyleSheet,
};
use crate::drawreport::ancestortree::{report_error, value_of};
pub use crate::graph::relgraph::PersonOfId;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::get_person_filters;
use crate::{tr, trc};

/// `_options.SORT_VALUE`: sort the items by their count.
pub const SORT_VALUE: i64 = 0;
/// `_options.SORT_KEY`: sort the items by their name.
pub const SORT_KEY: i64 = 1;

/// `_T_(value, context)`: a deferred translation.
fn t_(value: &str, context: &str) -> String {
    if context.is_empty() {
        value.to_owned()
    } else {
        format!("{context}\x04{value}")
    }
}

/// How a chart reads a person (the "type method" of an extractor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TypeFunc {
    Person,
    Birth,
    Death,
    MarriageHandles,
    AnyFamilyHandles,
    ChildHandles,
    EventHandles,
}

/// What a chart counts (the "data method" of an extractor).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DataFunc {
    Title,
    Surname,
    Forename,
    Gender,
    Year,
    Month,
    Place,
    Places,
    HandleCount,
    FirstChildAge,
    LastChildAge,
    EventAges,
    DeathAge,
    PersonAge,
    EventType,
}

/// `Extract.extractors`: the option's name, the chart's name (deferred translation), its type and data methods, in Gramps' order.
fn extractors() -> Vec<(&'static str, String, TypeFunc, DataFunc)> {
    use DataFunc as D;
    use TypeFunc as T;
    vec![
        ("data_title", t_("Title", "person"), T::Person, D::Title),
        ("data_sname", t_("Surname", ""), T::Person, D::Surname),
        ("data_fname", t_("Forename", ""), T::Person, D::Forename),
        ("data_gender", t_("Gender", ""), T::Person, D::Gender),
        ("data_byear", t_("Birth year", ""), T::Birth, D::Year),
        ("data_dyear", t_("Death year", ""), T::Death, D::Year),
        ("data_bmonth", t_("Birth month", ""), T::Birth, D::Month),
        ("data_dmonth", t_("Death month", ""), T::Death, D::Month),
        ("data_bplace", t_("Birth place", ""), T::Birth, D::Place),
        ("data_dplace", t_("Death place", ""), T::Death, D::Place),
        (
            "data_mplace",
            t_("Marriage place", ""),
            T::MarriageHandles,
            D::Places,
        ),
        (
            "data_mcount",
            t_("Number of relationships", ""),
            T::AnyFamilyHandles,
            D::HandleCount,
        ),
        (
            "data_fchild",
            t_("Age when first child born", ""),
            T::ChildHandles,
            D::FirstChildAge,
        ),
        (
            "data_lchild",
            t_("Age when last child born", ""),
            T::ChildHandles,
            D::LastChildAge,
        ),
        (
            "data_ccount",
            t_("Number of children", ""),
            T::ChildHandles,
            D::HandleCount,
        ),
        (
            "data_mage",
            t_("Age at marriage", ""),
            T::MarriageHandles,
            D::EventAges,
        ),
        ("data_dage", t_("Age at death", ""), T::Person, D::DeathAge),
        ("data_age", t_("Age", ""), T::Person, D::PersonAge),
        (
            "data_etypes",
            t_("Event type", ""),
            T::EventHandles,
            D::EventType,
        ),
    ]
}

/// The year of the clock, `time.localtime()[0]`.
fn this_year() -> i64 {
    let secs = saga_db::clock::time() as i64;
    // 2440588 is the serial day number of 1970-01-01.
    let (year, _, _) = saga_date::gcalendar::gregorian_ymd(2_440_588 + secs.div_euclid(86_400));
    year
}

/// `config.get("preferences.calendar-format-report")`.
fn report_calendar() -> Calendar {
    let calendar = saga_calc::config::config()
        .get("preferences.calendar-format-report")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    Calendar::ALL
        .get(calendar as usize)
        .copied()
        .unwrap_or_default()
}

/// `date.to_calendar(calendar)`.
fn to_calendar(date: &Date, calendar: Calendar) -> Date {
    let mut converted = date.clone();
    converted.convert_calendar(calendar, true);
    converted
}

/// `StatisticsChartOptions`.
#[derive(Clone)]
pub struct StatisticsChartOptions {
    person_of_id: PersonOfId,
}

impl StatisticsChartOptions {
    /// `StatisticsChartOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        StatisticsChartOptions { person_of_id }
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

    /// `__filter_changed`: the filter person is needed by every filter but "Entire Database".
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter");
        // "Entire Database" (as "include_single=False"); the other filters need a center person (assume custom ones too).
        menu.set_available("pid", filter_value.as_int() != Some(0));
    }
}

impl OptionsClass for StatisticsChartOptions {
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
        pid.set_help(&tr("The center person for the filter."));
        menu.add_option(&category_name, "pid", pid);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "pid",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        let mut sortby =
            MenuOption::enumerated_list(&tr("Sort chart items by"), PyValue::Int(SORT_VALUE));
        sortby.add_item(PyValue::Int(SORT_VALUE), &tr("Item count"));
        sortby.add_item(PyValue::Int(SORT_KEY), &tr("Item name"));
        sortby.set_help(&tr("Select how the statistical data is sorted."));
        menu.add_option(&category_name, "sortby", sortby);

        let mut reverse = MenuOption::boolean(&tr("Sort in reverse order"), false);
        reverse.set_help(&tr("Check to reverse the sorting order."));
        menu.add_option(&category_name, "reverse", reverse);

        let this_year = this_year();
        let number = |label: &str, value: i64| {
            MenuOption::number(
                &tr(label),
                PyValue::Int(value),
                PyValue::Int(1),
                PyValue::Int(this_year),
                PyValue::Int(1),
            )
        };
        let mut year_from = number("People Born After", 1700);
        year_from.set_help(&tr("Birth year from which to include people."));
        menu.add_option(&category_name, "year_from", year_from);

        let mut year_to = number("People Born Before", this_year);
        year_to.set_help(&tr("Birth year until which to include people"));
        menu.add_option(&category_name, "year_to", year_to);

        let mut no_years =
            MenuOption::boolean(&tr("Include people without known birth years"), false);
        no_years.set_help(&tr("Whether to include people without known birth years."));
        menu.add_option(&category_name, "no_years", no_years);

        let mut gender =
            MenuOption::enumerated_list(&tr("Genders included"), PyValue::Int(Person::UNKNOWN));
        for (value, name) in [
            (Person::UNKNOWN, "All"),
            (Person::MALE, "Men"),
            (Person::FEMALE, "Women"),
            (Person::OTHER, "Other"),
        ] {
            gender.add_item(PyValue::Int(value), &tr(name));
        }
        gender.set_help(&tr("Select which genders are included into statistics."));
        menu.add_option(&category_name, "gender", gender);

        let mut bar_items = MenuOption::number(
            &tr("Max. items for a pie"),
            PyValue::Int(8),
            PyValue::Int(0),
            PyValue::Int(20),
            PyValue::Int(1),
        );
        bar_items.set_help(&tr(
            "With fewer items pie chart and legend will be used instead of a bar chart.",
        ));
        menu.add_option(&category_name, "bar_items", bar_items);

        let mut show_empty_information =
            MenuOption::boolean(&tr("Include counts of missing information"), false);
        show_empty_information.set_help(&tr(
            "Whether to include counts of the number of people who lack the given information.",
        ));
        menu.add_option(
            &category_name,
            "show_empty_information",
            show_empty_information,
        );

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
            saga_calc::proxy::living::LivingProxyDb::MODE_INCLUDE_ALL,
            0,
            true,
        );
        stdoptions::add_localization_option(menu, &category_name);

        // The available charts, on three tabs, sorted by their translated names.
        let all = extractors();
        let third = (all.len() + 1) / 3;
        let glocale = saga_calc::grampslocale::gramps_locale();
        let mut chart_types: Vec<(String, &str)> = all
            .iter()
            .map(|(opt_name, name, _, _)| (trc(name, ""), *opt_name))
            .collect();
        chart_types.sort_by_cached_key(|(name, _)| glocale.sort_key(name));
        for (idx, (translated_option_name, opt_name)) in chart_types.into_iter().enumerate() {
            let category_name = if idx >= third * 2 {
                tr("Charts 3")
            } else if idx >= third {
                tr("Charts 2")
            } else {
                tr("Charts 1")
            };
            let mut opt = MenuOption::boolean(&translated_option_name, false);
            opt.set_help(&tr("Include charts with indicated data."));
            menu.add_option(&category_name, opt_name, opt);
        }

        // Enable a couple of charts by default.
        for name in ["data_gender", "data_ccount", "data_bmonth"] {
            menu.set_value(name, PyValue::Bool(true));
        }
    }

    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let mut fstyle = FontStyle::new();
        fstyle.set_size(10.0);
        fstyle.set_type_face(FONT_SERIF);
        let mut pstyle = ParagraphStyle::new();
        pstyle.set_font(&fstyle);
        pstyle.set_alignment(PARA_ALIGN_LEFT);
        pstyle.set_description(&tr("The style used for the items and values."));
        default_style.add_paragraph_style("SC-Text", &pstyle);

        let mut fstyle = FontStyle::new();
        fstyle.set_size(14.0);
        fstyle.set_type_face(FONT_SANS_SERIF);
        let mut pstyle = ParagraphStyle::new();
        pstyle.set_font(&fstyle);
        pstyle.set_alignment(PARA_ALIGN_CENTER);
        pstyle.set_description(&tr("The style used for the title."));
        default_style.add_paragraph_style("SC-Title", &pstyle);

        let graphic = |paragraph: Option<&str>, fill: (u8, u8, u8), width: f64| {
            let mut gstyle = GraphicsStyle::new();
            if let Some(paragraph) = paragraph {
                gstyle.set_paragraph_style(paragraph);
            }
            gstyle.set_color((0, 0, 0));
            gstyle.set_fill_color(fill);
            gstyle.set_line_width(width);
            gstyle
        };
        default_style.add_draw_style("SC-title", &graphic(Some("SC-Title"), (255, 255, 255), 0.0));
        default_style.add_draw_style("SC-text", &graphic(Some("SC-Text"), (255, 255, 255), 0.0));
        for (i, color) in PIE_COLORS.iter().enumerate() {
            default_style.add_draw_style(
                &format!("SC-color-{i}"),
                &graphic(Some("SC-Text"), *color, 0.8),
            );
        }
        default_style.add_draw_style("SC-bar", &graphic(None, (255, 0, 0), 0.8));
        default_style.add_draw_style("SC-legend", &graphic(Some("SC-Text"), (255, 255, 255), 0.0));
    }
}

/// The fill colours of `SC-color-0` to `SC-color-6`: red, orange, green, violet, yellow, blue, gray.
pub const PIE_COLORS: [(u8, u8, u8); 7] = [
    (255, 0, 0),
    (255, 158, 33),
    (0, 178, 0),
    (123, 0, 123),
    (255, 255, 0),
    (0, 105, 214),
    (210, 204, 210),
];

/// The keys `output_barchart` hides without `show_empty_information`.
const EXCLUDED_KEYS: [&str; 5] = [
    "(Preferred) forename missing",
    "Date(s) missing",
    "Personal information missing",
    "Birth missing",
    "Children missing",
];

/// Whether Gramps draws a chart as a pie (`output_piechart`) or as bars (`output_barchart`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartKind {
    Pie,
    Bar,
}

/// An item of a chart: a value and the number of people who have it.
#[derive(Debug, Clone, PartialEq)]
pub struct StatItem {
    /// The value as Gramps counts it, untranslated for Gramps' own messages (such as "Date(s) missing"), padded for counts and ages (such as " 12" or " 30-31").
    pub key: String,
    pub count: i64,
    /// The text Gramps writes for it, `"%s (%d)" % (self._(key), count)`: after a bar, or in the pie's legend.
    pub label: String,
}

/// A chart, on its own page.
#[derive(Debug, Clone, PartialEq)]
pub struct StatChart {
    /// The option of the extractor, such as `data_gender`.
    pub extractor: String,
    pub kind: ChartKind,
    /// The heading (`title1`): the chart's name and who it covers, such as "Gender -- Persons born 1700-2026".
    pub heading: String,
    /// The heading's index mark, level 2.
    pub mark: IndexMark,
    /// The filter's name in parentheses, the second line of the title.
    pub filter_name: String,
    /// How living people are handled, the third line of the title.
    pub living_desc: String,
    /// The header of the bars, or the title of the pie's legend: "%s (persons):".
    pub legend_title: String,
    /// The items in Gramps' order, after its sorting; for a bar chart, without the missing information unless `show_empty_information`.
    pub items: Vec<StatItem>,
}

impl StatChart {
    /// The graphics style of the item at `index`: `SC-color-N` (N from 0 to 6, in turn) for a pie's wedge and legend swatch, `SC-bar` for a bar.
    pub fn item_style(&self, index: usize) -> String {
        match self.kind {
            ChartKind::Pie => format!("SC-color-{}", index % PIE_COLORS.len()),
            ChartKind::Bar => "SC-bar".to_owned(),
        }
    }
}

/// What `StatisticsChart.write_report` draws, without its layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Statistics {
    /// The report's index mark ("Statistics Charts", level 1), on the first chart's page.
    pub toc_mark: IndexMark,
    /// The charts, in Gramps' order (sorted by heading).
    pub charts: Vec<StatChart>,
}

/// `estimate_age(dbase, person, end_handle, start_handle, today)`: the lower and upper bounds of the person's age at the end event (the death by default) from the start event (the birth by default), `(-1, -1)` when it cannot be told. `today` stands for a missing end event.
pub fn estimate_age(
    dbase: &dyn ReadDb,
    person: &Person,
    end_handle: Option<&str>,
    start_handle: Option<&str>,
    today: Option<&Date>,
) -> Result<(i64, i64), ReportError> {
    let calendar = report_calendar();
    let bhandle = match start_handle {
        Some(h) if !h.is_empty() => Some(h.to_owned()),
        _ => person.get_birth_ref().and_then(|r| r.r#ref.clone()),
    };
    let dhandle = match end_handle {
        Some(h) if !h.is_empty() => Some(h.to_owned()),
        _ => person.get_death_ref().and_then(|r| r.r#ref.clone()),
    };
    // If either of the events is not defined, return an error message.
    let Some(bhandle) = bhandle.filter(|h| !h.is_empty()) else {
        return Ok((-1, -1));
    };
    let bevent = dbase
        .get_event_from_handle(&bhandle)
        .map_err(report_error)?;
    let bdata = to_calendar(&bevent.date, calendar);
    let ddata = match dhandle.filter(|h| !h.is_empty()) {
        Some(dhandle) => {
            let devent = dbase
                .get_event_from_handle(&dhandle)
                .map_err(report_error)?;
            to_calendar(&devent.date, calendar)
        }
        None => match today {
            Some(today) => today.clone(),
            None => return Ok((-1, -1)),
        },
    };
    // If the date is not valid, or a year is not valid, return an error message.
    if !bdata.get_valid() || !ddata.get_valid() {
        return Ok((-1, -1));
    }
    if !bdata.get_year_valid() || !ddata.get_year_valid() {
        return Ok((-1, -1));
    }
    let (bstart, bstop) = (bdata.get_start_date(), bdata.get_stop_date());
    let (dstart, dstop) = (ddata.get_start_date(), ddata.get_stop_date());
    let calc_diff = |low: saga_date::date::Dmy, high: saga_date::date::Dmy| {
        if (low.month, low.day) > (high.month, high.day) {
            high.year - low.year - 1
        } else {
            high.year - low.year
        }
    };
    let empty = Date::EMPTY;
    Ok(if bstop == empty && dstop == empty {
        let lower = calc_diff(bstart, dstart);
        (lower, lower)
    } else if bstop == empty {
        (calc_diff(bstart, dstart), calc_diff(bstart, dstop))
    } else if dstop == empty {
        (calc_diff(bstop, dstart), calc_diff(bstart, dstart))
    } else {
        (calc_diff(bstop, dstart), calc_diff(bstart, dstop))
    })
}

/// What a type method returns: the person, an event, or the person with a list of handles; `None` for nothing.
enum Obj {
    Person,
    Event(Box<saga_model::event::Event>),
    Handles(Vec<Handle>),
}

/// `Extract`, during `collect_data`: the database, the report's locale and calendar.
struct Extract<'a> {
    db: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    calendar: Calendar,
    today: Date,
}

impl Extract<'_> {
    /// `estimate_age` of `Extract`: the age (range) as text, padded so that it can be sorted, or an error message.
    fn estimate_age(
        &self,
        person: &Person,
        end: Option<&str>,
        begin: Option<&str>,
    ) -> Result<String, ReportError> {
        let age = estimate_age(self.db, person, end, begin, Some(&self.today))?;
        Ok(if age.0 < 0 || age.1 < 0 {
            // Inadequate information.
            t_("Date(s) missing", "")
        } else if age.0 == age.1 {
            // Exact year.
            format!("{:>3}", age.0)
        } else {
            // Minimum and maximum.
            format!("{:>3}-{}", age.0, age.1)
        })
    }

    /// The type method of a chart.
    fn get_object(&self, func: TypeFunc, person: &Person) -> Result<Option<Obj>, ReportError> {
        let event =
            |r: Option<&saga_model::eventref::EventRef>| -> Result<Option<Obj>, ReportError> {
                match r.and_then(|r| r.r#ref.as_ref()) {
                    Some(h) => Ok(Some(Obj::Event(Box::new(
                        self.db.get_event_from_handle(h).map_err(report_error)?,
                    )))),
                    None => Ok(None),
                }
            };
        let handles = |list: Vec<Handle>| Some(Obj::Handles(list));
        Ok(match func {
            TypeFunc::Person => Some(Obj::Person),
            TypeFunc::Birth => event(person.get_birth_ref())?,
            TypeFunc::Death => event(person.get_death_ref())?,
            TypeFunc::ChildHandles => {
                // `get_child_handles`: the children of every family of the person, biological or not.
                let mut children = Vec::new();
                for fam_handle in person.get_family_handle_list() {
                    let fam = self
                        .db
                        .get_family_from_handle(fam_handle)
                        .map_err(report_error)?;
                    for child_ref in fam.get_child_ref_list() {
                        children.push(child_ref.r#ref.clone().unwrap_or_default());
                    }
                }
                (!children.is_empty()).then_some(children).and_then(handles)
            }
            TypeFunc::MarriageHandles => {
                // `get_marriage_handles`: the marriage events of the person's married families.
                let mut marriages = Vec::new();
                for family_handle in person.get_family_handle_list() {
                    let family = self
                        .db
                        .get_family_from_handle(family_handle)
                        .map_err(report_error)?;
                    if family.get_relationship().value() == FamilyRelType::MARRIED {
                        for event_ref in family.get_event_ref_list() {
                            let handle = event_ref.r#ref.clone().unwrap_or_default();
                            let event = self
                                .db
                                .get_event_from_handle(&handle)
                                .map_err(report_error)?;
                            let role = event_ref.get_role();
                            if event.get_type().value() == EventType::MARRIAGE
                                && (role.is_family() || role.is_primary())
                            {
                                marriages.push(handle);
                            }
                        }
                    }
                }
                (!marriages.is_empty())
                    .then_some(marriages)
                    .and_then(handles)
            }
            TypeFunc::AnyFamilyHandles => {
                let families = person.get_family_handle_list().clone();
                (!families.is_empty()).then_some(families).and_then(handles)
            }
            TypeFunc::EventHandles => {
                let events: Vec<Handle> = person
                    .get_event_ref_list()
                    .iter()
                    .map(|r| r.r#ref.clone().unwrap_or_default())
                    .collect();
                (!events.is_empty()).then_some(events).and_then(handles)
            }
        })
    }

    /// `get_sorted_child_ages`: the ages (as text, sorted as text) at the children's births, and an error for each child without a birth.
    fn get_sorted_child_ages(
        &self,
        person: &Person,
        child_handles: &[Handle],
    ) -> Result<(Vec<String>, Vec<String>), ReportError> {
        let mut ages = Vec::new();
        let mut errors = Vec::new();
        for child_handle in child_handles {
            let child = self
                .db
                .get_person_from_handle(child_handle)
                .map_err(report_error)?;
            match child.get_birth_ref().and_then(|r| r.r#ref.as_deref()) {
                Some(birth) => ages.push(self.estimate_age(person, Some(birth), None)?),
                None => errors.push(t_("Birth missing", "")),
            }
        }
        ages.sort();
        Ok((ages, errors))
    }

    /// The month names of a calendar, `CAL_TO_LONG_MONTHS_NAMES` of `get_month`.
    fn month_name(&self, calendar: Calendar, month: i64) -> String {
        let ds = &self.locale.ldd.base().ds;
        let names = match calendar {
            Calendar::Gregorian | Calendar::Julian | Calendar::Swedish => &ds.long_months,
            Calendar::Hebrew => &ds.hebrew,
            Calendar::French => &ds.french,
            Calendar::Persian => &ds.persian,
            Calendar::Islamic => &ds.islamic,
        };
        usize::try_from(month)
            .ok()
            .and_then(|m| names.get(m))
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    /// `display_event` of the place displayer: the place of an event, "" for none.
    fn place_of(&self, event: &saga_model::event::Event) -> Result<String, ReportError> {
        saga_calc::display_place::displayer()
            .display_event(self.db, Some(event), -1)
            .map_err(report_error)
    }

    /// The data method of a chart: the values of the object.
    fn get_values(
        &self,
        func: DataFunc,
        person: &Person,
        obj: &Obj,
    ) -> Result<Vec<String>, ReportError> {
        let handles = || match obj {
            Obj::Handles(h) => h.as_slice(),
            _ => &[],
        };
        let event = || match obj {
            Obj::Event(e) => Some(e),
            _ => None,
        };
        Ok(match func {
            DataFunc::Title => {
                // TODO of Gramps: return all titles, not just primary ones.
                let title = person.get_primary_name().get_title();
                if title.is_empty() {
                    vec![t_("(Preferred) title missing", "")]
                } else {
                    vec![title.to_owned()]
                }
            }
            DataFunc::Forename => {
                let firstnames = person.get_primary_name().get_first_name().trim();
                if firstnames.is_empty() {
                    vec![t_("(Preferred) forename missing", "")]
                } else {
                    firstnames.split_whitespace().map(str::to_owned).collect()
                }
            }
            DataFunc::Surname => {
                use saga_model::surnamebase::SurnameBase;
                let surnames = person.get_primary_name().get_surname();
                let surnames = surnames.trim();
                if surnames.is_empty() {
                    vec![t_("(Preferred) surname missing", "")]
                } else {
                    surnames.split_whitespace().map(str::to_owned).collect()
                }
            }
            DataFunc::Gender => vec![match person.gender {
                Person::MALE => t_("Men", ""),
                Person::FEMALE => t_("Women", ""),
                Person::OTHER => t_("Other", ""),
                _ => t_("Gender unknown", ""),
            }],
            DataFunc::Year => {
                let event = event().expect("an event");
                // `if date:` always holds: a `Date` has no truth value of its own.
                let year = to_calendar(&event.date, self.calendar).get_year();
                if year != 0 {
                    // The localized year.
                    vec![self.locale.get_date(&Date::from_year(year))]
                } else {
                    vec![t_("Date(s) missing", "")]
                }
            }
            DataFunc::Month => {
                let event = event().expect("an event");
                let month = event.date.get_month();
                if month != 0 {
                    vec![self.month_name(event.date.get_calendar(), month)]
                } else {
                    vec![t_("Date(s) missing", "")]
                }
            }
            DataFunc::Place => {
                let event = event().expect("an event");
                let place = if event.place.is_empty() {
                    String::new()
                } else {
                    self.place_of(event)?
                };
                if place.is_empty() {
                    vec![t_("Place missing", "")]
                } else {
                    vec![place]
                }
            }
            DataFunc::Places => {
                let mut places = Vec::new();
                for event_handle in handles() {
                    let event = self
                        .db
                        .get_event_from_handle(event_handle)
                        .map_err(report_error)?;
                    if event.place.is_empty() {
                        places.push(t_("Place missing", ""));
                    } else {
                        let place = self.place_of(&event)?;
                        if !place.is_empty() {
                            places.push(place);
                        }
                    }
                }
                places
            }
            DataFunc::PersonAge => match person.get_death_ref() {
                None => vec![self.estimate_age(person, None, None)?],
                Some(_) => vec![t_("Already dead", "")],
            },
            DataFunc::DeathAge => match person.get_death_ref() {
                Some(death_ref) => {
                    let death = death_ref.r#ref.clone().unwrap_or_default();
                    vec![self.estimate_age(person, Some(&death), None)?]
                }
                None => vec![t_("Still alive", "")],
            },
            DataFunc::EventAges => {
                let mut ages = Vec::new();
                for h in handles() {
                    ages.push(self.estimate_age(person, Some(h), None)?);
                }
                if ages.is_empty() {
                    vec![t_("Events missing", "")]
                } else {
                    ages
                }
            }
            DataFunc::EventType => {
                let mut types = Vec::new();
                for event_handle in handles() {
                    let event = self
                        .db
                        .get_event_from_handle(event_handle)
                        .map_err(report_error)?;
                    types.push(self.locale.tr(&event.get_type().xml_str()));
                }
                if types.is_empty() {
                    vec![t_("Events missing", "")]
                } else {
                    types
                }
            }
            DataFunc::FirstChildAge | DataFunc::LastChildAge => {
                let (ages, mut errors) = self.get_sorted_child_ages(person, handles())?;
                let age = if func == DataFunc::FirstChildAge {
                    ages.first()
                } else {
                    ages.last()
                };
                match age {
                    Some(age) => {
                        errors.push(age.clone());
                        errors
                    }
                    None => vec![t_("Children missing", "")],
                }
            }
            DataFunc::HandleCount => vec![format!("{:>3}", handles().len())],
        })
    }

    /// `get_birth`.
    fn get_birth(&self, person: &Person) -> Result<Option<saga_model::event::Event>, ReportError> {
        match person.get_birth_ref().and_then(|r| r.r#ref.as_ref()) {
            Some(h) => Ok(Some(
                self.db.get_event_from_handle(h).map_err(report_error)?,
            )),
            None => Ok(None),
        }
    }

    /// `get_death`.
    fn get_death(&self, person: &Person) -> Result<Option<saga_model::event::Event>, ReportError> {
        match person.get_death_ref().and_then(|r| r.r#ref.as_ref()) {
            Some(h) => Ok(Some(
                self.db.get_event_from_handle(h).map_err(report_error)?,
            )),
            None => Ok(None),
        }
    }
}

/// A chart being collected: its option, its name, the counts of its values (in insertion order), its methods.
struct Table {
    extractor: &'static str,
    name: String,
    counts: Vec<(String, i64)>,
    index: HashMap<String, usize>,
    type_func: TypeFunc,
    data_func: DataFunc,
}

impl Table {
    fn add(&mut self, key: String) {
        match self.index.get(&key) {
            Some(&i) => self.counts[i].1 += 1,
            None => {
                self.index.insert(key.clone(), self.counts.len());
                self.counts.push((key, 1));
            }
        }
    }
}

/// `index_items(data, sort, reverse)`: the keys sorted by name, then (stably) by count when sorting by count.
fn index_items(counts: &[(String, i64)], sort: i64, reverse: bool) -> Vec<(String, i64)> {
    let mut index = counts.to_vec();
    if reverse {
        index.sort_by(|a, b| b.0.cmp(&a.0));
    } else {
        index.sort_by(|a, b| a.0.cmp(&b.0));
    }
    if sort == SORT_VALUE {
        // Python's `sort(reverse=True)` keeps equal items in their order, as a stable sort on the reversed comparison does.
        if reverse {
            index.sort_by_key(|a| std::cmp::Reverse(a.1));
        } else {
            index.sort_by_key(|a| a.1);
        }
    }
    index
}

/// `StatisticsChart.__init__` after the locale and the proxies, and `write_report` up to the drawing: the people of the filter, the values each chart counts, sorted, and the texts of each chart. `database` is the report's database (behind the privacy and living proxies of the options), `locale` the report's locale.
pub fn make_statistics(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
) -> Result<Statistics, ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let get_bool = |name: &str| value_of(menu, name).truth();

    let filter = menu
        .get_option_by_name("filter")
        .and_then(|o| o.get_filter())
        .cloned()
        .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;
    // `self.filter.get_name(self._locale)`: a deferred filter's name is translated in the report's language.
    let filter_title = match &filter.name_pair {
        Some((message, name)) => {
            let message = locale.translation.gettext(message, "");
            if name.is_empty() {
                message
            } else {
                message.replacen("%s", name, 1)
            }
        }
        None => filter.name.clone(),
    };
    let fil_name = format!("({filter_title})");

    let bar_items = get_int("bar_items");
    let show_empty_information = get_bool("show_empty_information");
    let year_from = get_int("year_from");
    let year_to = get_int("year_to");
    let gender = get_int("gender");

    let living_value = value_of(menu, "living_people");
    let living_desc = menu
        .get_option_by_name("living_people")
        .and_then(|o| {
            o.get_items(true)
                .iter()
                .find(|(value, _)| value.py_eq(&living_value))
                .map(|(_, description)| locale.tr(description))
        })
        .unwrap_or_default();
    let living_desc =
        locale
            .tr("(Living people: %(option_name)s)")
            .replacen("%(option_name)s", &living_desc, 1);

    // The title needs both the data extraction method's name and the gender's name.
    let genders = match gender {
        Person::MALE => Some(locale.tr("Men")),
        Person::FEMALE => Some(locale.tr("Women")),
        Person::OTHER => Some(locale.tr("Other")),
        _ => None,
    };
    let mut span_string = match genders {
        Some(genders) => locale.tr("%s born").replacen("%s", &genders, 1),
        None => locale.tr("Persons born"),
    };
    span_string.push_str(&format!(
        " {}-{}",
        locale.get_date(&Date::from_year(year_from)),
        locale.get_date(&Date::from_year(year_to))
    ));

    let all = database.get_person_handles();
    let people = filter
        .apply(database, Some(&all), false)
        .map_err(report_error)?;

    // `Extract.collect_data`.
    let extract = Extract {
        db: database,
        locale,
        calendar: report_calendar(),
        today: saga_calc::alive::today(),
    };
    let mut tables: Vec<Table> = extractors()
        .into_iter()
        .filter(|(opt, ..)| get_bool(opt))
        .map(|(extractor, name, type_func, data_func)| Table {
            extractor,
            name,
            counts: Vec::new(),
            index: HashMap::new(),
            type_func,
            data_func,
        })
        .collect();
    let no_years = get_bool("no_years");
    for person_handle in &people {
        let person = database
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;
        // Whether the person has a suitable gender.
        if person.gender != gender && gender != Person::UNKNOWN {
            continue;
        }
        // Whether the birth year is within the required range.
        let Some(birth) = extract.get_birth(&person)? else {
            continue;
        };
        if birth.date.get_year_valid() {
            let year = to_calendar(&birth.date, extract.calendar).get_year();
            if !(year >= year_from && year <= year_to) {
                continue;
            }
        } else {
            // If the death is before the range, the person is out of range too.
            let Some(death) = extract.get_death(&person)? else {
                continue;
            };
            if death.date.get_year_valid()
                && to_calendar(&death.date, extract.calendar).get_year() < year_from
            {
                continue;
            }
            if !no_years {
                // Do not accept people not known to be in range.
                continue;
            }
        }
        // `get_person_data`.
        for table in &mut tables {
            let values = match extract.get_object(table.type_func, &person)? {
                Some(obj) => extract.get_values(table.data_func, &person, &obj)?,
                None => vec![t_("Personal information missing", "")],
            };
            for key in values {
                table.add(key);
            }
        }
    }

    let sortby = get_int("sortby");
    let reverse = get_bool("reverse");
    let mut charts: Vec<(String, StatChart)> = Vec::new();
    for table in tables {
        let lookup = index_items(&table.counts, sortby, reverse);
        let heading = format!("{} -- {}", locale.tr(&table.name), span_string);
        let kind = if (lookup.len() as i64) < bar_items {
            ChartKind::Pie
        } else {
            ChartKind::Bar
        };
        let items = lookup
            .into_iter()
            .filter(|(key, _)| {
                kind == ChartKind::Pie
                    || show_empty_information
                    || !EXCLUDED_KEYS.contains(&key.as_str())
            })
            .map(|(key, count)| StatItem {
                label: format!("{} ({count})", locale.tr(&key)),
                key,
                count,
            })
            .collect();
        let legend_title = locale
            .tr("%s (persons):")
            .replacen("%s", &locale.tr(&table.name), 1);
        charts.push((
            heading.clone(),
            StatChart {
                extractor: table.extractor.to_owned(),
                kind,
                mark: IndexMark::new(&heading, INDEX_TYPE_TOC, 2),
                heading,
                filter_name: fil_name.clone(),
                living_desc: living_desc.clone(),
                legend_title,
                items,
            },
        ));
    }
    // `sorted(self.data)`: the headings differ, so they alone decide.
    charts.sort_by(|a, b| a.0.cmp(&b.0));

    Ok(Statistics {
        toc_mark: IndexMark::new(&locale.tr("Statistics Charts"), INDEX_TYPE_TOC, 1),
        charts: charts.into_iter().map(|(_, chart)| chart).collect(),
    })
}

/// `StatisticsChart(database, options, user)` then `write_report`, up to the drawing: the report's locale (`trans`), its database behind the privacy and living proxies, and the charts. `name_formats` are the tree's name formats. Gramps also puts the database behind a `CacheProxyDb`, which changes nothing it reads.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
) -> Result<Statistics, ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let locale = report_locale(&trans, name_formats, name_format);
    stdoptions::with_report_database(database, menu, Some(&locale.locale), &mut |db| {
        make_statistics(db, menu, &locale)
    })
}

/// A chart as Saga draws it (`saga_chart::plot`): the heading, filter name and living people line as its title, Gramps' legend title as its caption, an item per counted value with its text as Gramps writes it (without the count, which Saga writes beside the bar, or with its share in the pie's legend).
pub fn plot(chart: &StatChart) -> saga_chart::plot::Plot {
    use saga_chart::plot::{Plot, PlotItem, PlotKind};
    let total: i64 = chart.items.iter().map(|i| i.count).sum();
    let kind = match chart.kind {
        ChartKind::Pie => PlotKind::Pie,
        ChartKind::Bar => PlotKind::Bar,
    };
    let items = chart
        .items
        .iter()
        .map(|item| {
            let suffix = format!(" ({})", item.count);
            let label = item
                .label
                .strip_suffix(&suffix)
                .unwrap_or(&item.label)
                .trim()
                .to_owned();
            let value_text = match kind {
                PlotKind::Bar => item.count.to_string(),
                PlotKind::Pie if total > 0 => format!(
                    "{} ({:.0} %)",
                    item.count,
                    100.0 * item.count as f64 / total as f64
                ),
                PlotKind::Pie => item.count.to_string(),
            };
            PlotItem {
                label,
                value: item.count as f64,
                value_text,
            }
        })
        .collect();
    Plot {
        kind,
        title: [&chart.heading, &chart.filter_name, &chart.living_desc]
            .into_iter()
            .filter(|l| !l.trim().is_empty())
            .cloned()
            .collect(),
        items,
        caption: Some(chart.legend_title.trim_end_matches(':').to_owned()),
    }
}

/// The pages of the report: each chart from a new page, a long bar chart over as many pages of `usable_height_cm` as it needs, as Gramps prints them.
pub fn pages(
    statistics: &Statistics,
    theme: &saga_chart::style::Theme,
    usable_height_cm: f64,
) -> Vec<saga_chart::scene::Scene> {
    statistics
        .charts
        .iter()
        .flat_map(|c| {
            saga_chart::plot::render_pages(&plot(c), theme, (usable_height_cm * 10.0) as f32)
        })
        .collect()
}
