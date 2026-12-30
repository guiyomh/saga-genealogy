//! What the other tree says of a person, line by line.

use saga_model::person::Gender;
use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;
use saga_date::date::{Date, Modifier};
use saga_model::baseobj::Handle;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use super::people::{People, alike, is_loose};
use super::places::{PlaceMatch, Places, text_of};
use super::{
    Category, Change, Doubt, EventPlan, Field, Link, Offer, Part, Relative, Row, Side, Surnames,
    Theirs, family_of, name_of,
};
use crate::dbread::ReadDb;
use crate::remotemedia::is_remote;
use crate::tool::geneanet::{addresses, name_key, names, years};
use crate::tool::normalizeplaces::key;

/// Whether a line says more of the person. A brother, a spouse or a child whom the user does not have is among the people to add: that alone says nothing of the person.
pub(super) fn is_more(row: &Row) -> bool {
    match row.offer {
        Offer::Take(_) => true,
        Offer::Person(_) => row.category == Category::Parents,
        _ => false,
    }
}

fn show(date: &Date) -> String {
    saga_date::datehandler::display(date)
}

/// The years between which a date is, wide when it is only about right.
fn span(date: &Date) -> (i64, i64) {
    let year = date.get_year();
    match date.get_modifier() {
        Modifier::Before | Modifier::To => (i64::MIN, year),
        Modifier::After | Modifier::From => (year, i64::MAX),
        Modifier::Range | Modifier::Span => (year, date.get_stop_year()),
        _ if is_loose(date) => (year - 5, year + 5),
        _ => (year, year),
    }
}

/// What a date of theirs adds to one of the user's; `None` for nothing.
fn compare_dates(mine: &Date, theirs: &Date) -> Option<Change> {
    if theirs.is_empty() {
        return None;
    }
    if mine.is_empty() {
        return Some(Change::Fill);
    }
    if show(mine) == show(theirs) {
        return None;
    }
    let text = |date: &Date| date.get_modifier() == Modifier::TextOnly;
    if text(mine) || text(theirs) {
        return Some(Change::Differ);
    }
    let (one, other) = (span(mine), span(theirs));
    let meet = one.0 <= other.1 && other.0 <= one.1;
    match (is_loose(mine), is_loose(theirs)) {
        _ if !meet => Some(Change::Differ),
        (true, false) => Some(Change::Refine),
        (false, true) | (true, true) => None,
        (false, false) => {
            let (_, month, day) = mine.get_ymd();
            let (_, other_month, other_day) = theirs.get_ymd();
            let same = |one: i64, other: i64| one == 0 || other == 0 || one == other;
            if !same(month, other_month) || !same(day, other_day) {
                Some(Change::Differ)
            } else if (month == 0 && other_month != 0) || (day == 0 && other_day != 0) {
                Some(Change::Refine)
            } else {
                None
            }
        }
    }
}

/// An event a person has once.
fn is_single(kind: i32) -> bool {
    [
        EventType::BIRTH,
        EventType::DEATH,
        EventType::BAPTISM,
        EventType::BURIAL,
        EventType::CREMATION,
        EventType::MARRIAGE,
        EventType::DIVORCE,
    ]
    .contains(&kind)
}

/// The event of the user's that is an event of theirs, among those not paired yet.
fn same_event(mine: &[Event], used: &HashSet<Handle>, theirs: &Event) -> Option<usize> {
    let mut free = mine.iter().enumerate().filter(|(_, event)| {
        event.r#type == theirs.r#type && event.handle.as_ref().is_some_and(|h| !used.contains(h))
    });
    if is_single(theirs.r#type.value()) {
        return free.next().map(|(index, _)| index);
    }
    free.find(|(_, event)| {
        let words = key(&event.description);
        let same_words = !words.is_empty() && words == key(&theirs.description);
        let no_words = words.is_empty() || theirs.description.is_empty();
        let same_date = !event.date.is_empty() && show(&event.date) == show(&theirs.date);
        let apart = compare_dates(&event.date, &theirs.date) == Some(Change::Differ);
        (same_words && !apart) || (same_date && (same_words || no_words))
    })
    .map(|(index, _)| index)
}

