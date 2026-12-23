//! Port of gramps/plugins/lib/librecords.py: the records of people and families (the youngest and oldest at an event, the most children, the longest marriage…), as the Records report and the Records gramplet show them.
//!
//! `find_records` walks the people of the filter, then their families, and keeps for each record of [`RECORDS`] the `top_size` first values, with every value equal to the last one kept. A value is a [`Span`] between two dates or a number of children, as Gramps' `_record` takes either.
//!
//! Deviations (`port/notes.md`, M8): `_get_styled` has no `placeholder` argument, which no caller of Gramps sets and which would raise an `AttributeError` on `Name.surname`; the filter's matches come in handle order (the `apply` deviation of the filters, M6).

use std::cmp::Ordering;

use saga_calc::alive::{probably_alive, today};
use saga_calc::dbread::ReadDb;
use saga_calc::filters::GenericFilter;
use saga_calc::proxy::living::LivingProxyDb;
use saga_calc::proxy::proxybase::basedb;
use saga_date::date::{Comparison, Date, Span};
use saga_db::DbError;
use saga_i18n::Translation;
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::datebase::DateBase;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::grampstype::GrampsType;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};

use crate::report::ReportError;

/// The list of records: the text (translated when shown), the name of the record and whether the report includes it by default.
pub const RECORDS: [(&str, &str, bool); 23] = [
    ("Youngest living person", "person_youngestliving", true),
    ("Oldest living person", "person_oldestliving", true),
    ("Person died at youngest age", "person_youngestdied", false),
    ("Person died at oldest age", "person_oldestdied", true),
    (
        "Person married at youngest age",
        "person_youngestmarried",
        true,
    ),
    ("Person married at oldest age", "person_oldestmarried", true),
    (
        "Person divorced at youngest age",
        "person_youngestdivorced",
        false,
    ),
    (
        "Person divorced at oldest age",
        "person_oldestdivorced",
        false,
    ),
    ("Youngest father", "person_youngestfather", true),
    ("Youngest mother", "person_youngestmother", true),
    ("Oldest father", "person_oldestfather", true),
    ("Oldest mother", "person_oldestmother", true),
    ("Father with most children", "person_mostkidsfather", false),
    ("Mother with most children", "person_mostkidsmother", false),
    (
        "Father with most grandchildren",
        "person_mostgrandkidsfather",
        false,
    ),
    (
        "Mother with most grandchildren",
        "person_mostgrandkidsmother",
        false,
    ),
    ("Couple with most children", "family_mostchildren", true),
    (
        "Living couple married most recently",
        "family_youngestmarried",
        true,
    ),
    (
        "Living couple married most long ago",
        "family_oldestmarried",
        true,
    ),
    ("Shortest past marriage", "family_shortest", false),
    ("Longest past marriage", "family_longest", true),
    (
        "Couple with smallest age difference",
        "family_smallestagediff",
        true,
    ),
    (
        "Couple with biggest age difference",
        "family_biggestagediff",
        true,
    ),
];

/// `CALLNAME_DONTUSE`: the call name is not used.
pub const CALLNAME_DONTUSE: i64 = 0;
/// `CALLNAME_REPLACE`: the call name replaces the first names.
pub const CALLNAME_REPLACE: i64 = 1;
/// `CALLNAME_UNDERLINE_ADD`: the call name is underlined in the first names, or added to them.
pub const CALLNAME_UNDERLINE_ADD: i64 = 2;

/// The value of a record: a span between two dates, or a number (of children or grandchildren).
#[derive(Debug, Clone, PartialEq)]
pub enum RecordValue {
    Span(Box<Span>),
    Number(i64),
}

impl RecordValue {
    /// `int(value)`: what Gramps compares, `Span.__int__` for a span.
    pub fn as_int(&self) -> i64 {
        match self {
            RecordValue::Span(span) => span.as_int(),
            RecordValue::Number(n) => *n,
        }
    }
}

