//! Port of gramps/plugins/drawreport/timeline.py: the timeline chart (`timeline`).
//!
//! The selection and content are Gramps': the people the filter chooses, in the order of the sort option (`write_report`, `generate_timeline`), each with the name and the birth and death years Gramps marks; the range of years (`find_year_range`), the six columns and their year labels (`build_grid`, `draw_year_headings`), the titles (`draw_title`) and the heading without dates (`draw_no_date_heading`), recorded as [`TimeLine`]. The drawing is Saga's (`port/notes.md`, M8): `saga-chart` lays out its own time axis from the model, so the name widths (`name_size`), positions and page breaks of Gramps are not ported.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]), as `TimeLineOptions` keeps the database; the filter's matches come sorted by handle, where Gramps gives them in the order of a Python `set`, which decides the order of people whose sort keys are equal. `CacheProxyDb` only caches reads and is not ported.

use std::rc::Rc;

use saga_calc::dbread::ReadDb;
use saga_calc::filters::GenericFilter;
use saga_calc::pyvalue::PyValue;
use saga_calc::sort::Sort;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_date::date::{Calendar, Date};

use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark};
use crate::docgen::{
    DASHED, FONT_SANS_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, ParagraphStyle,
    StyleSheet,
};
use crate::drawreport::ancestortree::{report_error, value_of};
use crate::drawreport::chartstyle::CivilLights;
pub use crate::graph::relgraph::PersonOfId;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_filters, get_person_mark};
use crate::{tr, trc};

/// The values of the option `sortby`.
pub const SORT_BY_BIRTH_DATE: i64 = 0;
pub const SORT_BY_NAME: i64 = 1;

/// `_get_sort_functions`: the names of the sort orders, deferred translations in the context "sorted by".
const SORT_NAMES: [&str; 2] = ["sorted by\x04Birth Date", "sorted by\x04Name"];

/// `TimeLineOptions`.
#[derive(Clone)]
pub struct TimeLineOptions {
    person_of_id: PersonOfId,
}

impl TimeLineOptions {
    /// `TimeLineOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        TimeLineOptions { person_of_id }
    }

    /// `__update_filters`: the filters of the person `pid`, named in the option's name format.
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

    /// `__filter_changed`: the person is needed by every filter but "Entire Database".
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter");
        // "Entire Database" (as "include_single=False"); the other filters need a center person (assume custom ones too).
        menu.set_available("pid", filter_value.as_int() != Some(0));
    }
}

impl OptionsClass for TimeLineOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut filter = MenuOption::filter(&tr("Filter"), 0);
        filter.set_help(&tr("Determines what people are included in the report"));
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

        let mut sortby = MenuOption::enumerated_list(&tr("Sort by"), PyValue::Int(0));
        for (idx, item) in SORT_NAMES.iter().enumerate() {
            sortby.add_item(PyValue::Int(idx as i64), &trc(item, ""));
        }
        sortby.set_help(&tr("Sorting method to use"));
        menu.add_option(&category_name, "sortby", sortby);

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
        // Saga's own.
        crate::drawreport::chartstyle::add_civil_lights(menu);
    }

    fn make_default_style(&self, default_style: &mut StyleSheet) {
        // Paragraph styles.
        let paragraph = |size: f64, centred: bool, description: &str| {
            let mut fstyle = FontStyle::new();
            fstyle.set_size(size);
            fstyle.set_type_face(FONT_SANS_SERIF);
            let mut pstyle = ParagraphStyle::new();
            pstyle.set_font(&fstyle);
            if centred {
                pstyle.set_alignment(PARA_ALIGN_CENTER);
            }
            pstyle.set_description(&tr(description));
            pstyle
        };
        default_style.add_paragraph_style(
            "TLG-Name",
            &paragraph(10.0, false, "The basic style used for the text display."),
        );
        default_style.add_paragraph_style(
            "TLG-Label",
            &paragraph(8.0, true, "The style used for the section headers."),
        );
        default_style.add_paragraph_style(
            "TLG-Title",
            &paragraph(14.0, true, "The style used for the title."),
        );

        // Graphic styles: TLG-grid, the dashed lines of the grid; TLG-line, the birth marker; TLG-solid, the filled death marker; open, the line between them; TLG-text, TLG-title and TLG-label, the names, titles and year labels.
        let mut gstyle = GraphicsStyle::new();
        gstyle.set_line_width(0.5);
        gstyle.set_color((0, 0, 0));
        default_style.add_draw_style("TLG-line", &gstyle);

        let mut gstyle = GraphicsStyle::new();
        gstyle.set_line_width(0.5);
        gstyle.set_color((0, 0, 0));
        gstyle.set_fill_color((0, 0, 0));
        default_style.add_draw_style("TLG-solid", &gstyle);

        let mut gstyle = GraphicsStyle::new();
        gstyle.set_line_width(0.5);
        gstyle.set_color((0, 0, 0));
        gstyle.set_fill_color((255, 255, 255));
        default_style.add_draw_style("open", &gstyle);

        let mut gstyle = GraphicsStyle::new();
        gstyle.set_line_width(0.5);
        gstyle.set_line_style(DASHED);
        gstyle.set_color((0, 0, 0));
        default_style.add_draw_style("TLG-grid", &gstyle);

        for (name, paragraph) in [
            ("TLG-text", "TLG-Name"),
            ("TLG-title", "TLG-Title"),
            ("TLG-label", "TLG-Label"),
        ] {
            let mut gstyle = GraphicsStyle::new();
            gstyle.set_paragraph_style(paragraph);
            gstyle.set_color((0, 0, 0));
            gstyle.set_fill_color((255, 255, 255));
            gstyle.set_line_width(0.0);
            default_style.add_draw_style(name, &gstyle);
        }
    }
}

