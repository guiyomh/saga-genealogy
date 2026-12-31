//! The people that the examples of `docs/specs/examples/` invent, written in a tree, and what the tree says of someone, in the same words.
//!
//! A person is a table: `name` ("Martin, Jean"), `sex` ("man" without it), their dated facts ("12 March 1850, Laon", either part alone, ", Laon" for a place alone), `note`, `source`, the sources of a fact (`birth_source`, `death_source`…), `occupation_note`, `occupation_private` (on each occupation), `parents` ("Martin, Paul + Durand, Rose"), `spouse`, `marriage` and `children`. The relatives of one name are one record; "(bis)" after a name is another record of that name.

use std::collections::BTreeMap;
use std::sync::Arc;

use saga_date::Date;
use saga_date::datedisplay::DateDisplay;
use saga_date::datehandler::{make_displayer, make_parser};
use saga_date::dateparser::DateParser;
use saga_db::{DbGeneric, DbObject, DbTxn};
use saga_i18n::English;
use saga_model::childref::ChildRef;
use saga_model::childreftype::ChildRefType;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::{Gender, Person};
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surname::Surname;
use toml::{Table, Value};

/// The facts of a person, by their key.
const FACTS: [(&str, i32); 5] = [
    ("birth", EventType::BIRTH),
    ("baptism", EventType::BAPTISM),
    ("occupation", EventType::OCCUPATION),
    ("death", EventType::DEATH),
    ("burial", EventType::BURIAL),
];

/// "Day Month Year", in the list of the preferences.
const DAY_MONTH_YEAR: usize = 4;

thread_local! {
    /// The parser and displayer: costly to make, so made once a test.
    static DATES: (DateParser, Box<dyn DateDisplay>) = {
        let displayer = make_displayer("en_GB", DAY_MONTH_YEAR, Arc::new(English));
        (make_parser("en_GB", Arc::new(English)), displayer)
    };
}

pub(crate) fn dated(text: &str) -> Date {
    let date = DATES.with(|(parser, _)| parser.parse(text));
    let has_year = text.chars().any(|c| c.is_ascii_digit());
    assert_eq!(date.is_valid(), has_year, "{text}: {date:?}");
    date
}

fn shown(date: &Date) -> String {
    DATES.with(|(_, displayer)| displayer.display(date))
}

/// The texts of a key, which holds one or a list of them.
pub(crate) fn texts<'a>(table: &'a Table, key: &str) -> Vec<&'a str> {
    let text = |v: &'a Value| v.as_str().expect("a text");
    match table.get(key) {
        None => Vec::new(),
        Some(Value::Array(list)) => list.iter().map(text).collect(),
        Some(value) => vec![text(value)],
    }
}

pub(crate) fn table<'a>(value: &'a Table, key: &str) -> &'a Table {
    value[key].as_table().expect("a table")
}

/// A name written "Martin, Jean".
fn name(text: &str) -> Name {
    let text = text.trim_end_matches(" (bis)");
    let (last, first) = text.split_once(", ").expect("a surname and a first name");
    let mut name = Name::new();
    name.set_first_name(first);
    let mut surname = Surname::new();
    surname.set_surname(last);
    name.surname_list = vec![surname];
    name
}

fn name_text(name: &Name) -> String {
    let surnames = name.surname_list.iter();
    let surnames = surnames.flat_map(|s| [s.prefix.as_str(), s.surname.as_str()]);
    let surnames: Vec<&str> = surnames.filter(|s| !s.is_empty()).collect();
    let mut text = format!("{}, {}", surnames.join(" "), name.get_first_name());
    for (what, value) in [("suffix", &name.suffix), ("nickname", &name.nick)] {
        if !value.is_empty() {
            text.push_str(&format!(" ({what} {value})"));
        }
    }
    text
}

/// The tree being written.
pub(crate) struct Invented {
    db: DbGeneric,
    txn: DbTxn,
    count: usize,
    relatives: BTreeMap<String, Person>,
    families: BTreeMap<String, Family>,
    places: BTreeMap<String, String>,
}

impl Invented {
    pub(crate) fn new() -> Self {
        let mut db = DbGeneric::new();
        let txn = db.transaction_begin("", true);
        Invented {
            db,
            txn,
            count: 0,
            relatives: BTreeMap::new(),
            families: BTreeMap::new(),
            places: BTreeMap::new(),
        }
    }

    fn id(&mut self) -> String {
        self.count += 1;
        format!("H{:03}", self.count)
    }

    fn add<T: DbObject>(&mut self, mut object: T) {
        self.db.commit(&mut object, &mut self.txn, None);
    }