/// Whether a record is about a person or a family (`"Person"`, `"Family"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandleType {
    Family,
    Person,
}

impl HandleType {
    /// The name Gramps gives it.
    pub fn as_str(self) -> &'static str {
        match self {
            HandleType::Person => "Person",
            HandleType::Family => "Family",
        }
    }
}

/// One entry of a record: Gramps' tuple `(sort, value, text, handle_type, handle)`.
#[derive(Debug, Clone)]
pub struct Record {
    /// The value the list is sorted on: the span's maximum for the lowest values, its minimum for the highest.
    pub sort: i64,
    pub value: RecordValue,
    /// The person's or the couple's name.
    pub text: StyledText,
    pub handle_type: HandleType,
    pub handle: Handle,
}

/// One record as `find_records` returns it: `(trans_text(text), varname, top)`.
#[derive(Debug, Clone)]
pub struct Records {
    pub text: String,
    pub varname: &'static str,
    pub top: Vec<Record>,
}

fn db_error(err: impl std::fmt::Display) -> ReportError {
    ReportError::new(&err.to_string(), "")
}

/// A read that Gramps tests for `None`: an object a proxy hides (a handle error) is `None`.
fn optional<T>(result: Result<T, DbError>) -> Result<Option<T>, ReportError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(DbError::Handle(_)) => Ok(None),
        Err(err) => Err(db_error(err)),
    }
}

/// `_good_date`.
fn good_date(date: Option<&Date>) -> bool {
    date.is_some_and(Date::is_valid)
}

