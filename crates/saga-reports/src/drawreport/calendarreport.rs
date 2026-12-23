//! Port of gramps/plugins/drawreport/calendarreport.py: the calendar (`calendar`), a page per month with the holidays of a country and the birthdays, wedding anniversaries and death anniversaries of the people a filter selects.
//!
//! The options and the content are Gramps': [`CalendarOptions`] (the menu, its handlers and `make_default_style`), and [`make_calendar`] (`Calendar.__init__`, `write_report`, `collect_data`, `print_page` up to the drawing), which records as a [`Calendar`] every text Gramps draws: each month's title and weekday names, the items of each day in the order Gramps draws them, and the three lines at the bottom. The drawing is Saga's (`port/notes.md`, M8): `saga-chart` lays the month grids out and fits their text with the real fonts.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]), as `RelGraphOptions` does; the people the filter selects come sorted (Gramps' `GenericFilter.apply` gives them in the order of a Python `set`), which only orders the items whose style and text are the same; Gramps stops drawing a day's lines when its cell is full and cuts each line to the cell's width with its own text metrics (`string_trim`), where the model keeps every item whole and the drawing decides what fits; the items of days Gramps never draws (the day 0 of a date without a month or day, 29 February kept in a common year) are left out; the list of countries is not shared with `HolidayTable`, which Gramps sorts in place.

use std::collections::BTreeMap;
use std::rc::Rc;

use saga_calc::alive::probably_alive;
use saga_calc::dbread::ReadDb;
use saga_calc::grampslocale::gramps_locale;
use saga_calc::pyvalue::PyValue;
use saga_calc::symbols::Symbols;
use saga_date::date::{Date, gregorian};
use saga_date::gcalendar::gregorian_sdn;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;

use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark};
use crate::docgen::{
    FONT_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, PARA_ALIGN_LEFT, PARA_ALIGN_RIGHT,
    ParagraphStyle, StyleSheet,
};
use crate::drawreport::ancestortree::{report_error, value_of};
use crate::graph::relgraph::PersonOfId;
use crate::libs::libholiday::{HolidayTable, g2iso};
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, locale_date_displayer, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_filters, get_person_mark};
use crate::tr;

/// `_TITLE1`.
pub const TITLE1: &str = "My Calendar";
/// `_TITLE2`.
pub const TITLE2: &str = "Produced with Gramps";
/// `URL_HOMEPAGE` of gramps/gen/const.py, the default third line of the footer.
pub const GRAMPS_HOMEPAGE: &str = "http://gramps-project.org/";
/// Saga's default third line of the footer: empty, Saga has no web site yet (Gramps: its homepage).
pub const URL_HOMEPAGE: &str = "";

/// Saga's words for a default line of the footer: Gramps' text, translated, with "Saga" for "Gramps" ("Produced with Saga"; `port/notes.md`, M8).
pub fn saga_title(text: String) -> String {
    text.replace("Gramps", "Saga")
}

/// A line of the footer as written: a default line (Gramps' or Saga's, as an older `report_options.xml` may hold Gramps') in the report's language, Gramps' homepage as Saga's empty line, any other text as typed.
pub fn footer_line(text: &str, title: Option<&str>, report_tr: &dyn Fn(&str) -> String) -> String {
    match title {
        Some(title) if text == tr(title) || text == saga_title(tr(title)) => {
            saga_title(report_tr(title))
        }
        _ if text == GRAMPS_HOMEPAGE => URL_HOMEPAGE.to_owned(),
        _ => text.to_owned(),
    }
}

/// Python's `str.capitalize`: the first character in upper case, the others in lower case.
pub(crate) fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first
            .to_uppercase()
            .chain(chars.flat_map(char::to_lowercase))
            .collect(),
        None => String::new(),
    }
}

