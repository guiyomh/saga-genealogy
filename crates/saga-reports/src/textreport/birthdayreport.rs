//! Port of gramps/plugins/textreport/birthdayreport.py: the Birthday and Anniversary Report, a list per month of the holidays of a country and of the birthdays, wedding anniversaries and death anniversaries of the people a filter selects.
//!
//! Deviations (`port/notes.md`, M8): the options read the database through a lookup of a person by Gramps ID ([`PersonOfId`]), as `CalendarOptions` does; the people the filter selects come sorted by handle (Gramps' `GenericFilter.apply` gives them in the order of a Python `set`), which orders the items of a day; the list of countries is not shared with `HolidayTable`, which Gramps sorts in place.

use std::collections::BTreeMap;
use std::rc::Rc;

use saga_calc::alive::probably_alive;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::NameFormat;
use saga_calc::pyvalue::PyValue;
use saga_calc::relationship::get_relationship_calculator;
use saga_date::date::{Date, gregorian};
use saga_model::eventtype::EventType;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use super::{non_empty, preferences_name_format, value_of};
use crate::docgen::textdoc::{INDEX_TYPE_TOC, IndexMark, TextDoc};
use crate::docgen::{
    FONT_SERIF, FontStyle, GraphicsStyle, PARA_ALIGN_CENTER, PARA_ALIGN_LEFT, PARA_ALIGN_RIGHT,
    ParagraphStyle, StyleSheet,
};
use crate::drawreport::ancestortree::{BORN, DIED, MARR, report_error};
use crate::drawreport::calendarreport::{
    URL_HOMEPAGE, capitalize, countries, days_in_month, footer_line, format_named, saga_title,
};
use crate::graph::relgraph::PersonOfId;
use crate::libs::libholiday::HolidayTable;
use crate::menu::{Menu, MenuOption, Signal};
use crate::report::ReportError;
use crate::report::options::OptionsClass;
use crate::report::reportbase::{ReportBase, ReportLocale, report_locale};
use crate::report::stdoptions;
use crate::report::utils::{get_person_filters, get_person_mark};
use crate::tr;

/// `_TITLE0`.
pub const TITLE0: &str = "Birthday and Anniversary Report";
/// `_TITLE1`.
pub const TITLE1: &str = "My Birthday Report";
/// `_TITLE2`.
pub const TITLE2: &str = "Produced with Gramps";
/// `_DEADTXT`.
pub const DEADTXT: &str = "✝";

/// The report's state, from `BirthdayReport.__init__`.
struct BirthdayReport<'a> {
    database: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    titletext: String,
    relationships: bool,
    year: i64,
    country: i64,
    maiden_name: String,
    alive: bool,
    birthdays: bool,
    anniversaries: bool,
    death_anniversaries: bool,
    text1: String,
    text2: String,
    text3: String,
    deadtxt: String,
    showyear: bool,
    inc_gid: bool,
    center_person: Person,
    /// `self.calendar[month][day]`: each day's texts and people, in the order they were added.
    calendar: BTreeMap<(i64, i64), Vec<DayItem>>,
}

/// An item of a day: its text, the person it is about (none for a holiday), and what the text says, for the documents with Saga's look.
type DayItem = (String, Option<Person>, Fact);

/// What is remembered on a day, in the order of a day of one year.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Holiday,
    Birth,
    Wedding,
    Death,
}

impl Kind {
    /// Its symbol, as in the trees, and the style that colours it.
    fn symbol(self) -> (&'static str, &'static str) {
        match self {
            Kind::Holiday => ("", "Saga-Death"),
            Kind::Birth => (BORN, "Saga-Birth"),
            Kind::Wedding => (MARR, "Saga-Wedding"),
            Kind::Death => (DIED, "Saga-Death"),
        }
    }
}

/// An item of a day in its parts.
#[derive(Debug, Clone)]
struct Fact {
    kind: Kind,
    /// Who it is about, or the holiday.
    who: String,
    /// The year of the event and the years since; none for a holiday.
    years: Option<(i64, i64)>,
    relation: String,
}

/// The arguments of a `make_my_style` call: name, description, size, justified, italic, bold, indent.
type StyleSpec = (
    &'static str,
    &'static str,
    f64,
    &'static str,
    i64,
    i64,
    Option<f64>,
);