/// The first citations of an object, in words: the source, and the page.
fn cited(db: &dyn ReadDb, citations: &[Handle]) -> String {
    let texts = citations.iter().filter_map(|handle| {
        let citation = db.get_citation_from_handle(handle).ok()?;
        let source = db.get_source_from_handle(citation.source_handle.as_ref()?);
        let title = source.map(|s| s.title).unwrap_or_default();
        let parts = [title.trim(), citation.page.trim()];
        let parts: Vec<&str> = parts.into_iter().filter(|t| !t.is_empty()).collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    });
    texts.take(2).collect::<Vec<_>>().join(" ; ")
}

/// The media of an event, and those of its citations.
fn event_media(db: &dyn ReadDb, event: &Event) -> Vec<Handle> {
    let list = |media: &[MediaRef]| -> Vec<Handle> {
        media.iter().filter_map(|r| r.r#ref.clone()).collect()
    };
    let mut found = list(&event.media_list);
    for handle in &event.citation_list {
        if let Ok(citation) = db.get_citation_from_handle(handle) {
            found.extend(list(&citation.media_list));
        }
    }
    found
}

/// The title of a media object, or the name of its file.
fn title_of(media: &Media) -> String {
    match media.desc.trim() {
        "" => media.path.rsplit(['/', '\\']).next().unwrap_or_default(),
        title => title,
    }
    .to_owned()
}

fn media_title(db: &dyn ReadDb, media: &Handle) -> String {
    let media = db.get_media_from_handle(media);
    media.map(|m| title_of(&m)).unwrap_or_default()
}

fn note_text(db: &dyn ReadDb, handle: &Handle) -> Option<String> {
    let note = db.get_note_from_handle(handle).ok()?;
    // What the GEDCOM importer could not read is not a note of theirs.
    let import = saga_i18n::glocale().gettext("GEDCOM import", "");
    if note.r#type.string() == import {
        return None;
    }
    Some(note.get().trim().to_owned()).filter(|text| !text.is_empty())
}

/// What tells the images of the user's person.
#[derive(Default)]
struct Images {
    checksums: HashSet<String>,
    addresses: HashSet<String>,
}

impl Images {
    fn add(&mut self, media: &Media) {
        self.addresses.extend(addresses(media).map(str::to_owned));
        if !media.checksum.is_empty() {
            self.checksums.insert(media.checksum.clone());
        }
    }
}

pub(super) struct Rows<'a> {
    mine: &'a dyn ReadDb,
    theirs: &'a Theirs<'a>,
    surnames: Surnames,
    my_people: &'a People,
    their_people: &'a People,
    pairs: &'a IndexMap<Handle, Handle>,
    waiting: &'a HashMap<Handle, Option<Handle>>,
    absent: &'a IndexMap<Handle, Option<(Link, Handle)>>,
    /// Those of them whom the user said to add.
    new: &'a HashSet<Handle>,
    known: Places,
    places: HashMap<Handle, PlaceMatch>,
    events: HashMap<Handle, EventPlan>,
}