/// `str.format` of named fields (`{person}`), in one pass as Python does.
pub(crate) fn format_named(template: &str, fields: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let key = &after[..close];
                match fields.iter().find(|(k, _)| *k == key) {
                    Some((_, value)) => out.push_str(value),
                    None => out.push_str(&rest[open..open + close + 2]),
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// The countries of the option `country`: `HolidayTable.get_countries`, sorted, with "" first.
pub(crate) fn countries() -> Vec<String> {
    let mut countries = HolidayTable::new().get_countries();
    countries.sort();
    if countries.first().is_none_or(|c| !c.is_empty()) {
        countries.insert(0, String::new());
    }
    countries
}

/// `CalendarOptions`.
#[derive(Clone)]
pub struct CalendarOptions {
    person_of_id: PersonOfId,
}

impl CalendarOptions {
    /// `CalendarOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        CalendarOptions { person_of_id }
    }

    /// `__update_filters`: the filters of the centre person, named in the option's name format.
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

    /// `__filter_changed`: every filter but "Entire Database" needs the centre person.
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter");
        // "Entire Database" (as "include_single=False"); the other filters need a center person (assume custom ones too).
        menu.set_available("pid", filter_value.as_int() != Some(0));
    }
}

/// The arguments of a `make_my_style` call: name, description, size, italic, bold, fill colour, borders.
type StyleSpec = (
    &'static str,
    &'static str,
    f64,
    i64,
    i64,
    Option<(u8, u8, u8)>,
    bool,
);

/// `make_my_style`: a paragraph style and a graphics style of the same name. Gramps' `align` is always replaced by `justified`, "left" unless given.
#[allow(clippy::too_many_arguments)]
fn make_my_style(
    default_style: &mut StyleSheet,
    name: &str,
    description: &str,
    size: f64,
    italic: i64,
    bold: i64,
    color: Option<(u8, u8, u8)>,
    borders: bool,
) {
    let justified = "left";
    let mut f = FontStyle::new();
    f.set_size(size);
    f.set_type_face(FONT_SERIF);
    f.set_italic(italic);
    f.set_bold(bold);
    let mut p = ParagraphStyle::new();
    p.set_font(&f);
    p.set_alignment(PARA_ALIGN_CENTER);
    p.set_description(description);
    let border = i64::from(borders);
    p.set_top_border(border);
    p.set_left_border(border);
    p.set_bottom_border(border);
    p.set_right_border(border);
    match justified {
        "left" => p.set_alignment(PARA_ALIGN_LEFT),
        "right" => p.set_alignment(PARA_ALIGN_RIGHT),
        _ => p.set_alignment(PARA_ALIGN_CENTER),
    }
    default_style.add_paragraph_style(name, &p);
    let mut g = GraphicsStyle::new();
    g.set_paragraph_style(name);
    if let Some(color) = color {
        g.set_fill_color(color);
    }
    if !borders {
        g.set_line_width(0.0);
    }
    default_style.add_draw_style(name, &g);
}

impl OptionsClass for CalendarOptions {
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut filter = MenuOption::filter(&tr("Filter"), 0);
        filter.set_help(&tr(
            "Select filter to restrict people that appear on calendar",
        ));
        menu.add_option(&category_name, "filter", filter);
        menu.connect(
            "filter",
            Signal::ValueChanged,
            Rc::new(Self::filter_changed),
        );

        let mut pid = MenuOption::person(&tr("Center Person"));
        pid.set_help(&tr("The center person for the report"));
        menu.add_option(&category_name, "pid", pid);
        let person_of_id = self.person_of_id.clone();
        menu.connect(
            "pid",
            Signal::ValueChanged,
            Rc::new(move |menu: &mut Menu| Self::update_filters(menu, &person_of_id)),
        );

        for (name, label, default, help) in [
            (
                "text1",
                "Text Area 1",
                tr(TITLE1),
                "First line of text at bottom of calendar",
            ),
            (
                "text2",
                "Text Area 2",
                saga_title(tr(TITLE2)),
                "Second line of text at bottom of calendar",
            ),
            (
                "text3",
                "Text Area 3",
                URL_HOMEPAGE.to_owned(),
                "Third line of text at bottom of calendar",
            ),
        ] {
            let mut text = MenuOption::string(&tr(label), &default);
            text.set_help(&tr(help));
            menu.add_option(&category_name, name, text);
        }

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

