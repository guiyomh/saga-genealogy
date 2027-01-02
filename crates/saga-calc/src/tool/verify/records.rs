//! What the rules read of a person and of a family, once.

use saga_date::date::{Date, Modifier, Quality};
use saga_db::DbError;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::nametype::NameType;
use saga_model::person::{Gender, Person};
use saga_model::surnamebase::SurnameBase;

use crate::dbread::ReadDb;
use crate::tool::ToolError;
use crate::utils_db::family_name;

/// The sort value of a date: a number of days, negative before 4713 BC.
pub(super) type Day = i64;

/// The day a date sorts at, `None` for a date without one. Most rules know no date before 4713 BC: see [`after_4713_bc`].
fn sort_of(date: &Date) -> Option<Day> {
    Some(date.get_sort_value()).filter(|day| *day != 0)
}

fn after_4713_bc(day: &Day) -> bool {
    *day > 0
}

/// The day a date sorts at, for the rules that know none before 4713 BC.
fn day_of(date: &Date) -> Option<Day> {
    sort_of(date).filter(after_4713_bc)
}

/// Whether a date names its day and its month.
fn is_exact(date: &Date) -> bool {
    date.get_day() != 0 && date.get_month() != 0
}

/// The date of an event, as exact as the user asks for.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Recorded {
    sort: Option<Day>,
    /// Whether the date names its day and its month.
    is_exact: bool,
    /// The first and the last day the date can be, when it says so for sure.
    days: Option<(Day, Day)>,
}

/// The first and the last day a date can be: itself when it is exact, those of its month or of its year otherwise. `None` for a date that is uncertain in another way ("about", "before", "estimated"…).
fn days_of(date: &Date) -> Option<(Day, Day)> {
    let first = day_of(date)?;
    let certain = date.modifier == Modifier::None && date.quality == Quality::None;
    if !certain || !date.get_year_valid() {
        return None;
    }
    if is_exact(date) {
        return Some((first, first));
    }
    let begins = |year, month| {
        let mut next = date.clone();
        next.set_yr_mon_day(year, month, 1, None).ok()?;
        day_of(&next)
    };
    // The last month of a year may not be the twelfth, which the end of the year covers. A Hebrew year may lack its sixth month, which then begins with the seventh.
    let (year, month) = (date.get_year(), date.get_month());
    let end = match month {
        1..12 => (month + 1..=12).find_map(|month| begins(year, month).filter(|day| *day > first)),
        _ => begins(year + 1, 1),
    };
    Some((first, end? - 1))
}

impl Recorded {
    fn new(date: &Date) -> Self {
        Recorded {
            sort: sort_of(date),
            is_exact: is_exact(date),
            days: days_of(date),
        }
    }

    /// The day to judge by, however long ago: that of an inexact date only when the user wants it (`estimate_age`).
    pub(super) fn sort(&self, estimate: bool) -> Option<Day> {
        self.sort.filter(|_| estimate || self.is_exact)
    }

    /// The same, for the rules that know no date before 4713 BC.
    pub(super) fn day(&self, estimate: bool) -> Option<Day> {
        self.sort(estimate).filter(after_4713_bc)
    }

    /// Whether this date is later than another: for sure when one has no day, by the days written when both have one.
    pub(super) fn is_after(&self, other: Recorded) -> bool {
        goes_back(self.exact(), other.exact())
            || matches!((self.days, other.days), (Some((first, _)), Some((_, last))) if first > last)
    }

    /// The day of a date that names its day and its month.
    pub(super) fn exact(&self) -> Option<Day> {
        self.day(false)
    }
}

/// Follows the exact dates of a list of events, and tells when one comes before the previous one.
#[derive(Default)]
struct Chronology {
    previous: Option<Day>,
    broken: bool,
}

impl Chronology {
    fn add(&mut self, date: &Date) {
        if is_exact(date) {
            let day = day_of(date);
            self.broken |= goes_back(self.previous, day);
            self.previous = day;
        }
    }
}

/// Whether a day comes before the previous one, both known.
pub(super) fn goes_back(previous: Option<Day>, day: Option<Day>) -> bool {
    matches!((previous, day), (Some(previous), Some(day)) if day < previous)
}

fn event_of(db: &dyn ReadDb, event_ref: &EventRef) -> Result<Event, DbError> {
    db.get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or_default())
}