impl BirthdayReport<'_> {
    /// `get_name(person, maiden_name)`: the person's name, unless `maiden_name` is given, unless a married name is listed.
    fn get_name(&self, person: &Person, maiden_name: Option<&str>) -> Result<String, ReportError> {
        // Get all of a person's names:
        let primary_name = person.get_primary_name();
        let married_name = std::iter::once(primary_name)
            .chain(person.get_alternate_names())
            .find(|name| name.get_type().value() == NameType::MARRIED); // use first
        // Now, decide which to use:
        let name: Name = match maiden_name {
            Some(maiden_name) => match married_name {
                Some(married_name) => married_name.clone(),
                None => {
                    let mut name = primary_name.clone();
                    name.get_primary_surname().set_surname(maiden_name);
                    name
                }
            },
            None => primary_name.clone(),
        };
        let display = self
            .locale
            .name_display
            .display_name(Some(&name))
            .map_err(report_error)?;
        Ok(if self.inc_gid {
            format!("{display} ({})", person.saga_id.as_deref().unwrap_or(""))
        } else {
            display
        })
    }

    /// `add_day_item`: add an item to a day.
    fn add_day_item(
        &mut self,
        text: String,
        month: i64,
        day: i64,
        person: Option<Person>,
        fact: Fact,
    ) {
        self.calendar
            .entry((month, day))
            .or_default()
            .push((text, person, fact));
    }

    /// `__get_holidays`: the holidays of the country and year.
    fn get_holidays(&mut self) -> Result<(), ReportError> {
        let mut holiday_table = HolidayTable::new();
        let countries = countries();
        let country = usize::try_from(self.country)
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
                    let fact = Fact {
                        kind: Kind::Holiday,
                        who: text.clone(),
                        years: None,
                        relation: String::new(),
                    };
                    self.add_day_item(text, i64::from(month), i64::from(day), None, fact);
                }
            }
        }
        Ok(())
    }

    fn probably_alive(&self, person: &Person, date: &Date) -> Result<bool, ReportError> {
        Ok(
            probably_alive(person, self.database, Some(date), 0, None, None, None)
                .map_err(report_error)?
                .alive,
        )
    }

    /// The surname of the husband a wife takes with `maiden_name` "spouse_first" or "spouse_last".
    fn father_lastname(&self, person: &Person) -> Result<Option<String>, ReportError> {
        if !["spouse_first", "spouse_last"].contains(&self.maiden_name.as_str())
            || person.get_gender() != Person::FEMALE
        {
            return Ok(None);
        }
        let family_list = person.get_family_handle_list();
        let fhandle = if self.maiden_name == "spouse_first" {
            family_list.first()
        } else {
            family_list.last()
        };
        let Some(fhandle) = fhandle else {
            return Ok(None);
        };
        let fam = self
            .database
            .get_family_from_handle(fhandle)
            .map_err(report_error)?;
        if fam.get_mother_handle() == person.handle.as_ref() {
            if let Some(father_handle) = non_empty(&fam.father_handle) {
                if let Ok(father) = self.database.get_person_from_handle(father_handle) {
                    // `Surname.get_surname(primary_name.get_primary_surname())`.
                    let mut primary_name = father.get_primary_name().clone();
                    return Ok(Some(
                        primary_name.get_primary_surname().get_surname().to_owned(),
                    ));
                }
            }
        }
        Ok(None)
    }

    /// " --- <relationship>" of the person to the centre person, when asked for and there is one.
    fn comment(
        &self,
        rel_calc: &mut saga_calc::relationship::RelationshipCalculator,
        person: &Person,
    ) -> Result<String, ReportError> {
        if !self.relationships {
            return Ok(String::new());
        }
        let (relation, _, _) = rel_calc
            .get_one_relationship(
                self.database,
                Some(&self.center_person),
                person,
                Some(&self.locale.locale),
            )
            .map_err(report_error)?;
        // FIXME this won't work for RTL languages
        Ok(if relation.is_empty() {
            String::new()
        } else {
            format!(" --- {relation}")
        })
    }

    fn yeartxt(&self, year: i64) -> String {
        if self.showyear {
            format!("({year}) ")
        } else {
            String::new()
        }
    }

    /// `collect_data`: the dates and texts of the people the filter selects.
    fn collect_data(
        &mut self,
        filter: &saga_calc::filters::GenericFilter,
    ) -> Result<(), ReportError> {
        let all = self.database.get_person_handles();
        let people = filter
            .apply(self.database, Some(&all), false)
            .map_err(report_error)?;
        let translation = self.locale.translation.clone();
        let ngettext = |msgid: &str, n: i64| translation.ngettext(msgid, msgid, n);
        let mut rel_calc = get_relationship_calculator(true, Some(&self.locale.locale));
        for person_handle in &people {
            let person = self
                .database
                .get_person_from_handle(person_handle)
                .map_err(report_error)?;
            let mut short_name = self.get_name(&person, None)?;
            let birth_date = match person.get_birth_ref() {
                Some(birth_ref) => Some(
                    self.database
                        .get_event_from_handle(birth_ref.r#ref.as_deref().unwrap_or(""))
                        .map_err(report_error)?
                        .date,
                ),
                None => None,
            };
            if let Some(birth_date) = birth_date.filter(|d| self.birthdays && d.is_valid()) {
                let birth_date = gregorian(&birth_date);
                let year = birth_date.get_year();
                let (month, day) = (birth_date.get_month(), birth_date.get_day());
                let prob_alive_date = Date::from_ymd(self.year, month, day);
                let (month, day) = birth_date.anniversary(self.year);
                let nyears = self.year - year;
                // add some things to handle maiden name:
                let father_lastname = self.father_lastname(&person)?; // husband, actually
                short_name = self.get_name(&person, father_lastname.as_deref())?;
                let alive = self.probably_alive(&person, &prob_alive_date)?;
                if (self.alive && alive) || !self.alive {
                    let comment = self.comment(&mut rel_calc, &person)?;
                    let deadtxt = if alive { "" } else { self.deadtxt.as_str() };
                    let yeartxt = self.yeartxt(year);
                    let text = if nyears == 0 {
                        self.locale
                            .tr("* %(person)s, birth %(relation)s")
                            .replacen("%(person)s", &short_name, 1)
                            .replacen("%(relation)s", &comment, 1)
                    } else {
                        // Translators: leave all/any {...} untranslated
                        format_named(
                            &ngettext("* {year}{person}{dead}, {age}{relation}", nyears),
                            &[
                                ("year", &yeartxt),
                                ("person", &short_name),
                                ("dead", deadtxt),
                                ("age", &nyears.to_string()),
                                ("relation", &comment),
                            ],
                        )
                    };
                    let fact = Fact {
                        kind: Kind::Birth,
                        who: with_dead(&short_name, deadtxt),
                        years: Some((year, nyears)),
                        relation: bare_relation(&comment),
                    };
                    self.add_day_item(text, month, day, Some(person.clone()), fact);
                }
            }
            if self.anniversaries {
                for fhandle in person.get_family_handle_list() {
                    let fam = self
                        .database
                        .get_family_from_handle(fhandle)
                        .map_err(report_error)?;
                    // with next person if the father is not "person"; this will keep from duplicating the anniversary
                    if fam.get_father_handle() != person.handle.as_ref() {
                        continue;
                    }
                    let Some(spouse_handle) = non_empty(&fam.mother_handle) else {
                        continue;
                    };
                    let Ok(spouse) = self.database.get_person_from_handle(spouse_handle) else {
                        continue;
                    };
                    let spouse_name = self.get_name(&spouse, None)?;
                    short_name = self.get_name(&person, None)?;
                    // TEMP: this will handle ordered events
                    let mut are_married = false;
                    for event_ref in &fam.event_ref_list {
                        let event = self
                            .database
                            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                            .map_err(report_error)?;
                        let etype = event.r#type.value();
                        if [EventType::MARRIAGE, EventType::MARR_ALT].contains(&etype) {
                            are_married = true;
                        } else if [
                            EventType::DIVORCE,
                            EventType::ANNULMENT,
                            EventType::DIV_FILING,
                        ]
                        .contains(&etype)
                        {
                            are_married = false;
                        }
                    }
                    if !are_married {
                        continue;
                    }
                    for event_ref in &fam.event_ref_list {
                        let event = self
                            .database
                            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                            .map_err(report_error)?;
                        if !event.date.is_valid() {
                            continue;
                        }
                        let event_obj = gregorian(&event.date);
                        let year = event_obj.get_year();
                        let (month, day) = (event_obj.get_month(), event_obj.get_day());
                        let nyears = self.year - year;
                        let prob_alive_date = Date::from_ymd(self.year, month, day);
                        let alive1 = self.probably_alive(&person, &prob_alive_date)?;
                        let alive2 = self.probably_alive(&spouse, &prob_alive_date)?;
                        let deadtxt1 = if alive1 { "" } else { self.deadtxt.as_str() };
                        let deadtxt2 = if alive2 { "" } else { self.deadtxt.as_str() };
                        let yeartxt = self.yeartxt(year);
                        // Gramps makes the text of a wedding of the report's year ("⚭ %(spouse)s and\n %(person)s, wedding") but adds only the others.
                        if nyears != 0 {
                            // Translators: leave all/any {...} untranslated
                            let text = format_named(
                                &ngettext(
                                    "⚭ {year}{spouse}{deadtxt2} and\n {person}{deadtxt1}, {nyears}",
                                    nyears,
                                ),
                                &[
                                    ("year", &yeartxt),
                                    ("spouse", &spouse_name),
                                    ("deadtxt2", deadtxt2),
                                    ("person", &short_name),
                                    ("deadtxt1", deadtxt1),
                                    ("nyears", &nyears.to_string()),
                                ],
                            );
                            if (self.alive && alive1 && alive2) || !self.alive {
                                let who = self
                                    .locale
                                    .tr("%(father)s and %(mother)s")
                                    .replace("%(father)s", &with_dead(&short_name, deadtxt1))
                                    .replace("%(mother)s", &with_dead(&spouse_name, deadtxt2));
                                let fact = Fact {
                                    kind: Kind::Wedding,
                                    who,
                                    years: Some((year, nyears)),
                                    relation: String::new(),
                                };
                                self.add_day_item(text, month, day, Some(spouse.clone()), fact);
                            }
                        }
                    }
                }
            }
            let death_date = match person.get_death_ref() {
                Some(death_ref) => Some(
                    self.database
                        .get_event_from_handle(death_ref.r#ref.as_deref().unwrap_or(""))
                        .map_err(report_error)?
                        .date,
                ),
                None => None,
            };
            if let Some(death_date) =
                death_date.filter(|d| self.death_anniversaries && !self.alive && d.is_valid())
            {
                let death_date = gregorian(&death_date);
                let year = death_date.get_year();
                let (month, day) = (death_date.get_month(), death_date.get_day());
                let nyears = self.year - year;
                let comment = self.comment(&mut rel_calc, &person)?;
                let yeartxt = self.yeartxt(year);
                let text = if nyears == 0 {
                    // In the language of the interface, as Gramps writes it with `_`.
                    format_named(
                        &tr("✝ {person}, death {relation}"),
                        &[("person", &short_name), ("relation", &comment)],
                    )
                } else {
                    format_named(
                        &ngettext("✝ {year}{person}, {age}{relation}", nyears),
                        &[
                            ("year", &yeartxt),
                            ("person", &short_name),
                            ("age", &nyears.to_string()),
                            ("relation", &comment),
                        ],
                    )
                };
                let fact = Fact {
                    kind: Kind::Death,
                    who: short_name.clone(),
                    years: Some((year, nyears)),
                    relation: bare_relation(&comment),
                };
                self.add_day_item(text, month, day, Some(person.clone()), fact);
            }
        }
        Ok(())
    }

    /// `write_report` after `collect_data`: the title, the texts, the relationship line, then a page per month.
    fn write(&self, doc: &mut dyn TextDoc) -> Result<(), ReportError> {
        let locale = self.locale;
        let tr_locale = |s: &str| locale.tr(s);
        super::heading(doc, &tr_locale, "Birthday and Anniversary Report", "");
        doc.start_paragraph("BIR-Title", None);
        let str1 = if self.titletext == tr(TITLE0) {
            locale.tr(TITLE0)
        } else {
            self.titletext.clone()
        };
        // localized year
        let title = locale
            .tr("%(str1)s: %(str2)s")
            .replacen("%(str1)s", &str1, 1)
            .replacen("%(str2)s", &locale.get_date(&Date::from_year(self.year)), 1);
        let mark = IndexMark::new(&title, INDEX_TYPE_TOC, 1);
        doc.write_text(&title, Some(&mark), false);
        doc.end_paragraph();
        for (text, style, title) in [
            (&self.text1, "BIR-Text1style", Some(TITLE1)),
            (&self.text2, "BIR-Text2style", Some(TITLE2)),
            (&self.text3, "BIR-Text3style", None),
        ] {
            let text = footer_line(text, title, &|t: &str| locale.tr(t));
            // The lines nobody has written say nothing the title and the foot of the page do not.
            let default = title.map(|t| saga_title(locale.tr(t)));
            if text.trim().is_empty() || doc.has_saga_look() && default.as_ref() == Some(&text) {
                continue;
            }
            doc.start_paragraph(style, None);
            doc.write_text(&text, None, false);
            doc.end_paragraph();
        }
        if self.relationships {
            let name = self.center_person.get_primary_name();
            doc.start_paragraph("BIR-Text3style", None);
            let mark =
                get_person_mark(self.database, Some(&self.center_person)).map_err(report_error)?;
            let name = locale
                .name_display
                .display_name(Some(name))
                .map_err(report_error)?;
            // feature request 2356: avoid genitive form
            let text = locale
                .tr("Relationships shown are to %s")
                .replacen("%s", &name, 1);
            doc.write_text(&text, mark.as_ref(), false);
            doc.end_paragraph();
        }
        if doc.has_saga_look() {
            self.write_legend(doc);
        }
        for month in 1..=12 {
            if doc.has_saga_look() {
                self.compose_month(doc, month)?;
            } else {
                self.print_page(doc, month)?;
            }
        }
        Ok(())
    }

    /// `print_page`: a month.
    fn print_page(&self, doc: &mut dyn TextDoc, month: i64) -> Result<(), ReportError> {
        let dd = self.locale.ldd.base();
        doc.start_paragraph("BIR-Monthstyle", None);
        doc.write_text(
            &capitalize(&dd.ds.long_months[month as usize].to_string()),
            None,
            false,
        );
        doc.end_paragraph();
        for day in 1..=days_in_month(self.year, month) {
            let mut started_day = false;
            for (p, p_obj, _) in self.calendar.get(&(month, day)).into_iter().flatten() {
                let mark = get_person_mark(self.database, p_obj.as_ref()).map_err(report_error)?;
                let p = p.replace('\n', " ");
                if !started_day {
                    doc.start_paragraph("BIR-Daystyle", None);
                    doc.write_text(&day.to_string(), None, false);
                    doc.end_paragraph();
                    started_day = true;
                }
                doc.start_paragraph("BIR-Datastyle", None);
                doc.write_text(&p, mark.as_ref(), false);
                doc.end_paragraph();
            }
        }
        Ok(())
    }
}

/// A name and the symbol of the dead, set apart from it; Gramps' own symbol is written as that of the legend.
fn with_dead(name: &str, dead: &str) -> String {
    format!("{name} {}", dead.replace(DEADTXT, DIED))
        .trim_end()
        .to_owned()
}

/// The relationship of a comment, " --- <relationship>".
fn bare_relation(comment: &str) -> String {
    comment.strip_prefix(" --- ").unwrap_or(comment).to_owned()
}

/// The report as Saga composes it for the documents with its look (`port/notes.md`, M8): what `print_page` writes, a line for each event in columns, the oldest of a day first.
impl BirthdayReport<'_> {
    /// A cell of one line, or an empty one.
    fn cell(doc: &mut dyn TextDoc, cell: &str, style: &str, text: &str, mark: Option<&IndexMark>) {
        doc.start_cell(cell, 1);
        doc.start_paragraph(style, None);
        doc.write_text(text, mark, false);
        doc.end_paragraph();
        doc.end_cell();
    }

    /// What each symbol used stands for.
    fn write_legend(&self, doc: &mut dyn TextDoc) {
        let kinds: std::collections::BTreeSet<Kind> =
            self.calendar.values().flatten().map(|i| i.2.kind).collect();
        let legend: Vec<String> = [
            (Kind::Birth, "Birth"),
            (Kind::Wedding, "Marriage"),
            (Kind::Death, "Death"),
        ]
        .into_iter()
        .filter(|(kind, _)| kinds.contains(kind))
        .map(|(kind, name)| format!("{} {}", kind.symbol().0, self.locale.tr(name)))
        .collect();
        if !legend.is_empty() {
            doc.start_paragraph("Saga-Legend", None);
            doc.write_text(&legend.join("   ·   "), None, false);
            doc.end_paragraph();
        }
    }

    /// A month, when something is remembered in it: each day a row, which a page break does not cut.
    fn compose_month(&self, doc: &mut dyn TextDoc, month: i64) -> Result<(), ReportError> {
        // The days of the year only, as `print_page`.
        let days: Vec<_> = self
            .calendar
            .range((month, 1)..=(month, days_in_month(self.year, month)))
            .collect();
        if days.is_empty() {
            return Ok(());
        }
        let dd = self.locale.ldd.base();
        doc.start_paragraph("BIR-Monthstyle", None);
        doc.write_text(
            &capitalize(&dd.ds.long_months[month as usize].to_string()),
            None,
            false,
        );
        doc.end_paragraph();
        doc.start_table("Days", "Saga-Days");
        for ((_, day), items) in days {
            let mut items: Vec<&DayItem> = items.iter().collect();
            items.sort_by_key(|(_, _, fact)| (fact.years.map(|(year, _)| year), fact.kind));
            doc.start_row();
            Self::cell(doc, "Saga-DayRow", "Saga-Day", &day.to_string(), None);
            doc.start_cell("Saga-DayRow", 1);
            doc.start_table("Events", "Saga-DayEvents");
            for (_, person, fact) in items {
                let mark = get_person_mark(self.database, person.as_ref()).map_err(report_error)?;
                self.compose_fact(doc, fact, mark.as_ref());
            }
            doc.end_table();
            doc.end_cell();
            doc.end_row();
        }
        doc.end_table();
        Ok(())
    }

    /// An event: its symbol, who, the year, the years since; the fiftieth and the following fifties stand out.
    fn compose_fact(&self, doc: &mut dyn TextDoc, fact: &Fact, mark: Option<&IndexMark>) {
        doc.start_row();
        let (symbol, style) = fact.kind.symbol();
        Self::cell(doc, "Saga-Cell", style, symbol, None);
        let holiday = fact.kind == Kind::Holiday;
        doc.start_cell("Saga-Cell", 1);
        doc.start_paragraph(if holiday { "Saga-Holiday" } else { "Saga-Who" }, None);
        doc.write_text(&fact.who, mark, false);
        doc.end_paragraph();
        if !fact.relation.is_empty() {
            doc.start_paragraph("Saga-Detail", None);
            doc.write_text(&fact.relation, None, false);
            doc.end_paragraph();
        }
        doc.end_cell();
        let (mut year, mut since, mut style) = (String::new(), String::new(), "Saga-Years");
        if let Some((event_year, nyears)) = fact.years {
            if self.showyear {
                year = event_year.to_string();
            }
            if nyears != 0 {
                since = self
                    .locale
                    .translation
                    .ngettext("{number_of} year", "{number_of} years", nyears)
                    .replace("{number_of}", &nyears.to_string());
            }
            if nyears > 0 && nyears % 50 == 0 {
                style = "Saga-RoundYears";
            }
        }
        Self::cell(doc, "Saga-Cell", "Saga-Years", &year, None);
        Self::cell(doc, "Saga-Cell", style, &since, None);
        doc.end_row();
    }
}

