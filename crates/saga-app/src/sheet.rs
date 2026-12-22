//! The person sheet of the D1 mockup, as data: what the sheet shows of a person, read from the tree, without GPUI.
//!
//! It gathers what Gramps' person editor (gramps/gui/editors/editperson.py) shows in its tabs and its relationship view (gramps/plugins/view/relview.py) shows of the families, on one page: the names, the vital events, every event with its date, place, description, role, other participants and citations, the associations, the media, the notes; and on the side, the parents with the siblings, then each union with its spouse and children, in Gramps' family order. The Sosa number and the relationship to the home person, and the civil status completeness, are Saga's additions (`port/notes.md`, M7).

use std::collections::{HashSet, VecDeque};

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_calc::display_place;
use saga_calc::relationship::get_relationship_calculator;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};
use saga_model::baseobj::Handle;
use saga_model::datebase::{DateBase, get_date};
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;

use crate::i18n::tr;

/// A person as the sheet links to them: name, years and gender.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonCard {
    pub handle: Handle,
    pub name: String,
    pub years: String,
    pub gender: i64,
}

/// A citation of an event: the source title and page, and Gramps' confidence level (0, very low, to 4, very high).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationLine {
    pub text: String,
    pub confidence: i64,
    /// The web links of its notes (their `LINK` tags), which open the record (a Saga addition, for the links "Normalise sources from web links" puts there).
    pub links: Vec<String>,
}

/// An event of the person or of one of their families.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventLine {
    pub handle: Handle,
    pub type_name: String,
    pub date: String,
    /// The date in words, for the civil status (`crate::date_input::written`); empty without a date.
    pub date_words: String,
    /// For a date in another calendar than the Gregorian one: that calendar, and the Gregorian date it is, in words.
    pub gregorian: Option<(String, String)>,
    pub sort_value: i64,
    pub place: String,
    pub description: String,
    /// The person's role, when it is not the primary one (or the family one for a family event).
    pub role: Option<String>,
    /// The other people the event names, with their role.
    pub participants: Vec<(PersonCard, String)>,
    pub citations: Vec<CitationLine>,
}

/// How well the vital events are sourced: the dots of the list and the civil status badge of the sheet (Saga's addition).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sourcing {
    /// Every vital event the tree holds has a citation.
    Complete,
    /// Some have one.
    Partial,
    /// None has one, or there is no vital event.
    None,
}

/// A vital event: birth, baptism or christening, death, burial or cremation, with the fallbacks of gramps/gen/utils/db.py for birth and death.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VitalLine {
    pub kind: String,
    pub event: EventLine,
    /// The icon of the kind (`crate::assets`): birth, baptism, death or burial.
    pub icon: &'static str,
    /// For the death, the age at death (`get_age` of gramps/gen/utils/db.py), in years.
    pub age: Option<String>,
}

/// A name of the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameLine {
    pub type_name: String,
    pub name: String,
    pub primary: bool,
    /// The name's date, as the date displayer writes it; empty without one.
    pub date: String,
    /// Where the name appears: the text of its first citation; empty without one.
    pub source: String,
}

/// An association (`PersonRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Association {
    /// Its index in the person's list, for the association form.
    pub index: usize,
    pub relation: String,
    pub person: PersonCard,
}

/// A media object of the person or family, with the region of the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaLine {
    pub handle: Handle,
    pub title: String,
    pub path: String,
    pub mime: String,
    pub rect: Option<saga_model::mediaref::Rect>,
}

/// A family where the person is a child: the parents, their marriage and the siblings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParentFamily {
    pub handle: Handle,
    pub father: Option<PersonCard>,
    pub mother: Option<PersonCard>,
    pub marriage: String,
    pub siblings: Vec<PersonCard>,
}