        let mut alive = MenuOption::boolean(&tr("Include only living people"), true);
        alive.set_help(&tr("Include only living people in the calendar"));
        menu.add_option(&category_name, "alive", alive);

        stdoptions::add_localization_option(menu, &category_name);

        let category_name = tr("Content");

        // `time.localtime()[0]`, from the clock tests fix.
        let this_year = saga_calc::alive::today().get_year();
        let mut year = MenuOption::number(
            &tr("Year of calendar"),
            PyValue::Int(this_year),
            PyValue::Int(1000),
            PyValue::Int(3000),
            PyValue::Int(1),
        );
        year.set_help(&tr("Year of calendar"));
        menu.add_option(&category_name, "year", year);

        let mut country = MenuOption::enumerated_list(&tr("Country for holidays"), PyValue::Int(0));
        for (count, c) in countries().iter().enumerate() {
            country.add_item(PyValue::Int(count as i64), c);
        }
        country.set_help(&tr("Select the country to see associated holidays"));
        menu.add_option(&category_name, "country", country);

        let mut start_dow = MenuOption::enumerated_list(&tr("First day of week"), PyValue::Int(1));
        // `date_displayer.long_days`: the displayer of the interface's locale.
        let displayer = locale_date_displayer(gramps_locale(), 0);
        let long_days = &displayer.base().ds.long_days;
        for count in 1..8_i64 {
            // Conversion between Gramps numbering (sun=1) and ISO numbering (mon=1) of weekdays.
            start_dow.add_item(
                PyValue::Int((count + 5) % 7 + 1),
                &capitalize(&long_days[count as usize].to_string()),
            );
        }
        start_dow.set_help(&tr("Select the first day of the week for the calendar"));
        menu.add_option(&category_name, "start_dow", start_dow);

        let mut maiden_name =
            MenuOption::enumerated_list(&tr("Birthday surname"), PyValue::Str("own".into()));
        maiden_name.add_item(
            PyValue::Str("spouse_first".into()),
            &tr("Wives use husband's surname (from first family listed)"),
        );
        maiden_name.add_item(
            PyValue::Str("spouse_last".into()),
            &tr("Wives use husband's surname (from last family listed)"),
        );
        maiden_name.add_item(
            PyValue::Str("own".into()),
            &tr("Wives use their own surname"),
        );
        maiden_name.set_help(&tr("Select married women's displayed surname"));
        menu.add_option(&category_name, "maiden_name", maiden_name);

        for (name, label, default, help) in [
            (
                "birthdays",
                "Include birthdays",
                true,
                "Whether to include birthdays",
            ),
            (
                "anniversaries",
                "Include anniversaries",
                true,
                "Whether to include anniversaries",
            ),
            (
                "include_death_date",
                "Include death dates",
                false,
                "Include death anniversaries in the calendar",
            ),
        ] {
            let mut option = MenuOption::boolean(&tr(label), default);
            option.set_help(&tr(help));
            menu.add_option(&category_name, name, option);
        }
    }

    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let grey = Some((0xEA, 0xEA, 0xEA));
        let styles: [StyleSpec; 9] = [
            (
                "CAL-Title",
                "Title text and background color",
                20.0,
                1,
                1,
                grey,
                false,
            ),
            (
                "CAL-Numbers",
                "Calendar day numbers",
                13.0,
                0,
                1,
                None,
                false,
            ),
            ("CAL-Text", "Daily text display", 9.0, 0, 0, None, false),
            (
                "CAL-Holiday",
                "Holiday text display",
                9.0,
                1,
                1,
                None,
                false,
            ),
            (
                "CAL-Daynames",
                "Days of the week text",
                12.0,
                1,
                1,
                grey,
                false,
            ),
            (
                "CAL-Text1style",
                "Text at bottom, line 1",
                12.0,
                0,
                0,
                None,
                false,
            ),
            (
                "CAL-Text2style",
                "Text at bottom, line 2",
                12.0,
                0,
                0,
                None,
                false,
            ),
            (
                "CAL-Text3style",
                "Text at bottom, line 3",
                9.0,
                0,
                0,
                None,
                false,
            ),
            ("CAL-Border", "Borders", 9.0, 0, 0, None, true),
        ];
        for (name, description, size, italic, bold, color, borders) in styles {
            make_my_style(
                default_style,
                name,
                &tr(description),
                size,
                italic,
                bold,
                color,
                borders,
            );
        }
    }
}