    fn place(&mut self, name: &str) -> String {
        if let Some(handle) = self.places.get(name) {
            return handle.clone();
        }
        let id = self.id();
        self.add(Place {
            handle: Some(id.clone()),
            saga_id: Some(id.clone()),
            title: name.to_owned(),
            name: PlaceName {
                value: name.to_owned(),
                ..PlaceName::new()
            },
            ..Place::new()
        });
        self.places.insert(name.to_owned(), id.clone());
        id
    }

    fn citation(&mut self, title: &str) -> String {
        let (source, citation) = (self.id(), self.id());
        self.add(Source {
            handle: Some(source.clone()),
            saga_id: Some(source.clone()),
            title: title.to_owned(),
            ..Source::new()
        });
        self.add(Citation {
            handle: Some(citation.clone()),
            saga_id: Some(citation.clone()),
            source_handle: Some(source),
            ..Citation::new()
        });
        citation
    }

    fn note(&mut self, text: &str) -> String {
        let id = self.id();
        let mut note = Note::new(text);
        note.handle = Some(id.clone());
        note.saga_id = Some(id.clone());
        self.add(note);
        id
    }

    /// "12 March 1850, Laon": a date, a place, or both.
    fn event(
        &mut self,
        r#type: i32,
        fact: &str,
        sources: &[&str],
        note_list: Vec<String>,
        private: bool,
    ) -> EventRef {
        let (date, place) = fact.split_once(", ").unwrap_or((fact, ""));
        let id = self.id();
        let mut event = Event {
            handle: Some(id.clone()),
            saga_id: Some(id.clone()),
            r#type: EventType::from_value(r#type),
            note_list,
            private,
            ..Event::new()
        };
        if !date.is_empty() {
            event.date = dated(date);
        }
        if !place.is_empty() {
            event.place = self.place(place);
        }
        event.citation_list = sources.iter().map(|title| self.citation(title)).collect();
        self.add(event);
        EventRef {
            r#ref: Some(id),
            ..EventRef::default()
        }
    }

    /// Someone who is only a name: the same record for the same name.
    fn relative(&mut self, who: &str, gender: Gender) -> &mut Person {
        if !self.relatives.contains_key(who) {
            let id = self.id();
            let person = Person {
                handle: Some(id.clone()),
                saga_id: Some(id),
                gender,
                primary_name: name(who),
                ..Person::new()
            };
            self.relatives.insert(who.to_owned(), person);
        }
        self.relatives.get_mut(who).expect("just added")
    }

    /// Write the person that `about` describes, with this handle.
    pub(crate) fn person(&mut self, handle: &str, about: &Table) {
        let gender = match about.get("sex").and_then(Value::as_str) {
            None | Some("man") => Gender::Male,
            Some("woman") => Gender::Female,
            Some("unknown") => Gender::Unknown,
            Some(other) => panic!("unknown sex {other}"),
        };
        let mut person = Person {
            handle: Some(handle.to_owned()),
            saga_id: Some(handle.to_owned()),
            gender,
            primary_name: name(texts(about, "name")[0]),
            ..Person::new()
        };
        for key in about.keys() {
            let known = [
                "name",
                "sex",
                "note",
                "source",
                "occupation_note",
                "occupation_private",
                "parents",
                "spouse",
                "marriage",
                "children",
            ];
            assert!(
                known.contains(&key.as_str())
                    || FACTS
                        .iter()
                        .any(|(fact, _)| *fact == key.trim_end_matches("_source")),
                "unknown key {key}"
            );
        }
        for (key, r#type) in FACTS {
            for fact in texts(about, key) {
                let sources = texts(about, &format!("{key}_source"));
                let mut notes = Vec::new();
                let mut private = false;
                if key == "occupation" {
                    let texts = texts(about, "occupation_note");
                    notes = texts.into_iter().map(|text| self.note(text)).collect();
                    private = about.contains_key("occupation_private");
                }
                let reference = self.event(r#type, fact, &sources, notes, private);
                let index = i64::try_from(person.event_ref_list.len()).unwrap();
                person.event_ref_list.push(reference);
                match r#type {
                    EventType::BIRTH => person.birth_ref_index = index,
                    EventType::DEATH => person.death_ref_index = index,
                    _ => {}
                }
            }
        }
        for text in texts(about, "note") {
            let note = self.note(text);
            person.note_list.push(note);
        }
        for title in texts(about, "source") {
            let citation = self.citation(title);
            person.citation_list.push(citation);
        }
        for couple in texts(about, "parents") {
            let family = self.parents(couple);
            let family = self.families.get_mut(&family).expect("just added");
            family.child_ref_list.push(child(handle));
            person
                .parent_family_list
                .push(family.handle.clone().unwrap());
        }
        for spouse in texts(about, "spouse") {
            self.couple(&mut person, spouse, about);
        }
        self.add(person);
    }