/// `TimeLineOptions.get_subject`: the name of the chosen filter.
pub fn get_subject(menu: &Menu) -> String {
    menu.get_option_by_name("filter")
        .and_then(|o| o.get_filter())
        .map(GenericFilter::get_name)
        .unwrap_or_default()
}

/// A person of the chart, in the order Gramps draws them.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeRow {
    pub handle: String,
    pub gramps_id: String,
    /// The name, in the report's name format (`TLG-text`).
    pub name: String,
    /// The person's index entry (`get_person_mark`).
    pub mark: Option<IndexMark>,
    /// The year of the birth (or its fallback) in the report's calendar, when Gramps draws its marker (`TLG-line`): `None` when there is no such event or its year is 0.
    pub birth: Option<i64>,
    /// The same for the death (or its fallback), whose marker is filled (`TLG-solid`).
    pub death: Option<i64>,
}

impl TimeRow {
    /// Whether Gramps draws the line between the two markers (`open`): both are drawn.
    pub fn life_line(&self) -> bool {
        self.birth.is_some() && self.death.is_some()
    }
}

/// A column of the grid: the year of its line and its label (`draw_year_headings`).
#[derive(Debug, Clone, PartialEq)]
pub struct TimeColumn {
    pub year: i64,
    pub label: String,
}

/// What `TimeLine.write_report` draws, without its coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct TimeLine {
    /// "Timeline Chart -- Sorted by …", with its table of contents mark (on the first page only).
    pub title: String,
    pub mark: IndexMark,
    /// The filter's name in brackets (`fil_name`).
    pub filter_name: String,
    /// "(Living people: …)" (`living_desc`).
    pub living_desc: String,
    /// The first and last years of the axis (`find_year_range`), `None` when no one has a year.
    pub range: Option<(i64, i64)>,
    /// The six columns, from `range.0` to `range.1` in five equal steps; empty without a range.
    pub columns: Vec<TimeColumn>,
    /// "No Date Information", the single heading without a range.
    pub no_date_heading: Option<String>,
    pub rows: Vec<TimeRow>,
}

impl TimeLine {
    /// The three title lines of `draw_title`, in order.
    pub fn title_lines(&self) -> [&str; 3] {
        [&self.title, &self.filter_name, &self.living_desc]
    }
}

/// `filter.get_name(self._locale)`: a deferred filter's message in the report's language.
fn filter_name(filter: &GenericFilter, locale: &ReportLocale) -> String {
    match &filter.name_pair {
        Some((message, name)) if !name.is_empty() => locale
            .translation
            .gettext(message, "")
            .replacen("%s", name, 1),
        Some((message, _)) => locale.translation.gettext(message, ""),
        None => filter.get_name(),
    }
}

/// `bth.to_calendar(self.calendar).get_year()`, `None` for 0, which Gramps neither counts nor draws.
fn year_of(date: &Date, calendar: Calendar) -> Option<i64> {
    let mut converted = date.clone();
    converted.convert_calendar(calendar, true);
    Some(converted.get_year()).filter(|y| *y != 0)
}

/// `find_year_range`: the years rounded out to decades, then `low` moved down so that the range is a multiple of 50 (a full 50 more when it already is one).
pub fn find_year_range(rows: &[TimeRow]) -> Option<(i64, i64)> {
    let years = rows.iter().flat_map(|r| r.birth.into_iter().chain(r.death));
    let low = years.clone().min()?;
    let high = years.max()?;
    // `int(low / 10) * 10` and `int((high + 9) / 10) * 10`: truncated toward zero, as Rust divides.
    let low = low / 10 * 10;
    let high = (high + 9) / 10 * 10;
    Some((low - (50 - (high - low).rem_euclid(50)), high))
}