/// `BirthdayReport(database, options, user)` then `write_report`, into `doc`. `name_formats` are the tree's name formats. Gramps' progress meters are left out.
pub fn write_report(
    database: &dyn ReadDb,
    menu: &Menu,
    name_formats: &[NameFormat],
    doc: &mut dyn TextDoc,
) -> Result<(), ReportError> {
    let trans = value_of(menu, "trans").py_str();
    let name_format = preferences_name_format();
    let llocale = report_locale(&trans, name_formats, name_format).locale;
    // `run_private_data_option`; the report has its own "living people" option ("alive").
    stdoptions::with_report_database(database, menu, Some(&llocale), &mut |db| {
        let get_int = |name: &str| value_of(menu, name).as_int().unwrap_or(0);
        let get_bool = |name: &str| value_of(menu, name).truth();
        let get_str = |name: &str| value_of(menu, name).py_str();
        let filter = menu
            .get_option_by_name("filter")
            .and_then(|o| o.get_filter())
            .cloned()
            .ok_or_else(|| ReportError::new("IndexError: list index out of range", ""))?;
        let pid = get_str("pid");
        let mut base = ReportBase {
            database: db,
            standalone: false,
            locale: Some(report_locale(&trans, name_formats, name_format)),
        };
        stdoptions::run_name_format_option(&mut base, menu);
        let center_person = db
            .get_person_from_saga_id(&pid)
            .map_err(report_error)?
            .ok_or_else(|| {
                ReportError::new(
                    &tr("Person %s is not in the Database").replacen("%s", &pid, 1),
                    "",
                )
            })?;
        let locale = base.locale.as_ref().expect("set above");
        let mut report = BirthdayReport {
            database: db,
            locale,
            titletext: get_str("titletext"),
            relationships: get_bool("relationships"),
            year: get_int("year"),
            country: get_int("country"),
            maiden_name: get_str("maiden_name"),
            alive: get_bool("alive"),
            birthdays: get_bool("birthdays"),
            anniversaries: get_bool("anniversaries"),
            death_anniversaries: get_bool("death_anniversaries"),
            text1: get_str("text1"),
            text2: get_str("text2"),
            text3: get_str("text3"),
            deadtxt: get_str("deadtxt"),
            showyear: get_bool("showyear"),
            inc_gid: get_bool("inc_id"),
            center_person,
            calendar: BTreeMap::new(),
        };
        // get the information, first from holidays:
        if report.country != 0 {
            report.get_holidays()?;
        }
        // get data from database:
        report.collect_data(&filter)?;
        // generate the report:
        report.write(doc)
    })
}