/// `_find_death_date`: the date of the death, else of the first primary event that may stand for it.
fn find_death_date(db: &dyn ReadDb, person: &Person) -> Result<Option<Date>, ReportError> {
    if let Some(death_ref) = person.get_death_ref() {
        return Ok(Some(date_of(db, death_ref.r#ref.as_deref())?));
    }
    let primary = EventRoleType::from_value(EventRoleType::PRIMARY);
    for event_ref in person.get_primary_event_ref_list(&primary) {
        let event = db
            .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
            .map_err(db_error)?;
        if event.r#type.is_death_fallback() {
            return Ok(Some(event.get_date_object().clone()));
        }
    }
    Ok(None)
}

/// The date of the event a reference points to.
fn date_of(db: &dyn ReadDb, handle: Option<&str>) -> Result<Date, ReportError> {
    let event = db
        .get_event_from_handle(handle.unwrap_or(""))
        .map_err(db_error)?;
    Ok(event.get_date_object().clone())
}

/// `date1 - date2`: the span between them.
fn span(date1: &Date, date2: &Date) -> RecordValue {
    RecordValue::Span(Box::new(Span::new(date1, date2)))
}

/// The lists `find_records` fills, in the order of [`RECORDS`].
type Lists = [Vec<Record>; 23];

/// The index of a record in [`RECORDS`].
fn idx(varname: &str) -> usize {
    RECORDS
        .iter()
        .position(|(_, v, _)| *v == varname)
        .expect("a record of RECORDS")
}

/// `_record` on two lists of `lists`, by name (`None` for no list).
fn put(
    lists: &mut Lists,
    lowest: Option<&str>,
    highest: Option<&str>,
    entry: (RecordValue, &StyledText, HandleType, &Handle),
    top_size: i64,
) {
    let (value, text, handle_type, handle) = entry;
    let lo = lowest.map(idx);
    let hi = highest.map(idx);
    // The two lists are distinct records.
    let (mut lo_list, mut hi_list) = (None, None);
    for (i, list) in lists.iter_mut().enumerate() {
        if Some(i) == lo {
            lo_list = Some(list);
        } else if Some(i) == hi {
            hi_list = Some(list);
        }
    }
    record(
        lo_list,
        hi_list,
        value,
        text.clone(),
        handle_type,
        handle,
        top_size,
    );
}

/// `find_records(db, filter, top_size, callname, trans_text, name_format, living_mode)`: every record of [`RECORDS`], in its order. `trans_text` translates the texts (the report's language), `name_format` is the name format of the names, `None` for the displayer's own, `living_mode` the mode of the living people's proxy `db` stands behind, if any.
pub fn find_records(
    db: &dyn ReadDb,
    filter: Option<&GenericFilter>,
    top_size: i64,
    callname: i64,
    trans_text: &dyn Translation,
    name_format: Option<i64>,
    living_mode: i64,
) -> Result<Vec<Records>, ReportError> {
    // `get_unfiltered_person_from_handle`: the person before the living people's proxy changes them.
    let get_unfiltered_person_from_handle = |person_handle: &str| {
        if living_mode == LivingProxyDb::MODE_INCLUDE_ALL {
            optional(db.get_person_from_handle(person_handle))
        } else {
            optional(basedb(db).get_person_from_handle(person_handle))
        }
    };
    let is_alive = |person: Option<&Person>| -> Result<bool, ReportError> {
        // Gramps' `probably_alive(None, db)` raises; every caller has a person.
        let person =
            person.ok_or_else(|| db_error("'NoneType' object has no attribute 'handle'"))?;
        Ok(probably_alive(person, db, None, 0, None, None, None)
            .map_err(db_error)?
            .alive)
    };
    let styled =
        |person: &Person| get_styled_primary_name(person, callname, trans_text, name_format);

    let today_date = today();
    let mut lists: Lists = Default::default();

    // Person records
    let mut person_handle_list: Vec<Handle> = db.iter_person_handles().collect();

    if let Some(filter) = filter {
        person_handle_list = filter
            .apply(db, Some(&person_handle_list), false)
            .map_err(db_error)?;
    }

    for person_handle in &person_handle_list {
        let Some(person) = optional(db.get_person_from_handle(person_handle))? else {
            continue;
        };
        let unfil_person = get_unfiltered_person_from_handle(person_handle)?;

        // FIXME this should check for a "fallback" birth also/instead
        let Some(birth_ref) = person.get_birth_ref() else {
            // No birth event, so we can't calculate any age.
            continue;
        };

        let birth_date = date_of(db, birth_ref.r#ref.as_deref())?;

        let death_date = find_death_date(db, &person)?;

        if !good_date(Some(&birth_date)) {
            // Birth date unknown or incomplete, so we can't calculate any age.
            continue;
        }

        let name = styled(&person)?;
        let entry = |value: RecordValue| (value, &name, HandleType::Person, person_handle);

        match &death_date {
            None => {
                if is_alive(unfil_person.as_ref())? {
                    // Still living, look for age records
                    put(
                        &mut lists,
                        Some("person_youngestliving"),
                        Some("person_oldestliving"),
                        entry(span(&today_date, &birth_date)),
                        top_size,
                    );
                }
            }
            Some(death_date) if death_date.is_valid() => {
                // Already died, look for age records
                put(
                    &mut lists,
                    Some("person_youngestdied"),
                    Some("person_oldestdied"),
                    entry(span(death_date, &birth_date)),
                    top_size,
                );
            }
            Some(_) => {}
        }

        for family_handle in person.get_family_handle_list() {
            let family = db.get_family_from_handle(family_handle).map_err(db_error)?;

            let mut marriage_date = None;
            let mut divorce_date = None;
            for event_ref in family.get_event_ref_list() {
                let event = db
                    .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                    .map_err(db_error)?;
                let role = event_ref.get_role();
                if event.r#type.is_marriage() && (role.is_family() || role.is_primary()) {
                    marriage_date = Some(event.get_date_object().clone());
                } else if event.r#type.is_divorce() && (role.is_family() || role.is_primary()) {
                    divorce_date = Some(event.get_date_object().clone());
                }
            }

            if let Some(marriage_date) = marriage_date.as_ref().filter(|d| d.is_valid()) {
                put(
                    &mut lists,
                    Some("person_youngestmarried"),
                    Some("person_oldestmarried"),
                    entry(span(marriage_date, &birth_date)),
                    top_size,
                );
            }

            if let Some(divorce_date) = divorce_date.as_ref().filter(|d| d.is_valid()) {
                put(
                    &mut lists,
                    Some("person_youngestdivorced"),
                    Some("person_oldestdivorced"),
                    entry(span(divorce_date, &birth_date)),
                    top_size,
                );
            }

            for child_ref in family.get_child_ref_list() {
                let relation = if person.get_gender() == Person::MALE {
                    child_ref.get_father_relation()
                } else if person.get_gender() == Person::FEMALE {
                    child_ref.get_mother_relation()
                } else {
                    continue;
                };
                if relation.value() != ChildRefType::BIRTH {
                    continue;
                }

                let child = db
                    .get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))
                    .map_err(db_error)?;

                // FIXME this should check for a "fallback" birth also/instead
                let Some(child_birth_ref) = child.get_birth_ref() else {
                    continue;
                };

                let child_birth_date = date_of(db, child_birth_ref.r#ref.as_deref())?;

                if !good_date(Some(&child_birth_date)) {
                    continue;
                }

                if person.get_gender() == Person::MALE {
                    put(
                        &mut lists,
                        Some("person_youngestfather"),
                        Some("person_oldestfather"),
                        entry(span(&child_birth_date, &birth_date)),
                        top_size,
                    );
                } else if person.get_gender() == Person::FEMALE {
                    put(
                        &mut lists,
                        Some("person_youngestmother"),
                        Some("person_oldestmother"),
                        entry(span(&child_birth_date, &birth_date)),
                        top_size,
                    );
                }
            }
        }
    }

    for person_handle in &person_handle_list {
        // this "person loop" doesn't care about a person's birth or death
        let Some(person) = optional(db.get_person_from_handle(person_handle))? else {
            continue;
        };

        let name = styled(&person)?;
        let entry = |count: usize| {
            (
                RecordValue::Number(count as i64),
                &name,
                HandleType::Person,
                person_handle,
            )
        };

        let person_child_list = get_birth_children(db, &person)?;
        if person.get_gender() == Person::MALE {
            put(
                &mut lists,
                None,
                Some("person_mostkidsfather"),
                entry(person_child_list.len()),
                top_size,
            );
        } else if person.get_gender() == Person::FEMALE {
            put(
                &mut lists,
                None,
                Some("person_mostkidsmother"),
                entry(person_child_list.len()),
                top_size,
            );
        }

        let mut person_grandchild_list = Vec::new();
        for child in &person_child_list {
            person_grandchild_list.extend(get_birth_children(db, child)?);
        }
        if person.get_gender() == Person::MALE {
            put(
                &mut lists,
                None,
                Some("person_mostgrandkidsfather"),
                entry(person_grandchild_list.len()),
                top_size,
            );
        } else if person.get_gender() == Person::FEMALE {
            put(
                &mut lists,
                None,
                Some("person_mostgrandkidsmother"),
                entry(person_grandchild_list.len()),
                top_size,
            );
        }
    }

    // Family records
    let families: Vec<_> = db.iter_families().collect();
    for family in families {
        let mut family = family.map_err(db_error)?;
        if living_mode != LivingProxyDb::MODE_INCLUDE_ALL {
            // FIXME no iter_families method in LivingProxyDb so do it this way
            family = db
                .get_family_from_handle(family.handle.as_deref().unwrap_or(""))
                .map_err(db_error)?;
        }
        let family_handle = family.handle.clone().unwrap_or_default();

        let Some(father_handle) = family.get_father_handle().filter(|h| !h.is_empty()) else {
            continue;
        };
        let Some(mother_handle) = family.get_mother_handle().filter(|h| !h.is_empty()) else {
            continue;
        };

        // Test if either father or mother are in filter
        if let Some(filter) = filter {
            let parents = [father_handle.clone(), mother_handle.clone()];
            let matches = filter
                .apply(db, Some(&parents), false)
                .map_err(|err| match err {
                    // Gramps' filter reads a parent a proxy hides as `None` and fails on its handle.
                    saga_calc::filters::Error::Db(DbError::Handle(_)) => {
                        db_error("'NoneType' object has no attribute 'handle'")
                    }
                    err => db_error(err),
                })?;
            if matches.is_empty() {
                continue;
            }
        }

        let Some(father) = optional(db.get_person_from_handle(father_handle))? else {
            continue;
        };
        let unfil_father = get_unfiltered_person_from_handle(father_handle)?;
        let Some(mother) = optional(db.get_person_from_handle(mother_handle))? else {
            continue;
        };
        let unfil_mother = get_unfiltered_person_from_handle(mother_handle)?;

        let father_name = styled(&father)?;
        let mother_name = styled(&mother)?;

        let name = StyledText::new(trans_text.sgettext("%(father)s and %(mother)s", ""), vec![]);
        let name = name
            .replace("%(father)s", &father_name, -1)
            .map_err(db_error)?;
        let name = name
            .replace("%(mother)s", &mother_name, -1)
            .map_err(db_error)?;
        let entry = |value: RecordValue| (value, &name, HandleType::Family, &family_handle);

        if living_mode == LivingProxyDb::MODE_INCLUDE_ALL
            || (!is_alive(unfil_father.as_ref())? && !is_alive(unfil_mother.as_ref())?)
        {
            put(
                &mut lists,
                None,
                Some("family_mostchildren"),
                entry(RecordValue::Number(family.get_child_ref_list().len() as i64)),
                top_size,
            );
        }

        let father_birth_date = match father.get_birth_ref() {
            Some(r) => Some(date_of(db, r.r#ref.as_deref())?),
            None => None,
        };
        let mother_birth_date = match mother.get_birth_ref() {
            Some(r) => Some(date_of(db, r.r#ref.as_deref())?),
            None => None,
        };

        if let (Some(fbd), Some(mbd)) = (&father_birth_date, &mother_birth_date)
            && fbd.is_valid()
            && mbd.is_valid()
        {
            if fbd.match_date(mbd, Comparison::StrictlyGt) {
                put(
                    &mut lists,
                    Some("family_smallestagediff"),
                    Some("family_biggestagediff"),
                    entry(span(fbd, mbd)),
                    top_size,
                );
            } else if mbd.match_date(fbd, Comparison::StrictlyGt) {
                put(
                    &mut lists,
                    Some("family_smallestagediff"),
                    Some("family_biggestagediff"),
                    entry(span(mbd, fbd)),
                    top_size,
                );
            }
        }

        let mut marriage_date = None;
        let mut divorce = false;
        let mut divorce_date = None;
        for event_ref in family.get_event_ref_list() {
            let event = db
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(db_error)?;
            let role = event_ref.get_role();
            if event.r#type.is_marriage() && (role.is_family() || role.is_primary()) {
                marriage_date = Some(event.get_date_object().clone());
            }
            if event.r#type.is_divorce() && (role.is_family() || role.is_primary()) {
                divorce = true;
                divorce_date = Some(event.get_date_object().clone());
            }
        }

        let father_death_date = find_death_date(db, &father)?;
        let mother_death_date = find_death_date(db, &mother)?;

        let Some(marriage_date) = marriage_date.filter(Date::is_valid) else {
            // Not married or marriage date unknown
            continue;
        };

        if divorce && !good_date(divorce_date.as_ref()) {
            // Divorced but date unknown or inexact
            continue;
        }

        if !is_alive(unfil_father.as_ref())? && !good_date(father_death_date.as_ref()) {
            // Father died but death date unknown or inexact
            continue;
        }

        if !is_alive(unfil_mother.as_ref())? && !good_date(mother_death_date.as_ref()) {
            // Mother died but death date unknown or inexact
            continue;
        }

        if divorce_date.is_none() && father_death_date.is_none() && mother_death_date.is_none() {
            // Still married and alive
            if is_alive(unfil_father.as_ref())? && is_alive(unfil_mother.as_ref())? {
                put(
                    &mut lists,
                    Some("family_youngestmarried"),
                    Some("family_oldestmarried"),
                    entry(span(&today_date, &marriage_date)),
                    top_size,
                );
            }
        } else if good_date(divorce_date.as_ref())
            || good_date(father_death_date.as_ref())
            || good_date(mother_death_date.as_ref())
        {
            // `min(a, b)`: `b` when `b < a` (`Date.__lt__`, a match), else `a`.
            let min = |a: &Date, b: &Date| {
                if b.match_date(a, Comparison::Lt) {
                    b.clone()
                } else {
                    a.clone()
                }
            };
            let father_good = father_death_date.as_ref().filter(|d| d.is_valid());
            let mother_good = mother_death_date.as_ref().filter(|d| d.is_valid());
            let mut end = match (father_good, mother_good) {
                (Some(f), Some(m)) => Some(min(f, m)),
                (Some(f), None) => Some(f.clone()),
                (None, Some(m)) => Some(m.clone()),
                (None, None) => None,
            };
            if let Some(divorce_date) = divorce_date.as_ref().filter(|d| d.is_valid()) {
                end = Some(match &end {
                    Some(end) => min(end, divorce_date),
                    None => divorce_date.clone(),
                });
            }
            let end = end.expect("one of the dates is good");
            let duration = span(&end, &marriage_date);

            put(
                &mut lists,
                Some("family_shortest"),
                Some("family_longest"),
                entry(duration),
                top_size,
            );
        }
    }

    Ok(RECORDS
        .iter()
        .zip(lists)
        .map(|((text, varname, _default), top)| Records {
            text: trans_text.sgettext(text, ""),
            varname,
            top,
        })
        .collect())
}

/// `tuple < tuple` of Gramps' records: the sort value, the value (`int` of a span), the name (`StyledText.__eq__` then `__lt__`), the handle's type, the handle.
fn tuple_lt(a: &Record, b: &Record) -> bool {
    if a.sort != b.sort {
        return a.sort < b.sort;
    }
    if a.value.as_int() != b.value.as_int() {
        return a.value.as_int() < b.value.as_int();
    }
    // `StyledText.__eq__` compares the strings and the tags; tags are equal only as the same objects, which only happens for one person or one family (the same handle), so tagged names count as different, and `__lt__` compares their strings only.
    if a.text.get_string() != b.text.get_string()
        || !a.text.get_tags().is_empty()
        || !b.text.get_tags().is_empty()
    {
        return a.text.get_string() < b.text.get_string();
    }
    if a.handle_type != b.handle_type {
        return a.handle_type.as_str() < b.handle_type.as_str();
    }
    a.handle < b.handle
}

/// `_record(lowest, highest, value, text, handle_type, handle, top_size)`: add the entry to the lowest and highest values, sorted, keeping `top_size` entries and every entry equal to the last one.
pub fn record(
    lowest: Option<&mut Vec<Record>>,
    highest: Option<&mut Vec<Record>>,
    value: RecordValue,
    text: StyledText,
    handle_type: HandleType,
    handle: &Handle,
    top_size: i64,
) {
    if value.as_int() < 0 {
        // ignore erroneous data (since the data-verification tool already finds it)
        return;
    }

    let (low_value, high_value) = match &value {
        RecordValue::Span(span) => (span.minmax.0, span.minmax.1),
        RecordValue::Number(n) => (*n, *n),
    };
    // `range(top_size, len)`, whose first `i - 1` is `-1`, the last entry, for a size of 0.
    let start = |len: usize| -> usize { top_size.clamp(0, len as i64) as usize };

    if let Some(lowest) = lowest {
        lowest.push(Record {
            sort: high_value,
            value: value.clone(),
            text: text.clone(),
            handle_type,
            handle: handle.clone(),
        });
        lowest.sort_by_key(|a| a.sort);
        for i in start(lowest.len())..lowest.len() {
            let prev = if i == 0 { lowest.len() - 1 } else { i - 1 };
            if lowest[prev].sort < lowest[i].sort {
                lowest.truncate(i);
                break;
            }
        }
    }

    if let Some(highest) = highest {
        highest.push(Record {
            sort: low_value,
            value,
            text,
            handle_type,
            handle: handle.clone(),
        });
        // `sort(reverse=True)`: stable, the equal entries in their order.
        highest.sort_by(|a, b| {
            if tuple_lt(b, a) {
                Ordering::Less
            } else if tuple_lt(a, b) {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        for i in start(highest.len())..highest.len() {
            let prev = if i == 0 { highest.len() - 1 } else { i - 1 };
            if highest[prev].sort > highest[i].sort {
                highest.truncate(i);
                break;
            }
        }
    }
}

/// `get_birth_children(db, person)`: the birth children of a person, each once.
pub fn get_birth_children(db: &dyn ReadDb, person: &Person) -> Result<Vec<Person>, ReportError> {
    let mut person_child_list: Vec<Person> = Vec::new();
    for family_handle in person.get_family_handle_list() {
        let family = db.get_family_from_handle(family_handle).map_err(db_error)?;
        for child_ref in family.get_child_ref_list() {
            let relation = if person.get_gender() == Person::MALE {
                child_ref.get_father_relation()
            } else if person.get_gender() == Person::FEMALE {
                child_ref.get_mother_relation()
            } else {
                continue; // no records are kept for unknown-sex parents
            };
            if relation.value() != ChildRefType::BIRTH {
                continue; // only count birth children
            }
            let child = db
                .get_person_from_handle(child_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(db_error)?;
            // `Person.__eq__` compares the handles.
            if !person_child_list.iter().any(|c| c.handle == child.handle) {
                person_child_list.push(child);
            }
        }
    }
    Ok(person_child_list)
}

/// `_get_styled(name, callname, trans_text, name_format)`: the name in the name format, the call name replacing the first names, underlined in them or added to them as `callname` says.
pub fn get_styled(
    name: &Name,
    callname: i64,
    trans_text: &dyn Translation,
    name_format: Option<i64>,
) -> Result<StyledText, ReportError> {
    // Make a copy of the name object so we don't mess around with the real data.
    let mut n = name.clone();

    if !n.call.is_empty() {
        if callname == CALLNAME_REPLACE {
            // Replace first name with call name.
            n.first_name = n.call.clone();
        } else if callname == CALLNAME_UNDERLINE_ADD && !n.first_name.contains(&n.call) {
            // Add call name to first name.
            // Translators: used in French+Russian, ignore otherwise
            n.first_name = trans_text
                .sgettext("\"%(callname)s\" (%(firstname)s)", "")
                .replace("%(callname)s", &n.call)
                .replace("%(firstname)s", &name.first_name);
        }
    }

    let text = {
        let mut displayer = saga_calc::display_name::displayer();
        let real_format = displayer.get_default_format();
        if let Some(name_format) = name_format {
            displayer.set_default_format(name_format);
        }
        let text = displayer.display_name(Some(&n));
        displayer.set_default_format(real_format);
        text.map_err(db_error)?
    };
    let mut tags = Vec::new();

    // "name" in next line is on purpose: only underline the call name if it was a part of the *original* first name
    if !n.call.is_empty() && callname == CALLNAME_UNDERLINE_ADD && name.first_name.contains(&n.call)
    {
        // Underline call name; `str.find` counts characters, -1 when not found.
        let callpos = text
            .find(&n.call)
            .map_or(-1, |byte| text[..byte].chars().count() as i64);
        let len = n.call.chars().count() as i64;
        tags.push(StyledTextTag::new(
            StyledTextTagType::from_value(StyledTextTagType::UNDERLINE),
            Some(StyleValue::Bool(true)),
            vec![(callpos, callpos + len)],
        ));
    }

    Ok(StyledText::new(text, tags))
}

/// `_get_styled_primary_name(person, callname, trans_text, name_format)`: [`get_styled`] of the person's primary name.
pub fn get_styled_primary_name(
    person: &Person,
    callname: i64,
    trans_text: &dyn Translation,
    name_format: Option<i64>,
) -> Result<StyledText, ReportError> {
    get_styled(person.get_primary_name(), callname, trans_text, name_format)
}

#[cfg(test)]
mod tests {
    use super::*;
    use saga_model::surname::Surname;
    use saga_model::surnamebase::SurnameBase;

    fn name(first: &str, call: &str) -> Name {
        let mut n = Name::default();
        n.set_first_name(first);
        n.set_call_name(call);
        let mut s = Surname::new();
        s.set_surname("Garner");
        n.add_surname(s);
        n
    }

    fn styled(first: &str, call: &str, callname: i64) -> (String, Vec<(i64, i64)>) {
        let st = get_styled(
            &name(first, call),
            callname,
            saga_i18n::glocale().as_ref(),
            None,
        )
        .unwrap();
        let ranges = st
            .get_tags()
            .iter()
            .flat_map(|t| {
                assert_eq!(t.name.value(), StyledTextTagType::UNDERLINE);
                assert_eq!(t.value, Some(StyleValue::Bool(true)));
                t.ranges.clone()
            })
            .collect();
        (st.get_string().to_owned(), ranges)
    }

    /// What `_get_styled` of Gramps 6.0.8 gives for these names (checked with Gramps, LNFN format).
    #[test]
    fn call_names_are_replaced_underlined_or_added() {
        assert_eq!(
            styled("Lewis Anderson", "Andy", CALLNAME_UNDERLINE_ADD),
            ("Garner, \"Andy\" (Lewis Anderson)".to_owned(), vec![])
        );
        assert_eq!(
            styled("Lewis Anderson", "Anderson", CALLNAME_UNDERLINE_ADD),
            ("Garner, Lewis Anderson".to_owned(), vec![(14, 22)])
        );
        assert_eq!(
            styled("Lewis Anderson", "Anderson", CALLNAME_REPLACE),
            ("Garner, Anderson".to_owned(), vec![])
        );
        assert_eq!(
            styled("Lewis Anderson", "Anderson", CALLNAME_DONTUSE),
            ("Garner, Lewis Anderson".to_owned(), vec![])
        );
        // The position counts characters.
        assert_eq!(
            styled("Élise Zoé", "Zoé", CALLNAME_UNDERLINE_ADD),
            ("Garner, Élise Zoé".to_owned(), vec![(14, 17)])
        );
    }

    fn entry(value: i64, handle: &str) -> (RecordValue, StyledText, Handle) {
        (
            RecordValue::Number(value),
            StyledText::new(handle, vec![]),
            handle.to_owned(),
        )
    }

    /// `_record` keeps `top_size` entries and every entry equal to the last one; the lowest values keep their order, the highest are sorted on the whole tuple.
    #[test]
    fn records_keep_the_ties_of_the_last_rank() {
        let mut lowest = Vec::new();
        let mut highest = Vec::new();
        for (value, handle) in [(3, "c"), (1, "b"), (2, "a"), (1, "a"), (3, "a"), (-1, "z")] {
            let (value, text, handle) = entry(value, handle);
            record(
                Some(&mut lowest),
                Some(&mut highest),
                value,
                text,
                HandleType::Person,
                &handle,
                1,
            );
        }
        let handles = |list: &[Record]| -> Vec<(i64, String)> {
            list.iter().map(|r| (r.sort, r.handle.clone())).collect()
        };
        assert_eq!(handles(&lowest), [(1, "b".into()), (1, "a".into())]);
        assert_eq!(handles(&highest), [(3, "c".into()), (3, "a".into())]);
    }
}