/// `TimeLine.__init__` (after the locale, the proxies and the name format) and `write_report`, up to the drawing. `database` is the report's database (behind the privacy and living proxies of the options), `locale` the report's locale.
pub fn make_timeline(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
) -> Result<TimeLine, ReportError> {
    let filter = menu
        .get_option_by_name("filter")
        .and_then(|o| o.get_filter())
        .cloned()
        .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;
    let fil_name = format!("({})", filter_name(&filter, locale));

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

    let sort_func_num = value_of(menu, "sortby").as_int().unwrap_or(0);
    let sort_index = usize::try_from(sort_func_num)
        .ok()
        .filter(|i| *i < SORT_NAMES.len())
        .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;
    let sort_name = locale.tr(SORT_NAMES[sort_index]);
    let calendar = saga_calc::config::config()
        .get("preferences.calendar-format-report")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let calendar = Calendar::ALL
        .get(calendar as usize)
        .copied()
        .unwrap_or_default();

    // Apply the filter, then sort the people as requested.
    let all = database.get_person_handles();
    let mut plist = filter
        .apply(database, Some(&all), false)
        .map_err(report_error)?;
    let sort = Sort::new(database);
    let mut keyed = Vec::with_capacity(plist.len());
    for handle in plist.drain(..) {
        let key = if sort_index == SORT_BY_BIRTH_DATE as usize {
            sort.by_birthdate_key(&handle)
        } else {
            sort.by_last_name_key(&handle)
        }
        .map_err(report_error)?;
        keyed.push((key, handle));
    }
    // Stable, as Python's `list.sort`.
    keyed.sort_by(|a, b| a.0.cmp(&b.0));

    let mut rows = Vec::with_capacity(keyed.len());
    for (_, handle) in keyed {
        let person = database
            .get_person_from_handle(&handle)
            .map_err(report_error)?;
        let birth = get_birth_or_fallback(database, &person, None)
            .map_err(report_error)?
            .and_then(|b| year_of(&b.event.date, calendar));
        let death = get_death_or_fallback(database, &person, None)
            .map_err(report_error)?
            .and_then(|d| year_of(&d.event.date, calendar));
        let name = locale.name_display.display(&person).map_err(report_error)?;
        let mark = get_person_mark(database, Some(&person)).map_err(report_error)?;
        rows.push(TimeRow {
            gramps_id: person.gramps_id.clone().unwrap_or_default(),
            handle,
            name,
            mark,
            birth,
            death,
        });
    }

    let range = find_year_range(&rows);
    let columns = match range {
        Some((low, high)) => {
            let incr = (high - low) as f64 / 5.0;
            (0..6)
                .map(|val| {
                    let year = low + (incr * val as f64) as i64;
                    TimeColumn {
                        year,
                        label: locale.get_date(&Date::from_year(year)),
                    }
                })
                .collect()
        }
        None => Vec::new(),
    };
    let no_date_heading = range.is_none().then(|| locale.tr("No Date Information"));

    // Feature request 2356: avoid genitive form.
    let title = format!(
        "{} -- {}",
        locale.tr("Timeline Chart"),
        locale.tr("Sorted by %s").replacen("%s", &sort_name, 1)
    );
    let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
    Ok(TimeLine {
        title,
        mark,
        filter_name: fil_name,
        living_desc,
        range,
        columns,
        no_date_heading,
        rows,
    })
}

/// `TimeLine(database, options, user)` then `write_report`, up to the drawing: the report's locale (`trans`), its database behind the privacy and living proxies, the name format, and the timeline. Gramps also puts the database behind a `CacheProxyDb`, which changes nothing it reads.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
) -> Result<TimeLine, ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_name_format_option(&mut base, menu);
        let locale = base.locale.as_ref().expect("set above");
        make_timeline(db, menu, locale)
    })
}

/// The timeline as Saga draws it (`saga_chart::timeline`): the three title lines, the axis over Gramps' range with its six columns (or the "No Date Information" heading), and a lane per person in Gramps' order, with the accent of the person's gender and the light of their civil status.
pub fn chart(
    timeline: &TimeLine,
    database: &dyn ReadDb,
    lights: Option<&CivilLights>,
) -> saga_chart::timeline::Timeline {
    let title = timeline
        .title_lines()
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|l| (*l).to_owned())
        .collect();
    let (low, high) = timeline.range.unwrap_or((0, 1));
    saga_chart::timeline::Timeline {
        title,
        low: low as f32,
        high: high as f32,
        grid: timeline
            .columns
            .iter()
            .map(|c| (c.year as f32, c.label.clone()))
            .collect(),
        heading: timeline.no_date_heading.clone(),
        rows: timeline
            .rows
            .iter()
            .map(|r| saga_chart::timeline::TimelineRow {
                id: r.gramps_id.clone(),
                name: r.name.clone(),
                accent: crate::graph::gender_accent(database, &r.gramps_id),
                start: r.birth.map(|y| y as f32),
                end: r.death.map(|y| y as f32),
                light: lights.and_then(|l| l.of_id(&r.gramps_id)),
            })
            .collect(),
        legend: lights.map(|l| l.legend.clone()),
    }
}

/// The pages of the timeline on a usable area of `usable_cm` (width, height in centimetres), as Gramps fills its pages.
pub fn pages(
    timeline: &TimeLine,
    database: &dyn ReadDb,
    theme: &saga_chart::style::Theme,
    usable_cm: (f64, f64),
    lights: Option<&CivilLights>,
) -> Vec<saga_chart::scene::Scene> {
    saga_chart::timeline::render_pages(
        &chart(timeline, database, lights),
        theme,
        (usable_cm.0 * 10.0) as f32,
        (usable_cm.1 * 10.0) as f32,
    )
}