/// A family where the person is a parent: the spouse, the relationship type, the marriage and the children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Union {
    pub handle: Handle,
    pub spouse: Option<PersonCard>,
    pub relationship: String,
    pub marriage: String,
    pub children: Vec<PersonCard>,
}

/// The spouse of a marriage, as D1 sums them up in the civil status: their occupation, their parents, their death.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpouseSummary {
    pub card: PersonCard,
    /// The description of their first occupation event.
    pub occupation: Option<String>,
    pub father: Option<PersonCard>,
    pub mother: Option<PersonCard>,
    /// Their death (or its fallback): date and place, when known.
    pub death: Option<String>,
}

/// A marriage of the person, or the family event standing for it (`get_marriage_or_fallback`), in the civil status (a Saga addition, after D1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarriageLine {
    pub family: Handle,
    pub event: EventLine,
    pub spouse: Option<SpouseSummary>,
}

/// The Sosa number of the person among the ancestors of the home person, and that person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sosa {
    pub number: u128,
    pub of: PersonCard,
}

/// The person sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonSheet {
    pub card: PersonCard,
    pub gramps_id: String,
    pub given: String,
    pub surname: String,
    pub gender_name: String,
    pub sosa: Option<Sosa>,
    /// The relationship to the home person, as `get_one_relationship` words it.
    pub relationship: Option<(String, PersonCard)>,
    pub names: Vec<NameLine>,
    pub vitals: Vec<VitalLine>,
    pub sourcing: Sourcing,
    pub events: Vec<EventLine>,
    pub associations: Vec<Association>,
    pub media: Vec<MediaLine>,
    pub notes: Vec<String>,
    pub parents: Vec<ParentFamily>,
    pub unions: Vec<Union>,
    /// The marriages, in the order of the person's families.
    pub marriages: Vec<MarriageLine>,
    /// The places of the person's events and of the person's families' events that have coordinates: the sheet's map.
    pub places: Vec<crate::place_map::MapPlace>,
}

/// The years of a person, "1842–1911", "1842–?" or "?–1911", from their birth and death or the events standing for them; empty when neither is known.
pub fn years(db: &dyn ReadDb, person: &Person) -> String {
    let year = |event: Option<Event>| {
        event
            .map(|event| event.get_date_object().get_year())
            .filter(|year| *year != 0)
    };
    let birth = year(
        get_birth_or_fallback(db, person, None)
            .ok()
            .flatten()
            .map(|found| found.event),
    );
    let death = year(
        get_death_or_fallback(db, person, None)
            .ok()
            .flatten()
            .map(|found| found.event),
    );
    match (birth, death) {
        (None, None) => String::new(),
        (Some(b), None) => format!("{b}–?"),
        (None, Some(d)) => format!("?–{d}"),
        (Some(b), Some(d)) => format!("{b}–{d}"),
    }
}

/// The card of a person.
pub fn card(db: &dyn ReadDb, person: &Person) -> PersonCard {
    PersonCard {
        handle: person.handle.clone().unwrap_or_default(),
        name: display_name::displayer()
            .display(person)
            .unwrap_or_default(),
        years: years(db, person),
        gender: person.get_gender(),
    }
}