/// What a day item is: Gramps tells only the holidays (style `CAL-Holiday`) from the rest (`CAL-Text`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DayItemKind {
    Holiday,
    Birthday,
    Anniversary,
    Death,
}

/// An item of a day (`add_day_item`): its style, its text, whose lines are separated by `\n`, and its index marks (the person, and the wife of an anniversary; none for a holiday).
#[derive(Debug, Clone, PartialEq)]
pub struct DayItem {
    pub kind: DayItemKind,
    /// `CAL-Holiday` or `CAL-Text`.
    pub style: String,
    pub text: String,
    pub marks: Vec<Option<IndexMark>>,
}

impl DayItem {
    /// The lines in the order Gramps draws them, from the bottom of the cell up: the last line first.
    pub fn lines_bottom_up(&self) -> impl Iterator<Item = &str> {
        self.text.split('\n').rev()
    }
}

/// A page of the calendar.
#[derive(Debug, Clone, PartialEq)]
pub struct CalendarMonth {
    /// 1 to 12.
    pub month: u32,
    /// "<month name> <year>", with its index mark (level 2).
    pub title: String,
    pub title_mark: IndexMark,
    /// The seven weekday names, in the columns' order (from the first day of the week).
    pub weekday_names: Vec<String>,
    /// The column of the first day of the month, 0 to 6.
    pub first_column: usize,
    pub days_in_month: u32,
    /// The items of each day that has some, sorted as Gramps draws them: by style (holidays first, at the bottom of the cell), then text.
    pub days: BTreeMap<u32, Vec<DayItem>>,
}

/// What `Calendar.write_report` draws, without its coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct Calendar {
    pub year: i64,
    /// The title's index mark on the first page ("Calendar Report", TOC level 1).
    pub report_mark: IndexMark,
    pub months: Vec<CalendarMonth>,
    /// The three lines at the bottom of every page (`CAL-Text1style`, `CAL-Text2style`, `CAL-Text3style`).
    pub footer: [String; 3],
}

fn is_leap(year: i64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

pub(crate) fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ if is_leap(year) => 29,
        _ => 28,
    }
}

/// `datetime.date(year, month, 1).isoweekday()`.
fn first_isoweekday(year: i64, month: i64) -> i64 {
    gregorian_sdn(year, month, 1).rem_euclid(7) + 1
}

struct CalendarReport<'a> {
    database: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    year: i64,
    name_format: i64,
    maiden_name: String,
    alive: bool,
    include_death_date: bool,
    birthdays: bool,
    anniversaries: bool,
    symb_bth: String,
    symb_mrg: String,
    symb_dth: String,
    /// `self.calendar[month][day]`.
    calendar: BTreeMap<(i64, i64), Vec<DayItem>>,
}