/// `VerifyPerson`: what the rules read of a person. `Default` is `VerifyPerson(None, None)`, the missing parent of a family.
#[derive(Debug, Default)]
pub(super) struct VerifyPerson {
    pub(super) handle: Handle,
    pub(super) saga_id: String,
    pub(super) name: String,
    pub(super) gender: Gender,
    /// The surname, when the primary name is a birth name that has one.
    pub(super) birth_surname: Option<String>,
    pub(super) birth: Recorded,
    pub(super) baptism: Recorded,
    pub(super) death: Recorded,
    pub(super) burial: Recorded,
    /// The record of the person names a death, dated or not.
    pub(super) is_dead: bool,
    pub(super) birth_date_invalid: bool,
    pub(super) death_date_invalid: bool,
    pub(super) has_unknown_role: bool,
    pub(super) events_in_wrong_order: bool,
    pub(super) families: Vec<Handle>,
    pub(super) parent_families: Vec<Handle>,
}

impl VerifyPerson {
    /// `VerifyPerson(db, person)`.
    pub(super) fn new(db: &dyn ReadDb, person: &Person) -> Result<Self, ToolError> {
        let name = person.get_primary_name();
        let is_birth_name = *name.get_type() == NameType::BIRTH;
        let mut this = VerifyPerson {
            handle: person.handle.clone().unwrap_or_default(),
            saga_id: person.saga_id.clone().unwrap_or_default(),
            name: name.get_name(),
            gender: person.gender,
            birth_surname: Some(name.get_surname()).filter(|s| is_birth_name && !s.is_empty()),
            is_dead: person.get_death_ref().is_some(),
            families: person.family_list.clone(),
            parent_families: person.parent_family_list.clone(),
            ..VerifyPerson::default()
        };
        let mut chronology = Chronology::default();
        for event_ref in &person.event_ref_list {
            let event = event_of(db, event_ref)?;
            chronology.add(&event.date);
            match event_ref.get_role() {
                EventRoleType::Unknown => this.has_unknown_role = true,
                EventRoleType::Primary => this.add(&event),
                _ => {}
            }
        }
        this.events_in_wrong_order = chronology.broken;
        Ok(this)
    }

    /// An event of the person's own: the last one of its type counts.
    fn add(&mut self, event: &Event) {
        let date = Recorded::new(&event.date);
        match event.r#type {
            EventType::Birth => {
                self.birth = date;
                self.birth_date_invalid |= !event.date.get_valid();
            }
            EventType::Death => {
                self.death = date;
                self.death_date_invalid |= !event.date.get_valid();
            }
            EventType::Baptism => self.baptism = date,
            // A christening stands for a baptism without a date.
            EventType::Christen if self.baptism.sort.is_none() => self.baptism = date,
            EventType::Burial => self.burial = date,
            _ => {}
        }
    }
}

/// `VerifyFamily`: what the rules read of a family.
#[derive(Debug, Default)]
pub(super) struct VerifyFamily {
    pub(super) handle: Handle,
    pub(super) saga_id: String,
    pub(super) name: String,
    pub(super) father: Option<Handle>,
    pub(super) mother: Option<Handle>,
    pub(super) children: Vec<ChildRef>,
    pub(super) marriage: Option<Day>,
    pub(super) divorce: Option<Day>,
    /// Married, or in a civil union.
    pub(super) is_married: bool,
    pub(super) has_unknown_role: bool,
    pub(super) events_in_wrong_order: bool,
}

impl VerifyFamily {
    /// `VerifyFamily(db, family)`.
    pub(super) fn new(db: &dyn ReadDb, family: &Family) -> Result<Self, ToolError> {
        let mut this = VerifyFamily {
            handle: family.handle.clone().unwrap_or_default(),
            saga_id: family.saga_id.clone().unwrap_or_default(),
            name: family_name(family, db, None)?,
            father: family.father_handle.clone(),
            mother: family.mother_handle.clone(),
            children: family.child_ref_list.clone(),
            is_married: matches!(
                family.get_relationship(),
                FamilyRelType::Married | FamilyRelType::CivilUnion
            ),
            ..VerifyFamily::default()
        };
        let mut chronology = Chronology::default();
        for event_ref in &family.event_ref_list {
            let event = event_of(db, event_ref)?;
            chronology.add(&event.date);
            match event_ref.get_role() {
                EventRoleType::Unknown => this.has_unknown_role = true,
                EventRoleType::Family | EventRoleType::Primary => match event.r#type {
                    EventType::Marriage => this.marriage = day_of(&event.date),
                    EventType::Divorce => this.divorce = day_of(&event.date),
                    _ => {}
                },
                _ => {}
            }
        }
        this.events_in_wrong_order = chronology.broken;
        Ok(this)
    }
}