    /// The family of a couple written "Martin, Paul + Durand, Rose": one for the same couple.
    fn parents(&mut self, couple: &str) -> String {
        if !self.families.contains_key(couple) {
            let (father, mother) = couple.split_once(" + ").expect("a father and a mother");
            let id = self.id();
            let mut member = |who: &str, gender| {
                let person = self.relative(who, gender);
                person.family_list.push(id.clone());
                person.handle.clone()
            };
            let father_handle = member(father, Gender::Male);
            let mother_handle = member(mother, Gender::Female);
            self.families.insert(
                couple.to_owned(),
                Family {
                    handle: Some(id.clone()),
                    saga_id: Some(id),
                    father_handle,
                    mother_handle,
                    ..Family::new()
                },
            );
        }
        couple.to_owned()
    }

    fn couple(&mut self, person: &mut Person, spouse: &str, about: &Table) {
        let id = self.id();
        let woman = person.gender == Gender::Female;
        let gender = if woman { Gender::Male } else { Gender::Female };
        let other = self.relative(spouse, gender);
        other.family_list.push(id.clone());
        let other = other.handle.clone();
        let me = person.handle.clone();
        person.family_list.push(id.clone());
        let mut family = Family {
            handle: Some(id.clone()),
            saga_id: Some(id.clone()),
            father_handle: if woman { other.clone() } else { me.clone() },
            mother_handle: if woman { me } else { other },
            ..Family::new()
        };
        for date in texts(about, "marriage") {
            let reference = self.event(EventType::MARRIAGE, date, &[], Vec::new(), false);
            family.event_ref_list.push(reference);
        }
        for who in texts(about, "children") {
            let person = self.relative(who, Gender::Unknown);
            person.parent_family_list.push(id.clone());
            let handle = person.handle.clone().unwrap();
            family.child_ref_list.push(child(&handle));
        }
        self.families.insert(id, family);
    }

    pub(crate) fn done(mut self) -> DbGeneric {
        for person in std::mem::take(&mut self.relatives).into_values() {
            self.add(person);
        }
        for family in std::mem::take(&mut self.families).into_values() {
            self.add(family);
        }
        self.db.transaction_commit(&mut self.txn).unwrap();
        self.db
    }
}

fn child(handle: &str) -> ChildRef {
    ChildRef {
        r#ref: Some(handle.to_owned()),
        ..ChildRef::default()
    }
}