/// `BirthdayOptions`: the options of the Birthday and Anniversary Report.
#[derive(Clone)]
pub struct BirthdayOptions {
    person_of_id: PersonOfId,
}

impl BirthdayOptions {
    /// `BirthdayOptions(name, dbase)`: the options read the database through `person_of_id`.
    pub fn new(person_of_id: PersonOfId) -> Self {
        BirthdayOptions { person_of_id }
    }

    /// `__update_filters`: update the filter list based on the selected person.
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
            .map(|p| p.saga_id.clone().unwrap_or_default());
        let filter_list = get_person_filters(name.as_deref().zip(pid.as_deref()), false);
        menu.set_filters("filter", filter_list);
    }

    /// `__filter_changed`: if the filter is not specific to a person, disable the person option.
    fn filter_changed(menu: &mut Menu) {
        let filter_value = value_of(menu, "filter");
        // "Entire Database" (as "include_single=False"); the other filters need a center person (assume custom ones too).
        menu.set_available("pid", filter_value.as_int() != Some(0));
    }
}

/// `make_my_style`: a paragraph style and a graphics style of the same name, in a serif font, without borders. `justified` replaces the alignment.
#[allow(clippy::too_many_arguments)]
fn make_my_style(
    default_style: &mut StyleSheet,
    name: &str,
    description: &str,
    size: f64,
    justified: &str,
    italic: i64,
    bold: i64,
    indent: Option<f64>,
) {
    // Paragraph:
    let mut f = FontStyle::new();
    f.set_size(size);
    f.set_type_face(FONT_SERIF);
    f.set_italic(italic);
    f.set_bold(bold);
    let mut p = ParagraphStyle::new();
    p.set_font(&f);
    p.set_alignment(PARA_ALIGN_CENTER);
    p.set_description(description);
    p.set_top_border(0);
    p.set_left_border(0);
    p.set_bottom_border(0);
    p.set_right_border(0);
    if let Some(indent) = indent {
        p.set_first_indent(indent);
    }
    match justified {
        "left" => p.set_alignment(PARA_ALIGN_LEFT),
        "right" => p.set_alignment(PARA_ALIGN_RIGHT),
        "center" => p.set_alignment(PARA_ALIGN_CENTER),
        _ => {}
    }
    default_style.add_paragraph_style(name, &p);
    // Graphics:
    let mut g = GraphicsStyle::new();
    g.set_paragraph_style(name);
    g.set_line_width(0.0);
    default_style.add_draw_style(name, &g);
}