impl CalendarReport<'_> {
    fn add_day_item(
        &mut self,
        kind: DayItemKind,
        text: String,
        month: i64,
        day: i64,
        style: &str,
        marks: Vec<Option<IndexMark>>,
    ) {
        self.calendar
            .entry((month, day))
            .or_default()
            .push(DayItem {
                kind,
                style: style.to_owned(),
                text,
                marks,
            });
    }

    /// `get_name(person, maiden_name)`: the primary name, or with a maiden name given, the first married name, else the primary name with that surname; in the option's name format.
    fn get_name(&self, person: &Person, maiden_name: Option<&str>) -> String {
        let primary_name = person.get_primary_name();
        let married_name = std::iter::once(primary_name)
            .chain(person.get_alternate_names())
            .find(|name| name.get_type().value() == NameType::MARRIED);
        let mut name: Name = match (maiden_name, married_name) {
            (Some(_), Some(married)) => married.clone(),
            (Some(maiden), None) => {
                let mut name = primary_name.clone();
                let mut surname = Surname::new();
                surname.set_surname(maiden);
                name.set_surname_list(vec![surname]);
                name
            }
            (None, _) => primary_name.clone(),
        };
        name.set_display_as(self.name_format);
        saga_calc::display_name::displayer()
            .display_name(Some(&name))
            .unwrap_or_default()
    }

    fn mark(&self, person: &Person) -> Result<Option<IndexMark>, ReportError> {
        get_person_mark(self.database, Some(person)).map_err(report_error)
    }

    fn probably_alive(&self, person: &Person, date: &Date) -> Result<bool, ReportError> {
        Ok(
            probably_alive(person, self.database, Some(date), 0, None, None, None)
                .map_err(report_error)?
                .alive,
        )
    }

    /// `__get_holidays`.
    fn get_holidays(&mut self, country: i64) -> Result<(), ReportError> {
        let mut holiday_table = HolidayTable::new();
        let countries = countries();
        let country = usize::try_from(country)
            .ok()
            .and_then(|i| countries.get(i))
            .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;
        holiday_table
            .load_holidays(self.year, country)
            .map_err(report_error)?;
        for month in 1..13_u32 {
            for day in 1..32_u32 {
                for holiday_name in holiday_table.get_holidays(month, day).to_vec() {
                    let text = self.locale.tr(&holiday_name);
                    self.add_day_item(
                        DayItemKind::Holiday,
                        text,
                        i64::from(month),
                        i64::from(day),
                        "CAL-Holiday",
                        vec![None],
                    );
                }
            }
        }
        Ok(())
    }

    /// `get_surname_of_husband` of `_add_birthday`.
    fn surname_of_husband(&self, person: &Person) -> Result<Option<String>, ReportError> {
        if !["spouse_first", "spouse_last"].contains(&self.maiden_name.as_str()) {
            return Ok(None);
        }
        if person.get_gender() == Person::FEMALE {
            let family_list = person.get_family_handle_list();
            let family_handle = if self.maiden_name == "spouse_first" {
                family_list.first()
            } else {
                family_list.last()
            };
            if let Some(family_handle) = family_handle {
                let family = self
                    .database
                    .get_family_from_handle(family_handle)
                    .map_err(report_error)?;
                let husband_handle = family.get_father_handle().filter(|h| !h.is_empty());
                if family.get_mother_handle() == person.handle.as_ref() {
                    if let Some(husband_handle) = husband_handle {
                        if let Ok(father) = self.database.get_person_from_handle(husband_handle) {
                            return Ok(Some(father.get_primary_name().get_surname()));
                        }
                    }
                }
            }
        }
        Ok(None)
    }

    /// `_add_birthday`.
    fn add_birthday(&mut self, person: &Person) -> Result<(), ReportError> {
        if !self.birthdays {
            return Ok(());
        }
        let Some(birth_ref) = person.get_birth_ref() else {
            return Ok(());
        };
        let birth_event = self
            .database
            .get_event_from_handle(birth_ref.r#ref.as_deref().unwrap_or_default())
            .map_err(report_error)?;
        let birth_date = &birth_event.date;
        if !birth_date.is_valid() {
            return Ok(());
        }
        let birth_date = gregorian(birth_date);
        let year = birth_date.get_year();
        let (month, day) = (birth_date.get_month(), birth_date.get_day());
        let prob_alive_date = Date::from_ymd(self.year, month, day);
        let (month, day) = birth_date.anniversary(self.year);
        let nyears = self.year - year;
        let maiden = self.surname_of_husband(person)?;
        let short_name = self.get_name(person, maiden.as_deref());
        let alive = self.probably_alive(person, &prob_alive_date)?;
        if !self.alive || alive {
            let text = if nyears == 0 {
                self.locale
                    .tr("%(person)s, birth")
                    .replacen("%(person)s", &short_name, 1)
            } else {
                // Translators: leave all/any {...} untranslated.
                let template =
                    self.locale
                        .translation
                        .ngettext("{person}, {age}", "{person}, {age}", nyears);
                format_named(
                    &template,
                    &[("person", &short_name), ("age", &nyears.to_string())],
                )
            };
            let dth = if alive {
                String::new()
            } else {
                format!(" ({})", self.symb_dth)
            };
            let text = format!("{} {text}{dth}", self.symb_bth);
            let marks = vec![self.mark(person)?];
            self.add_day_item(DayItemKind::Birthday, text, month, day, "CAL-Text", marks);
        }
        Ok(())
    }

    /// `marriage_still_active` of `_add_anniversaries`: no divorce, annulment or divorce filing.
    fn marriage_still_active(&self, family: &Family) -> Result<bool, ReportError> {
        for event_ref in &family.event_ref_list {
            if ![EventRoleType::FAMILY, EventRoleType::PRIMARY]
                .contains(&event_ref.get_role().value())
            {
                continue;
            }
            let event = self
                .database
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())
                .map_err(report_error)?;
            if [
                EventType::DIVORCE,
                EventType::ANNULMENT,
                EventType::DIV_FILING,
            ]
            .contains(&event.r#type.value())
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// `get_marriage_event` of `_add_anniversaries`: the first marriage or alternate marriage.
    fn marriage_event(
        &self,
        family: &Family,
    ) -> Result<Option<saga_model::event::Event>, ReportError> {
        for event_ref in &family.event_ref_list {
            if ![EventRoleType::FAMILY, EventRoleType::PRIMARY]
                .contains(&event_ref.get_role().value())
            {
                continue;
            }
            let event = self
                .database
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())
                .map_err(report_error)?;
            if [EventType::MARRIAGE, EventType::MARR_ALT].contains(&event.r#type.value()) {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    /// `_add_anniversaries`.
    fn add_anniversaries(&mut self, person: &Person) -> Result<(), ReportError> {
        if !self.anniversaries {
            return Ok(());
        }
        let mut families = Vec::new();
        for handle in person.get_family_handle_list() {
            let family = self
                .database
                .get_family_from_handle(handle)
                .map_err(report_error)?;
            // `is_father`, then `marriage_still_active`.
            if person.handle.as_ref() == family.get_father_handle()
                && self.marriage_still_active(&family)?
            {
                families.push(family);
            }
        }

        let short_name = self.get_name(person, None);

        for family in families {
            // `get_wife`.
            let wife = match family.get_mother_handle().filter(|h| !h.is_empty()) {
                Some(handle) => Some(
                    self.database
                        .get_person_from_handle(handle)
                        .map_err(report_error)?,
                ),
                None => None,
            };
            let event = self.marriage_event(&family)?;
            let (Some(event), Some(wife)) = (event, wife) else {
                continue;
            };
            if !event.date.is_valid() {
                continue;
            }
            let event_date = gregorian(&event.date);
            let year = event_date.get_year();
            let (month, day) = (event_date.get_month(), event_date.get_day());
            let prob_alive_date = Date::from_ymd(self.year, month, day);
            let alive1 = self.probably_alive(person, &prob_alive_date)?;
            let alive2 = self.probably_alive(&wife, &prob_alive_date)?;
            let nyears = self.year - year;
            let wife_name = self.get_name(&wife, None);
            let text = if nyears == 0 {
                self.locale
                    .tr("%(wife)s and\n %(person)s, wedding")
                    .replacen("%(wife)s", &wife_name, 1)
                    .replacen("%(person)s", &short_name, 1)
            } else {
                let dead = |alive: bool| {
                    if alive {
                        String::new()
                    } else {
                        format!(" ({})", self.symb_dth)
                    }
                };
                // Translators: leave all/any {...} untranslated.
                let template = self.locale.translation.ngettext(
                    "{wife} and\n {person}, {nyears}",
                    "{wife} and\n {person}, {nyears}",
                    nyears,
                );
                format_named(
                    &template,
                    &[
                        ("wife", &format!("{wife_name}{}", dead(alive2))),
                        ("person", &format!("{short_name}{}", dead(alive1))),
                        ("nyears", &nyears.to_string()),
                    ],
                )
            };
            let text = format!("{} {text}", self.symb_mrg);
            if (self.alive && alive1 && alive2) || !self.alive {
                let marks = vec![self.mark(person)?, self.mark(&wife)?];
                self.add_day_item(
                    DayItemKind::Anniversary,
                    text,
                    month,
                    day,
                    "CAL-Text",
                    marks,
                );
            }
        }
        Ok(())
    }

    /// `_add_death_date`.
    fn add_death_date(&mut self, person: &Person) -> Result<(), ReportError> {
        if !self.include_death_date {
            return Ok(());
        }
        let Some(death_ref) = person.get_death_ref() else {
            return Ok(());
        };
        let death_event = self
            .database
            .get_event_from_handle(death_ref.r#ref.as_deref().unwrap_or_default())
            .map_err(report_error)?;
        if !death_event.date.is_valid() {
            return Ok(());
        }
        let death_date = gregorian(&death_event.date);
        let text = format!(
            "{} {}, {}",
            self.symb_dth,
            self.get_name(person, None),
            self.year - death_date.get_year()
        );
        let marks = vec![self.mark(person)?];
        self.add_day_item(
            DayItemKind::Death,
            text,
            death_date.get_month(),
            death_date.get_day(),
            "CAL-Text",
            marks,
        );
        Ok(())
    }
}

/// `Calendar.__init__` (after the locale and the privacy proxy) and `write_report`, up to the drawing: the holidays, the people the filter selects and their birthdays, anniversaries and death anniversaries, and the texts of each page. `database` is the report's database, `locale` the report's locale.
pub fn make_calendar(
    database: &dyn ReadDb,
    menu: &Menu,
    locale: &ReportLocale,
) -> Result<Calendar, ReportError> {
    let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
    let get_bool = |name: &str| value_of(menu, name).truth();
    let get_str = |name: &str| value_of(menu, name).py_str();

    let year = get_int("year");
    let country = get_int("country");
    let start_dow = get_int("start_dow");
    let filter = menu
        .get_option_by_name("filter")
        .and_then(|o| o.get_filter())
        .cloned()
        .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;

    let pid = get_str("pid");
    if database
        .get_person_from_gramps_id(&pid)
        .map_err(report_error)?
        .is_none()
    {
        return Err(ReportError::new(
            &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
            "",
        ));
    }

    // `__setup_symbols`.
    let symbols = Symbols::new();
    let death_symbol_idx = saga_calc::config::config()
        .get("utf8.death-symbol")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0) as usize;

    let mut report = CalendarReport {
        database,
        locale,
        year,
        name_format: get_int("name_format"),
        maiden_name: get_str("maiden_name"),
        alive: get_bool("alive"),
        include_death_date: get_bool("include_death_date"),
        birthdays: get_bool("birthdays"),
        anniversaries: get_bool("anniversaries"),
        symb_bth: symbols
            .get_symbol_for_string(Symbols::SYMBOL_BIRTH)
            .to_owned(),
        symb_mrg: symbols
            .get_symbol_for_string(Symbols::SYMBOL_MARRIAGE)
            .to_owned(),
        symb_dth: symbols
            .get_death_symbol_for_char(death_symbol_idx)
            .to_owned(),
        calendar: BTreeMap::new(),
    };

    // `write_report`: the holidays, then the people.
    if country != 0 {
        report.get_holidays(country)?;
    }
    // `collect_data`.
    let all = database.get_person_handles();
    let people = filter
        .apply(database, Some(&all), false)
        .map_err(report_error)?;
    for person_handle in &people {
        let person = database
            .get_person_from_handle(person_handle)
            .map_err(report_error)?;
        report.add_birthday(&person)?;
        report.add_anniversaries(&person)?;
        report.add_death_date(&person)?;
    }

    // `print_page` of each month, without the drawing.
    let ldd = locale.ldd.base();
    let start = g2iso(start_dow + 1);
    let mut months = Vec::new();
    for month in 1..=12_i64 {
        // Assume every calendar header in the world is "<month-name> <year>".
        let title = format!(
            "{} {}",
            capitalize(&ldd.ds.long_months[month as usize].to_string()),
            locale.get_date(&Date::from_year(year))
        );
        let weekday_names = (0..7)
            .map(|day_col| {
                capitalize(&ldd.ds.long_days[((day_col + start) % 7 + 1) as usize].to_string())
            })
            .collect();
        let dim = days_in_month(year, month);
        let mut days = BTreeMap::new();
        for day in 1..=dim {
            if let Some(items) = report.calendar.get(&(month, day)) {
                let mut items = items.clone();
                // Sort the list to get CAL-Holiday on bottom.
                items.sort_by(|a, b| (&a.style, &a.text).cmp(&(&b.style, &b.text)));
                days.insert(day as u32, items);
            }
        }
        months.push(CalendarMonth {
            month: month as u32,
            title_mark: IndexMark::new(&title, INDEX_TYPE_TOC, 2),
            title,
            weekday_names,
            first_column: (first_isoweekday(year, month) - start).rem_euclid(7) as usize,
            days_in_month: dim as u32,
            days,
        });
    }

    let footer_text = |name: &str, title: Option<&str>| {
        footer_line(&get_str(name), title, &|t: &str| locale.tr(t))
    };
    Ok(Calendar {
        year,
        report_mark: IndexMark::new(&locale.tr("Calendar Report"), INDEX_TYPE_TOC, 1),
        months,
        footer: [
            footer_text("text1", Some(TITLE1)),
            footer_text("text2", Some(TITLE2)),
            footer_text("text3", None),
        ],
    })
}

/// `Calendar(database, options, user)` then `write_report`, up to the drawing: the report's locale (`trans`), its database behind the privacy proxy, and the calendar. `name_formats` are the tree's name formats. Gramps also puts the database behind a `CacheProxyDb`, which changes nothing it reads.
pub fn run(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[saga_calc::display_name::NameFormat],
) -> Result<Calendar, ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = saga_calc::config::config()
        .get("preferences.name-format")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0);
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        let locale = base.locale.as_ref().expect("set above");
        make_calendar(db, menu, locale)
    })
}