pub(crate) fn card_of(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<PersonCard> {
    let handle = handle.filter(|h| !h.is_empty())?;
    db.get_person_from_handle(handle)
        .ok()
        .map(|person| card(db, &person))
}

/// The place of an event, as the place displayer gives it at the event's date.
pub(crate) fn place_of(db: &dyn ReadDb, event: &Event) -> String {
    display_place::displayer()
        .display_event(db, Some(event), -1)
        .unwrap_or_default()
}

pub(crate) fn citations(db: &dyn ReadDb, handles: &[Handle]) -> Vec<CitationLine> {
    handles
        .iter()
        .filter_map(|handle| db.get_citation_from_handle(handle).ok())
        .map(|citation| {
            let source = citation
                .get_reference_handle()
                .and_then(|h| db.get_source_from_handle(h).ok())
                .map(|source| source.get_title().clone())
                .unwrap_or_default();
            let page = citation.get_page();
            let text = match (source.is_empty(), page.is_empty()) {
                (false, false) => format!("{source}, {page}"),
                (false, true) => source,
                (true, _) => page.clone(),
            };
            let links = citation
                .note_list
                .iter()
                .filter_map(|h| db.get_note_from_handle(h).ok())
                .flat_map(|note| note_links(&note))
                .collect();
            CitationLine {
                text,
                confidence: citation.get_confidence_level(),
                links,
            }
        })
        .collect()
}

/// The web addresses a note's `LINK` tags point to: their value, or else the text they cover.
pub fn note_links(note: &saga_model::note::Note) -> Vec<String> {
    use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
    let chars: Vec<char> = note.text.string.chars().collect();
    let mut links = Vec::new();
    for tag in &note.text.tags {
        if tag.name.value() != StyledTextTagType::LINK {
            continue;
        }
        for &(start, end) in &tag.ranges {
            let link = match &tag.value {
                Some(StyleValue::Str(value)) if !value.is_empty() => value.clone(),
                _ => chars
                    .get(start.max(0) as usize..(end.max(0) as usize).min(chars.len()))
                    .map(|c| c.iter().collect())
                    .unwrap_or_default(),
            };
            if (link.starts_with("http://") || link.starts_with("https://"))
                && !links.contains(&link)
            {
                links.push(link);
            }
        }
    }
    links
}

/// An event as the sheet shows it, for `person` with `role`.
/// What the civil status says of a spouse.
fn spouse_summary(db: &dyn ReadDb, spouse: &Person) -> SpouseSummary {
    use saga_model::eventtype::EventType;
    let occupation = spouse
        .get_event_ref_list()
        .iter()
        .filter(|r| r.get_role().is_primary())
        .filter_map(|r| r.r#ref.as_ref())
        .filter_map(|h| db.get_event_from_handle(h).ok())
        .find(|event| event.get_type().value() == EventType::OCCUPATION)
        .map(|event| event.get_description().to_owned())
        .filter(|d| !d.is_empty());
    let parents = spouse
        .get_parent_family_handle_list()
        .first()
        .and_then(|h| db.get_family_from_handle(h).ok());
    let death = get_death_or_fallback(db, spouse, None)
        .ok()
        .flatten()
        .map(|found| {
            [get_date(&found.event), place_of(db, &found.event)]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|s| !s.is_empty());
    SpouseSummary {
        card: card(db, spouse),
        occupation,
        father: parents
            .as_ref()
            .and_then(|f| card_of(db, f.get_father_handle())),
        mother: parents
            .as_ref()
            .and_then(|f| card_of(db, f.get_mother_handle())),
        death,
    }
}

pub(crate) fn event_line(
    db: &dyn ReadDb,
    event: &Event,
    person_handle: &str,
    role: Option<String>,
) -> EventLine {
    let handle = event.handle.clone().unwrap_or_default();
    let mut participants = Vec::new();
    for (class, other) in db.find_backlink_handles(&handle, Some(&["Person"])) {
        if class != "Person" || other == person_handle {
            continue;
        }
        let Ok(other_person) = db.get_person_from_handle(&other) else {
            continue;
        };
        for event_ref in other_person.get_event_ref_list() {
            if event_ref.r#ref.as_deref() == Some(handle.as_str()) {
                participants.push((card(db, &other_person), event_ref.get_role().to_string()));
            }
        }
    }
    EventLine {
        handle,
        type_name: event.get_type().to_string(),
        date: get_date(event),
        date_words: if event.get_date_object().is_empty() {
            String::new()
        } else {
            crate::date_input::written(event.get_date_object())
        },
        gregorian: crate::date_input::gregorian(event.get_date_object()),
        sort_value: event.get_date_object().get_sort_value(),
        place: place_of(db, event),
        description: event.get_description().to_owned(),
        role,
        participants,
        citations: citations(db, &event.citation_list),
    }
}

pub(crate) fn marriage_text(db: &dyn ReadDb, family: &Family) -> String {
    let Some(found) = get_marriage_or_fallback(db, family, None).ok().flatten() else {
        return String::new();
    };
    let date = get_date(&found.event);
    let place = place_of(db, &found.event);
    match (date.is_empty(), place.is_empty()) {
        (true, true) => String::new(),
        (false, true) => date,
        (true, false) => place,
        (false, false) => format!("{date}, {place}"),
    }
}

fn children(db: &dyn ReadDb, family: &Family, except: Option<&str>) -> Vec<PersonCard> {
    family
        .get_child_ref_list()
        .iter()
        .filter_map(|child| child.r#ref.as_ref())
        .filter(|handle| Some(handle.as_str()) != except)
        .filter_map(|handle| card_of(db, Some(handle)))
        .collect()
}

/// The Sosa number of `target` among the ancestors of `home` (1 for `home`, 2n for the father and 2n + 1 for the mother of n, through the main parents' family), the smallest when it occurs several times; `None` when `target` is not an ancestor, or beyond 120 generations.
pub fn sosa_number(db: &dyn ReadDb, home: &Person, target: &str) -> Option<u128> {
    let mut queue = VecDeque::from([(home.clone(), 1u128)]);
    let mut seen = HashSet::new();
    while let Some((person, number)) = queue.pop_front() {
        let handle = person.handle.clone().unwrap_or_default();
        if handle == target {
            return Some(number);
        }
        if !seen.insert((handle, number)) || number >= 1u128 << 120 {
            continue;
        }
        let Some(family) = person
            .get_main_parents_family_handle()
            .and_then(|h| db.get_family_from_handle(h).ok())
        else {
            continue;
        };
        for (parent, n) in [
            (family.get_father_handle(), number * 2),
            (family.get_mother_handle(), number * 2 + 1),
        ] {
            if let Some(parent) = parent.and_then(|h| db.get_person_from_handle(h).ok()) {
                queue.push_back((parent, n));
            }
        }
    }
    None
}

/// The civil status sourcing of a list of vital events.
pub fn sourcing_of<'a>(vitals: impl IntoIterator<Item = &'a EventLine>) -> Sourcing {
    let (mut cited, mut total) = (0, 0);
    for event in vitals {
        total += 1;
        if !event.citations.is_empty() {
            cited += 1;
        }
    }
    match (cited, total) {
        (0, _) => Sourcing::None,
        (c, t) if c == t => Sourcing::Complete,
        _ => Sourcing::Partial,
    }
}

/// The vital events of a person, with their kind: birth (or its fallback), baptism or christening, death (or its fallback), burial or cremation.
pub fn vital_events(db: &dyn ReadDb, person: &Person) -> Vec<(String, Event)> {
    use saga_model::eventtype::EventType;
    let mut found: Vec<(String, Event)> = Vec::new();
    let mut push = |kind: String, event: Event| {
        if !found.iter().any(|(_, e)| e.handle == event.handle) {
            found.push((kind, event));
        }
    };
    let primary_of = |types: &[i32]| -> Option<Event> {
        person
            .get_event_ref_list()
            .iter()
            .filter(|r| r.get_role().is_primary())
            .filter_map(|r| r.r#ref.as_ref())
            .filter_map(|h| db.get_event_from_handle(h).ok())
            .find(|event| types.iter().any(|t| event.get_type().value() == *t))
    };
    if let Some(birth) = get_birth_or_fallback(db, person, None).ok().flatten() {
        push(tr("Birth"), birth.event);
    }
    if let Some(event) = primary_of(&[EventType::BAPTISM, EventType::CHRISTEN]) {
        push(tr("Baptism"), event);
    }
    if let Some(death) = get_death_or_fallback(db, person, None).ok().flatten() {
        push(tr("Death"), death.event);
    }
    if let Some(event) = primary_of(&[EventType::BURIAL, EventType::CREMATION]) {
        push(tr("Burial"), event);
    }
    found
}

/// What the person list shows of a person besides the name: the years and the civil status sourcing. Computed for the visible rows only.
pub fn list_extras(db: &dyn ReadDb, handle: &str) -> (String, Sourcing) {
    let Ok(person) = db.get_person_from_handle(handle) else {
        return (String::new(), Sourcing::None);
    };
    let vitals = vital_events(db, &person);
    let total = vitals.len();
    let cited = vitals
        .iter()
        .filter(|(_, e)| !e.citation_list.is_empty())
        .count();
    let sourcing = match cited {
        0 => Sourcing::None,
        c if c == total => Sourcing::Complete,
        _ => Sourcing::Partial,
    };
    (years(db, &person), sourcing)
}

fn vitals(db: &dyn ReadDb, person: &Person, handle: &str) -> Vec<VitalLine> {
    let age = saga_calc::utils_db::get_age(db, person, true)
        .ok()
        .flatten()
        .filter(|(years, _, _)| *years > 0)
        .map(|(years, _, _)| {
            if years == 1 {
                tr("aged 1 year")
            } else {
                tr("aged %d years").replace("%d", &years.to_string())
            }
        });
    vital_events(db, person)
        .into_iter()
        .map(|(kind, event)| {
            let icon = if kind == tr("Birth") {
                "birth"
            } else if kind == tr("Baptism") {
                "baptism"
            } else if kind == tr("Death") {
                "death"
            } else {
                "burial"
            };
            VitalLine {
                age: (icon == "death").then(|| age.clone()).flatten(),
                icon,
                kind,
                event: event_line(db, &event, handle, None),
            }
        })
        .collect()
}

impl PersonSheet {
    /// The sheet of the person `handle`.
    pub fn build(db: &dyn ReadDb, handle: &str) -> Option<Self> {
        let person = db.get_person_from_handle(handle).ok()?;
        let displayer = display_name::displayer();
        let primary = person.get_primary_name();
        let given = primary.get_first_name().to_owned();
        let surname = displayer.primary_surname(primary);
        drop(displayer);
        let card = card(db, &person);

        let home = db
            .get_default_handle()
            .filter(|h| !h.is_empty())
            .and_then(|h| db.get_person_from_handle(&h).ok());
        let sosa = home.as_ref().and_then(|home| {
            sosa_number(db, home, handle).map(|number| Sosa {
                number,
                of: self::card(db, home),
            })
        });
        let relationship = home.as_ref().and_then(|home| {
            if home.handle.as_deref() == Some(handle) {
                return None;
            }
            let mut calculator = get_relationship_calculator(false, None);
            let (text, _, _) = calculator
                .get_one_relationship(db, Some(home), &person, None)
                .ok()?;
            (!text.is_empty()).then(|| (text, self::card(db, home)))
        });

        let names = std::iter::once((primary, true))
            .chain(person.get_alternate_names().iter().map(|n| (n, false)))
            .map(|(name, primary)| NameLine {
                type_name: name.get_type().to_string(),
                name: display_name::displayer()
                    .display_name(Some(name))
                    .unwrap_or_default(),
                primary,
                date: if name.date.is_empty() {
                    String::new()
                } else {
                    saga_date::datehandler::display(&name.date)
                },
                source: citations(db, &name.citation_list)
                    .into_iter()
                    .next()
                    .map(|c| c.text)
                    .unwrap_or_default(),
            })
            .collect();

        let vitals = vitals(db, &person, handle);
        let sourcing = sourcing_of(vitals.iter().map(|v| &v.event));

        let mut events: Vec<EventLine> = person
            .get_event_ref_list()
            .iter()
            .filter_map(|event_ref| {
                let event = db.get_event_from_handle(event_ref.r#ref.as_deref()?).ok()?;
                let role = event_ref.get_role();
                let role = (!role.is_primary()).then(|| role.to_string());
                Some(event_line(db, &event, handle, role))
            })
            .collect();
        let families: Vec<Family> = person
            .get_family_handle_list()
            .iter()
            .filter_map(|h| db.get_family_from_handle(h).ok())
            .collect();
        for family in &families {
            for event_ref in family.get_event_ref_list() {
                if let Some(event) = event_ref
                    .r#ref
                    .as_deref()
                    .and_then(|h| db.get_event_from_handle(h).ok())
                {
                    events.push(event_line(db, &event, handle, None));
                }
            }
        }
        // Gramps' person editor lists the events in the order of the person's references; the sheet is a timeline, sorted by date, events without a date last, in that order otherwise.
        events.sort_by_key(|e| (e.sort_value == 0, e.sort_value));

        let associations = person
            .get_person_ref_list()
            .iter()
            .enumerate()
            .filter_map(|(index, person_ref)| {
                Some(Association {
                    index,
                    relation: person_ref.get_relation().to_owned(),
                    person: card_of(db, person_ref.r#ref.as_ref())?,
                })
            })
            .collect();
        let media = person
            .media_list
            .iter()
            .filter_map(|media_ref| crate::document::media_line(db, media_ref))
            .collect();
        let notes = person
            .note_list
            .iter()
            .filter_map(|h| db.get_note_from_handle(h).ok())
            .map(|note| note.get())
            .collect();

        let parents = person
            .get_parent_family_handle_list()
            .iter()
            .filter_map(|h| db.get_family_from_handle(h).ok())
            .map(|family| ParentFamily {
                handle: family.handle.clone().unwrap_or_default(),
                father: card_of(db, family.get_father_handle()),
                mother: card_of(db, family.get_mother_handle()),
                marriage: marriage_text(db, &family),
                siblings: children(db, &family, Some(handle)),
            })
            .collect();
        let marriages = families
            .iter()
            .filter_map(|family| {
                let found = get_marriage_or_fallback(db, family, None).ok().flatten()?;
                let spouse = if family.get_father_handle().map(String::as_str) == Some(handle) {
                    family.get_mother_handle()
                } else {
                    family.get_father_handle()
                };
                Some(MarriageLine {
                    family: family.handle.clone().unwrap_or_default(),
                    event: event_line(db, &found.event, handle, None),
                    spouse: spouse
                        .and_then(|h| db.get_person_from_handle(h).ok())
                        .map(|spouse| spouse_summary(db, &spouse)),
                })
            })
            .collect();
        let unions = families
            .iter()
            .map(|family| {
                let spouse = if family.get_father_handle().map(String::as_str) == Some(handle) {
                    family.get_mother_handle()
                } else {
                    family.get_father_handle()
                };
                Union {
                    handle: family.handle.clone().unwrap_or_default(),
                    spouse: card_of(db, spouse),
                    relationship: family.get_relationship().to_string(),
                    marriage: marriage_text(db, family),
                    children: children(db, family, None),
                }
            })
            .collect();

        Some(PersonSheet {
            gramps_id: person.gramps_id.clone().unwrap_or_default(),
            given,
            surname,
            gender_name: gender_name(person.get_gender()),
            card,
            sosa,
            relationship,
            names,
            vitals,
            sourcing,
            events,
            associations,
            media,
            notes,
            parents,
            unions,
            marriages,
            places: crate::place_map::person_places(db, &person),
        })
    }
}

/// The name of a gender, with Gramps' msgids.
pub fn gender_name(gender: i64) -> String {
    let msgid = match gender {
        Person::FEMALE => "female",
        Person::MALE => "male",
        3 => "other",
        _ => "unknown",
    };
    crate::i18n::gramps(msgid)
}