impl OptionsClass for BirthdayOptions {
    /// Add the options for the text birthday report.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = tr("Report Options");

        let mut filter = MenuOption::filter(&tr("Filter"), 0);
        filter.set_help(&tr("Select the filter to be applied to the report."));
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

        for (name, label, default, help) in [
            ("titletext", "Title text", tr(TITLE0), "Title of report"),
            (
                "text1",
                "Text Area 1",
                tr(TITLE1),
                "First line of text at bottom of report",
            ),
            (
                "text2",
                "Text Area 2",
                saga_title(tr(TITLE2)),
                "Second line of text at bottom of report",
            ),
            (
                "text3",
                "Text Area 3",
                URL_HOMEPAGE.to_owned(),
                "Third line of text at bottom of report",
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

        stdoptions::add_private_data_option(menu, &category_name, true);

        // Gramps has a tick box, "Include only living people", which is on and leaves the deaths in: the deaths of a family tree without its births. Saga asks who to include, everyone first (`port/notes.md`, M8); the values are those of the tick box, so that saved options are read.
        let mut alive = MenuOption::enumerated_list(&tr("People to include"), PyValue::Bool(false));
        alive.add_item(PyValue::Bool(false), &tr("Everyone"));
        alive.add_item(PyValue::Bool(true), &tr("Living people only"));
        alive.set_help(&tr(
            "Living people only: their birthdays, and the anniversaries of the couples still alive.",
        ));
        menu.add_option(&category_name, "alive", alive);

        stdoptions::add_saga_id_option(menu, &category_name, false);

        let mut deadtxt = MenuOption::string(&tr("Dead Symbol"), &tr(DEADTXT));
        deadtxt.set_help(&tr(
            "This will show after name to indicate that person is dead",
        ));
        menu.add_option(&category_name, "deadtxt", deadtxt);

        Self::update_filters(menu, &self.person_of_id);

        stdoptions::add_localization_option(menu, &category_name);

        let mut showyear = MenuOption::boolean(&tr("Show event year"), true);
        showyear.set_help(&tr("Prints the year the event took place in the report"));
        menu.add_option(&category_name, "showyear", showyear);

        let category_name = tr("Content");

        // `time.localtime()[0]`, from the clock tests fix.
        let this_year = saga_calc::alive::today().get_year();
        let mut year = MenuOption::number(
            &tr("Year of report"),
            PyValue::Int(this_year),
            PyValue::Int(1000),
            PyValue::Int(3000),
            PyValue::Int(1),
        );
        year.set_help(&tr("Year of report"));
        menu.add_option(&category_name, "year", year);

        let mut country = MenuOption::enumerated_list(&tr("Country for holidays"), PyValue::Int(0));
        for (count, c) in countries().iter().enumerate() {
            country.add_item(PyValue::Int(count as i64), c);
        }
        country.set_help(&tr("Select the country to see associated holidays"));
        menu.add_option(&category_name, "country", country);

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
                "death_anniversaries",
                "Include death anniversaries",
                true,
                "Whether to include anniversaries of death",
            ),
            (
                "relationships",
                "Include relationship to center person",
                false,
                "Whether to include relationships to the center person",
            ),
        ] {
            let mut option = MenuOption::boolean(&tr(label), default);
            option.set_help(&tr(help));
            menu.add_option(&category_name, name, option);
        }
    }

    /// Add the styles used in this report.
    fn make_default_style(&self, default_style: &mut StyleSheet) {
        let styles: [StyleSpec; 7] = [
            ("BIR-Title", "Title text style", 14.0, "center", 0, 1, None),
            (
                "BIR-Datastyle",
                "Data text display",
                12.0,
                "left",
                0,
                0,
                Some(1.0),
            ),
            (
                "BIR-Daystyle",
                "Day text style",
                12.0,
                "left",
                1,
                1,
                Some(0.5),
            ),
            (
                "BIR-Monthstyle",
                "Month text style",
                14.0,
                "left",
                0,
                1,
                None,
            ),
            (
                "BIR-Text1style",
                "Text at bottom, line 1",
                12.0,
                "center",
                0,
                0,
                None,
            ),
            (
                "BIR-Text2style",
                "Text at bottom, line 2",
                12.0,
                "center",
                0,
                0,
                None,
            ),
            (
                "BIR-Text3style",
                "Text at bottom, line 3",
                12.0,
                "center",
                0,
                0,
                None,
            ),
        ];
        for (name, description, size, justified, italic, bold, indent) in styles {
            make_my_style(
                default_style,
                name,
                &tr(description),
                size,
                justified,
                italic,
                bold,
                indent,
            );
        }
    }
}