fn source_titles(db: &DbGeneric, citations: &[String]) -> Vec<String> {
    let title = |handle: &String| {
        let citation = db.get_citation_from_handle(handle).unwrap();
        let source = citation.source_handle.expect("a source");
        let title = db.get_source_from_handle(&source).unwrap().title;
        let parts = [title, citation.page].into_iter();
        parts
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    citations.iter().map(title).collect()
}

/// A text without its runs of spaces, which some reports line up with.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "12 March 1850, Laon (blacksmith)": the date, the place and the description of an event, without what is not known.
fn fact_text(db: &DbGeneric, event: &Event) -> String {
    let mut text = shown(&event.date);
    if !event.place.is_empty() {
        let place = db.get_place_from_handle(&event.place).unwrap();
        let mut name = [place.title, place.name.value].into_iter();
        text.push_str(", ");
        text.push_str(&name.find(|n| !n.is_empty()).unwrap_or_default());
    }
    if !event.description.is_empty() {
        text.push_str(&format!(" ({})", event.description));
    }
    for attribute in &event.attribute_list {
        text.push_str(&format!(
            " [{}: {}]",
            attribute.r#type.xml_str(),
            attribute.value
        ));
    }
    for note in &event.note_list {
        text.push_str(&format!(
            " [Note: {}]",
            db.get_note_from_handle(note).unwrap().get()
        ));
    }
    if event.private {
        text.push_str(" [private]");
    }
    text.trim_start().to_owned()
}

/// All that the tree says of someone, in the words of the examples. The births and the deaths beyond the one that counts are under `other_birth` and `other_death`; the spouses, the children and the weddings are those of all the families.
pub(crate) fn describe(db: &DbGeneric, handle: &str) -> Table {
    let person = db.get_person_from_handle(handle).unwrap();
    let mut found: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut say = |key, text: String| found.entry(key).or_default().push(text);
    say("name", name_text(&person.primary_name));
    for name in &person.alternate_names {
        say("other_name", name_text(name));
    }
    match person.gender {
        Gender::Female => say("sex", "woman".to_owned()),
        Gender::Unknown => say("sex", "unknown".to_owned()),
        _ => {}
    }
    for (index, reference) in (0..).zip(&person.event_ref_list) {
        let event = reference.r#ref.as_ref().expect("an event");
        let event = db.get_event_from_handle(event).unwrap();
        let r#type = event.r#type.value();
        if !reference.role.is_primary() {
            let what = [&reference.role.xml_str(), &event.r#type.xml_str()].map(|t| t.to_string());
            say(
                "guest",
                format!("{}: {}", what.join(", "), fact_text(db, &event)),
            );
            continue;
        }
        let fact = FACTS.iter().find(|(_, t)| *t == r#type);
        let Some((key, _)) = fact else {
            let kind = event.r#type.xml_str();
            say("other_event", format!("{kind}: {}", fact_text(db, &event)));
            continue;
        };
        let key = match *key {
            "birth" if index != person.birth_ref_index => "other_birth",
            "death" if index != person.death_ref_index => "other_death",
            key => key,
        };
        say(key, fact_text(db, &event));
        let cited = match key {
            "birth" => "birth_source",
            "baptism" => "baptism_source",
            "occupation" => "occupation_source",
            "death" => "death_source",
            "burial" => "burial_source",
            _ => "other_source",
        };
        for title in source_titles(db, &event.citation_list) {
            say(cited, title);
        }
    }
    if person.private {
        say("private", "yes".to_owned());
    }
    for media in &person.media_list {
        let media = db.get_media_from_handle(media.r#ref.as_ref().unwrap());
        say("media", media.unwrap().path);
    }
    for attribute in &person.attribute_list {
        let kind = attribute.r#type.xml_str();
        say("attribute", format!("{kind}: {}", attribute.value));
    }
    for note in &person.note_list {
        let note = db.get_note_from_handle(note).unwrap().get();
        let lines = note.lines().map(one_line).filter(|line| !line.is_empty());
        say("note", lines.collect::<Vec<_>>().join(" / "));
    }
    for title in source_titles(db, &person.citation_list) {
        say("source", title);
    }
    let who = |handle: Option<&String>| {
        let Some(handle) = handle else {
            return "nobody".to_owned();
        };
        name_text(&db.get_person_from_handle(handle).unwrap().primary_name)
    };
    for reference in &person.person_ref_list {
        let name = who(reference.r#ref.as_ref());
        say("association", format!("{}: {name}", reference.rel));
    }
    for family in &person.parent_family_list {
        let family = db.get_family_from_handle(family).unwrap();
        let couple = [&family.father_handle, &family.mother_handle].map(|h| who(h.as_ref()));
        let link = |c: &&ChildRef| c.r#ref.as_deref() == Some(handle);
        let link = family.child_ref_list.iter().find(link).expect("a child");
        let mut couple = couple.join(" + ");
        if link.frel.value() != ChildRefType::BIRTH || link.mrel.value() != ChildRefType::BIRTH {
            couple.push_str(&format!(
                " ({}, {})",
                link.frel.xml_str(),
                link.mrel.xml_str()
            ));
        }
        say("parents", couple);
    }
    for family in &person.family_list {
        let family = db.get_family_from_handle(family).unwrap();
        let spouse = if family.father_handle.as_deref() == Some(handle) {
            family.mother_handle
        } else {
            assert_eq!(family.mother_handle.as_deref(), Some(handle));
            family.father_handle
        };
        say("spouse", who(spouse.as_ref()));
        for reference in &family.event_ref_list {
            let event = db.get_event_from_handle(reference.r#ref.as_ref().unwrap());
            let event = event.unwrap();
            match event.r#type.value() {
                EventType::MARRIAGE => say("marriage", fact_text(db, &event)),
                _ => {
                    let kind = event.r#type.xml_str();
                    say("other_event", format!("{kind}: {}", fact_text(db, &event)));
                }
            }
        }
        for child in &family.child_ref_list {
            say("children", who(child.r#ref.as_ref()));
        }
    }
    let value = |mut texts: Vec<String>| match texts.len() {
        1 => Value::String(texts.remove(0)),
        _ => Value::Array(texts.into_iter().map(Value::String).collect()),
    };
    found
        .into_iter()
        .map(|(key, texts)| (key.to_owned(), value(texts)))
        .collect()
}