impl<'a> Rows<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        mine: &'a dyn ReadDb,
        theirs: &'a Theirs<'a>,
        surnames: Surnames,
        my_people: &'a People,
        their_people: &'a People,
        pairs: &'a IndexMap<Handle, Handle>,
        waiting: &'a HashMap<Handle, Option<Handle>>,
        absent: &'a IndexMap<Handle, Option<(Link, Handle)>>,
        new: &'a HashSet<Handle>,
    ) -> Self {
        Rows {
            mine,
            theirs,
            surnames,
            my_people,
            their_people,
            pairs,
            waiting,
            absent,
            new,
            known: Places::of(mine),
            places: HashMap::new(),
            events: HashMap::new(),
        }
    }

    pub(super) fn plans(self) -> (HashMap<Handle, EventPlan>, HashMap<Handle, PlaceMatch>) {
        (self.events, self.places)
    }

    /// The name of a person of theirs, as the user would write it.
    pub(super) fn name(&self, mut person: Person) -> String {
        person.primary_name = self.surnames.apply(&person.primary_name);
        name_of(&person)
    }

    /// By surname, then by given name.
    pub(super) fn sort_key(&self, theirs: &Handle) -> (String, String) {
        let person = self.theirs.db.get_person_from_handle(theirs);
        let name = person.map(|p| p.primary_name).unwrap_or_default();
        let surname = crate::tool::finddupes::get_surnames(&name);
        (key(&surname), key(&name.first_name))
    }

    fn place(&mut self, handle: &Handle) -> PlaceMatch {
        if let Some(found) = self.places.get(handle) {
            return found.clone();
        }
        let found = self.known.locate(&text_of(self.theirs.db, handle));
        self.places.insert(handle.clone(), found.clone());
        found
    }

    /// The text of a place of theirs once in the user's tree, and where it is created if it is new.
    fn place_text(&self, place: &PlaceMatch) -> (String, Option<String>) {
        match place {
            PlaceMatch::Known(handle) => (text_of(self.mine, handle), None),
            PlaceMatch::New { parent, names, .. } => {
                let parent = parent.as_ref().map(|h| text_of(self.mine, h));
                let inner = names.iter().rev().cloned();
                let text: Vec<String> = inner.chain(parent.clone()).collect();
                (text.join(", "), Some(parent.unwrap_or_default()))
            }
        }
    }

    fn compare_places(&self, mine: &Handle, theirs: &PlaceMatch) -> Option<Change> {
        if mine.is_empty() {
            return Some(Change::Fill);
        }
        match theirs {
            PlaceMatch::Known(place) if self.known.is_in(mine, place) => None,
            PlaceMatch::Known(place) if self.known.is_in(place, mine) => Some(Change::Refine),
            PlaceMatch::New {
                parent: Some(parent),
                ..
            } if self.known.is_in(parent, mine) => Some(Change::Refine),
            _ if key(&text_of(self.mine, mine)) == key(&self.place_text(theirs).0) => None,
            _ => Some(Change::Differ),
        }
    }

    /// The events of a person of theirs, those of their marriages last. A marriage is shown once: with the person the user has, else with the one to add, before one who is only absent.
    fn their_events(&self, person: &Person) -> Vec<Event> {
        let db = self.theirs.db;
        let me = person.handle.as_ref();
        let own = |r: &&saga_model::eventref::EventRef| r.role.value() == EventRoleType::PRIMARY;
        let mut refs: Vec<Handle> = person
            .event_ref_list
            .iter()
            .filter(own)
            .filter_map(|r| r.r#ref.clone())
            .collect();
        for family in &person.family_list {
            let Ok(family) = db.get_family_from_handle(family) else {
                continue;
            };
            let parents: Vec<&Handle> = [&family.father_handle, &family.mother_handle]
                .into_iter()
                .flatten()
                .collect();
            let known = |h: &&&Handle| self.pairs.contains_key(**h);
            let mine = family_of(self.mine, &family, &|h| self.pairs.get(h).cloned());
            let shown = if mine.is_some() {
                parents.iter().find(known)
            } else {
                let absent = |h: &&&Handle| self.absent.contains_key(**h);
                let new = parents
                    .iter()
                    .filter(absent)
                    .find(|h| self.new.contains(**h));
                let absent = new.or_else(|| parents.iter().find(absent));
                absent.or_else(|| parents.iter().find(known))
            };
            if shown.copied() == me {
                refs.extend(family.event_ref_list.iter().filter_map(|r| r.r#ref.clone()));
            }
        }
        refs.iter()
            .filter_map(|h| db.get_event_from_handle(h).ok())
            .collect()
    }

    fn my_events(&self, person: &Person) -> Vec<Event> {
        let families = person
            .family_list
            .iter()
            .filter_map(|h| self.mine.get_family_from_handle(h).ok());
        let refs = person
            .event_ref_list
            .iter()
            .filter(|r| r.role.value() == EventRoleType::PRIMARY)
            .cloned()
            .chain(families.flat_map(|f| f.event_ref_list));
        refs.filter_map(|r| self.mine.get_event_from_handle(r.r#ref.as_ref()?).ok())
            .collect()
    }

    /// The marriages of the user's person with the spouse an event of theirs is about: with two marriages, the first would do for both.
    fn of_that_family(&self, events: &[Event], theirs: &Event) -> Option<HashSet<Handle>> {
        let handle = theirs.handle.as_ref()?;
        let family = self
            .theirs
            .db
            .find_backlink_handles(handle, Some(&["Family"]))
            .into_iter()
            .find_map(|(_, h)| self.theirs.db.get_family_from_handle(&h).ok())?;
        let mine = family_of(self.mine, &family, &|h| self.pairs.get(h).cloned());
        let inside: HashSet<Handle> = mine
            .and_then(|h| self.mine.get_family_from_handle(&h).ok())
            .map(|f| {
                f.event_ref_list
                    .into_iter()
                    .filter_map(|r| r.r#ref)
                    .collect()
            })
            .unwrap_or_default();
        // What is outside that family cannot be the same event.
        let outside = events.iter().filter_map(|e| e.handle.clone());
        Some(outside.filter(|h| !inside.contains(h)).collect())
    }

    fn event_rows(&mut self, rows: &mut Vec<Row>, event: &Event, mine: Option<&Event>) {
        let Some(handle) = event.handle.clone() else {
            return;
        };
        let kind = event.r#type.value();
        let name = event.r#type.to_string();
        let empty = Event::new();
        let my = mine.unwrap_or(&empty);
        let source = cited(self.theirs.db, &event.citation_list);
        let row = |category, field, mine: String, theirs: String, change, part| Row {
            category,
            field,
            mine,
            written: theirs.clone(),
            theirs,
            source: source.clone(),
            change,
            new_place: None,
            is_link: false,
            relative: None,
            offer: Offer::Take((handle.clone(), part)),
            default: change != Change::Differ,
        };
        let mut plan = EventPlan {
            mine: mine.and_then(|e| e.handle.clone()),
            date: compare_dates(&my.date, &event.date),
            place: None,
        };
        let described = !event.description.trim().is_empty();
        let bare = event.date.is_empty() && event.place.is_empty();
        if (described && key(&my.description) != key(&event.description))
            || (mine.is_none() && !described && bare)
        {
            let change = if my.description.is_empty() {
                Change::Fill
            } else {
                Change::Differ
            };
            rows.push(row(
                Category::Events,
                Field::Event(name.clone()),
                my.description.clone(),
                event.description.trim().to_owned(),
                change,
                Part::What,
            ));
        }
        if let Some(change) = plan.date {
            rows.push(Row {
                written: (self.theirs.written)(&event.date).unwrap_or_else(|| show(&event.date)),
                ..row(
                    Category::Dates,
                    Field::Date(kind, name.clone()),
                    show(&my.date),
                    show(&event.date),
                    change,
                    Part::Date,
                )
            });
        }
        if !event.place.is_empty() {
            let place = self.place(&event.place);
            plan.place = self.compare_places(&my.place, &place);
            if let Some(change) = plan.place {
                let (text, new_place) = self.place_text(&place);
                rows.push(Row {
                    written: text_of(self.theirs.db, &event.place),
                    new_place,
                    // The user may well write the commune only.
                    default: change == Change::Fill,
                    ..row(
                        Category::Places,
                        Field::Place(kind, name.clone()),
                        text_of(self.mine, &my.place),
                        text,
                        change,
                        Part::Place,
                    )
                });
            }
        }
        if !source.is_empty() && my.citation_list.is_empty() {
            rows.push(Row {
                source: String::new(),
                ..row(
                    Category::Sources,
                    Field::Source(name.clone()),
                    String::new(),
                    source.clone(),
                    Change::Fill,
                    Part::Source,
                )
            });
        }
        let texts: Vec<String> = my
            .note_list
            .iter()
            .filter_map(|h| note_text(self.mine, h))
            .collect();
        for note in &event.note_list {
            if let Some(text) = note_text(self.theirs.db, note).filter(|t| !texts.contains(t)) {
                rows.push(row(
                    Category::Notes,
                    Field::Note(Some(name.clone())),
                    String::new(),
                    text,
                    Change::Fill,
                    Part::Note(note.clone()),
                ));
            }
        }
        self.events.insert(handle, plan);
    }

    fn media_row(
        &self,
        images: &Images,
        owner: &Handle,
        of: Option<String>,
        media: &Handle,
    ) -> Option<Row> {
        let object = self.theirs.db.get_media_from_handle(media).ok()?;
        let file = self.theirs.files.get(media);
        let is_link = file.is_none() && is_remote(&object.path);
        if file.is_some_and(|(_, checksum)| images.checksums.contains(checksum))
            || images.addresses.contains(&object.path)
        {
            return None;
        }
        let name = object.path.rsplit(['/', '\\']).next().unwrap_or_default();
        let title = title_of(&object);
        let offered = is_link || file.is_some();
        Some(Row {
            category: Category::Media,
            field: Field::Media(of),
            mine: String::new(),
            theirs: title,
            written: name.to_owned(),
            source: String::new(),
            change: Change::Fill,
            new_place: None,
            is_link,
            relative: None,
            offer: if offered {
                Offer::Take((owner.clone(), Part::Media(media.clone())))
            } else {
                Offer::NoFile
            },
            default: offered,
        })
    }

    /// A person of theirs, or of the user's, with their years, and their gender.
    fn label(&self, is_theirs: bool, handle: &Handle) -> (String, Gender) {
        let db = if is_theirs { self.theirs.db } else { self.mine };
        let Ok(person) = db.get_person_from_handle(handle) else {
            return (String::new(), Person::UNKNOWN);
        };
        let gender = person.gender;
        let years = years(db, &person);
        let name = if is_theirs {
            self.name(person)
        } else {
            name_of(&person)
        };
        let text = match years {
            (0, 0) => name,
            (birth, 0) => format!("{name} ({birth}–?)"),
            (0, death) => format!("{name} (?–{death})"),
            (birth, death) => format!("{name} ({birth}–{death})"),
        };
        (text, gender)
    }

    fn relative_rows(&self, rows: &mut Vec<Row>, theirs: &Handle, mine: Option<&Handle>) {
        let Some(facts) = self.their_people.get(theirs) else {
            return;
        };
        let my = mine.and_then(|h| self.my_people.get(h));
        for (link, relative) in facts.around() {
            let (text, gender) = self.label(true, relative);
            let known = self.pairs.get(relative);
            let slot = my.and_then(|my| match link {
                Link::Father => my.father.as_ref(),
                Link::Mother => my.mother.as_ref(),
                _ => None,
            });
            let linked = known.is_some_and(|known| {
                my.is_some_and(|my| my.around().any(|(l, h)| l == link && h == known))
            });
            let there = slot
                .or(known.filter(|_| linked))
                .map(|h| self.label(false, h).0)
                .unwrap_or_default();
            let doubt = self.waiting.get(relative);
            let offer = if doubt.is_some() {
                Offer::ToConfirm
            } else if linked {
                Offer::Same
            } else if slot.is_some() {
                Offer::Taken
            } else if known.is_some() {
                match self.tie(theirs, relative, link) {
                    Some(family) if mine.is_some() => {
                        Offer::Take((relative.clone(), Part::Tie(family)))
                    }
                    _ => Offer::Linked,
                }
            } else if self.absent.contains_key(relative) {
                Offer::Person(relative.clone())
            } else {
                Offer::Taken
            };
            rows.push(Row {
                category: match link {
                    Link::Father | Link::Mother => Category::Parents,
                    Link::Sibling => Category::Siblings,
                    Link::Spouse => Category::Spouses,
                    Link::Child => Category::Children,
                },
                field: Field::Relative(link, gender),
                mine: there,
                written: text.clone(),
                // Someone the user has goes by the name the user gave them.
                theirs: match known.filter(|_| mine.is_none()) {
                    Some(known) => self.label(false, known).0,
                    None => text,
                },
                source: String::new(),
                change: Change::Fill,
                new_place: None,
                is_link: false,
                relative: Some(Relative {
                    theirs: relative.clone(),
                    mine: match doubt {
                        Some(maybe) => maybe.clone(),
                        None => slot.or(known).cloned(),
                    },
                }),
                offer,
                default: false,
            });
        }
    }

    /// The family of theirs that links two people.
    fn tie(&self, one: &Handle, other: &Handle, link: Link) -> Option<Handle> {
        let db = self.theirs.db;
        let one = db.get_person_from_handle(one).ok()?;
        match link {
            Link::Father | Link::Mother | Link::Sibling => {
                one.get_main_parents_family_handle().cloned()
            }
            Link::Spouse | Link::Child => one.family_list.into_iter().find(|family| {
                db.get_family_from_handle(family).is_ok_and(|f| {
                    let mut children = f.child_ref_list.iter();
                    let parents = [&f.father_handle, &f.mother_handle];
                    parents.contains(&&Some(other.clone()))
                        || children.any(|r| r.r#ref.as_ref() == Some(other))
                })
            }),
        }
    }

    pub(super) fn side(
        &mut self,
        theirs: &Handle,
        mine: Option<&Handle>,
        relation: Option<(Link, String)>,
    ) -> Option<Side> {
        let db = self.theirs.db;
        let person = db.get_person_from_handle(theirs).ok()?;
        let my = mine.and_then(|h| self.mine.get_person_from_handle(h).ok());
        let name = self.name(person.clone());
        let mut rows: Vec<Row> = Vec::new();
        let simple = |category, field, theirs: String, part, default| Row {
            category,
            field,
            mine: String::new(),
            written: theirs.clone(),
            theirs,
            source: String::new(),
            change: Change::Fill,
            new_place: None,
            is_link: false,
            relative: None,
            offer: Offer::Take((person.handle.clone().unwrap_or_default(), part)),
            default,
        };
        if let Some(my) = &my {
            let known: HashSet<String> = names(my).map(name_key).collect();
            if !known.contains(&name_key(&person.primary_name)) {
                let mut row = simple(
                    Category::Events,
                    Field::OtherName,
                    name.clone(),
                    Part::Name,
                    false,
                );
                row.mine = name_of(my);
                rows.push(row);
            }
        }
        let my_events = my.as_ref().map(|p| self.my_events(p)).unwrap_or_default();
        let their_events = self.their_events(&person);
        let mut used: HashSet<Handle> = HashSet::new();
        // The image the user has for each event of theirs.
        let mut records: HashMap<Handle, String> = HashMap::new();
        for event in &their_events {
            let apart = self.of_that_family(&my_events, event).unwrap_or_default();
            let taken: HashSet<Handle> = used.union(&apart).cloned().collect();
            let same = same_event(&my_events, &taken, event).map(|index| &my_events[index]);
            used.extend(same.and_then(|e| e.handle.clone()));
            if let (Some(handle), Some(same)) = (&event.handle, same)
                && let Some(media) = event_media(self.mine, same).first()
            {
                records.insert(handle.clone(), media_title(self.mine, media));
            }
            self.event_rows(&mut rows, event, same);
        }
        let my_attributes = my.as_ref().map(|p| &p.attribute_list[..]);
        for (index, attribute) in person.attribute_list.iter().enumerate() {
            let name = attribute.r#type.to_string();
            let same = my_attributes.unwrap_or_default().iter().any(|other| {
                other.r#type == attribute.r#type && key(&other.value) == key(&attribute.value)
            });
            // `_UID`, `RIN`…: what programs write for themselves.
            let technical =
                name.starts_with('_') || ["RIN", "UID", "REFN", "AFN"].contains(&&*name);
            if !same && !technical && !attribute.value.trim().is_empty() {
                rows.push(simple(
                    Category::Events,
                    Field::Attribute(name),
                    attribute.value.trim().to_owned(),
                    Part::Attribute(index),
                    true,
                ));
            }
        }
        let my_notes = my.as_ref().map(|p| &p.note_list[..]).unwrap_or_default();
        let my_notes: Vec<String> = my_notes
            .iter()
            .filter_map(|h| note_text(self.mine, h))
            .collect();
        for note in &person.note_list {
            if let Some(text) = note_text(db, note).filter(|t| !my_notes.contains(t)) {
                rows.push(simple(
                    Category::Notes,
                    Field::Note(None),
                    text,
                    Part::Note(note.clone()),
                    true,
                ));
            }
        }
        let mut images = Images::default();
        let mine_of_person = my.iter().flat_map(|p| &p.media_list);
        let mine_of_events = my_events.iter().flat_map(|e| event_media(self.mine, e));
        for handle in mine_of_person
            .filter_map(|r| r.r#ref.clone())
            .chain(mine_of_events)
        {
            if let Ok(media) = self.mine.get_media_from_handle(&handle) {
                images.add(&media);
            }
        }
        let mut shown: HashSet<Handle> = HashSet::new();
        for media in person.media_list.iter().filter_map(|r| r.r#ref.as_ref()) {
            if shown.insert(media.clone()) {
                rows.extend(self.media_row(&images, theirs, None, media));
            }
        }
        for event in &their_events {
            let Some(handle) = &event.handle else {
                continue;
            };
            for media in event_media(db, event) {
                if shown.insert(media.clone()) {
                    let of = Some(event.r#type.to_string());
                    let mut row = self.media_row(&images, handle, of, &media);
                    // Another image of the record: likely the same page, from elsewhere. The user judges.
                    if let (Some(row), Some(title)) = (&mut row, records.get(handle)) {
                        row.mine = title.clone();
                        row.default = false;
                    }
                    rows.extend(row);
                }
            }
        }
        self.relative_rows(&mut rows, theirs, mine);
        let known = years(db, &person);
        let both = (
            self.their_people.get(theirs),
            mine.and_then(|h| self.my_people.get(h)),
        );
        Some(Side {
            alike: match both {
                (Some(one), Some(other)) => alike(one, other, self.pairs),
                _ => Vec::new(),
            },
            theirs: theirs.clone(),
            mine: mine.cloned(),
            // A person of the user's goes by the name the user gave them.
            name: my.as_ref().map_or(name, name_of),
            years: my.as_ref().map_or(known, |my| {
                let mine = years(self.mine, my);
                let or = |mine, theirs| if mine == 0 { theirs } else { mine };
                (or(mine.0, known.0), or(mine.1, known.1))
            }),
            gender: person.gender,
            relation,
            rows,
        })
    }

    pub(super) fn doubt(&self, theirs: &Handle, mine: &Handle) -> Option<Doubt> {
        let of = |is_theirs: bool, people: &People, handle: &Handle| {
            let db = if is_theirs { self.theirs.db } else { self.mine };
            let person = db.get_person_from_handle(handle).ok()?;
            let facts = people.get(handle)?;
            let list = |handles: Vec<&Handle>| {
                let names = handles.into_iter().map(|h| self.label(is_theirs, h).0);
                names.collect::<Vec<_>>().join(", ")
            };
            let birth = crate::utils_db::get_birth_or_fallback(db, &person, None)
                .ok()
                .flatten()
                .map(|found| {
                    let place = text_of(db, &found.event.place);
                    let mut parts = vec![show(&found.event.date), place];
                    parts.retain(|text| !text.is_empty());
                    parts.join(", ")
                });
            let name = if is_theirs {
                self.name(person)
            } else {
                name_of(&person)
            };
            Some([
                name,
                birth.unwrap_or_default(),
                list(facts.father.iter().chain(&facts.mother).collect()),
                list(facts.siblings.iter().collect()),
                list(facts.spouses.iter().collect()),
            ])
        };
        let [name, birth, parents, siblings, spouses] = of(false, self.my_people, mine)?;
        let other = of(true, self.their_people, theirs)?;
        let [name2, birth2, parents2, siblings2, spouses2] = other;
        Some(Doubt {
            theirs: theirs.clone(),
            mine: mine.clone(),
            names: (name, name2),
            birth: (birth, birth2),
            parents: (parents, parents2),
            siblings: (siblings, siblings2),
            spouses: (spouses, spouses2),
        })
    }
}