/// A month as Saga draws it (`saga_chart::calendar`): its title, the weekday names in the report's order, each day's items in Gramps' order from the top of the cell, a line of text per line of an item, holidays marked as such, and the three footer lines.
pub fn month_grid(month: &CalendarMonth, footer: &[String; 3]) -> saga_chart::calendar::MonthGrid {
    use saga_chart::calendar::{DayText, MonthGrid};
    MonthGrid {
        title: month.title.clone(),
        weekdays: month.weekday_names.clone(),
        first_column: month.first_column,
        days_in_month: month.days_in_month,
        days: month
            .days
            .iter()
            .map(|(day, items)| {
                let texts = items
                    .iter()
                    .flat_map(|item| {
                        let holiday = item.kind == DayItemKind::Holiday;
                        item.text.split('\n').map(move |line| DayText {
                            text: line.to_owned(),
                            holiday,
                        })
                    })
                    .collect();
                (*day, texts)
            })
            .collect(),
        footer: footer.to_vec(),
    }
}

/// The pages of the calendar, a month each, on a usable area of `usable_cm` (width, height in centimetres).
pub fn pages(
    calendar: &Calendar,
    theme: &saga_chart::style::Theme,
    usable_cm: (f64, f64),
) -> Vec<saga_chart::scene::Scene> {
    let (w, h) = ((usable_cm.0 * 10.0) as f32, (usable_cm.1 * 10.0) as f32);
    calendar
        .months
        .iter()
        .map(|m| saga_chart::calendar::render(&month_grid(m, &calendar.footer), theme, w, h))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitalize_lowers_the_rest() {
        assert_eq!(capitalize("janvier"), "Janvier");
        assert_eq!(capitalize("MONDAY"), "Monday");
        assert_eq!(capitalize(""), "");
    }

    #[test]
    fn format_named_replaces_in_one_pass() {
        assert_eq!(
            format_named("{person}, {age}", &[("person", "{age}"), ("age", "3")]),
            "{age}, 3"
        );
        assert_eq!(format_named("{x} {", &[]), "{x} {");
    }
}
