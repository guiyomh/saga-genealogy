//! What a filtered export writes (`saga_usecases::exchange::export_tree`): nothing the filters hide, no reference to it, nothing that only it led to, and everything else.
//!
//! The tree is synthetic. Every text, Gramps ID and handle of it says who may read it: `PUBLIC…` is always written, `SECRET…` belongs to a record or a part marked private, `LIVING…` to a living person or to what only they lead to, `OUTSIDE…` to a person who is no ancestor of the home person.

mod common;

use std::collections::BTreeSet;
use std::sync::Arc;

use common::TempDir;
use saga_calc::filters::{FilterList, GenericFilter, Namespace};
use saga_date::Date;
use saga_db::user::NoUser;
use saga_db::{DbGeneric, DbObject, DbTxn};
use saga_model::address::Address;
use saga_model::attribute::Attribute;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::ldsord::LdsOrd;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::personref::PersonRef;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::placeref::PlaceRef;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::surname::Surname;
use saga_model::url::Url;
use saga_usecases::exchange::{self, Content, ExportChoice, ExportFormat};

const MAIN: &str = "PUBLICmain";

/// The two readers of a part: everyone, and the owner of the tree.
const BOTH: [(&str, bool); 2] = [("PUBLIC", false), ("SECRET", true)];

fn some(text: &str) -> Option<Handle> {
    Some(text.to_owned())
}

fn year(year: i64) -> Date {
    let mut date = Date::new();
    date.set_year(year);
    date
}

fn notes() -> Vec<Handle> {
    vec!["PUBLICnote".to_owned(), "SECRETnote".to_owned()]
}

/// A public citation, a private one, and a public one of a private source.
fn citations() -> Vec<Handle> {
    ["PUBLICcitation", "SECRETcitation", "SECRETbysource"]
        .map(str::to_owned)
        .to_vec()
}

/// Who may read the public part of `of`: no one, when `of` is private.
fn reader<'a>(who: &'a str, of: &str) -> &'a str {
    if of.contains("SECRET") { "SECRET" } else { who }
}

/// A public and a private attribute of the object `of`, each with the notes and citations.
fn attributes(of: &str) -> Vec<Attribute> {
    BOTH.map(|(who, private)| Attribute {
        private,
        value: format!("{}attribute{of}", reader(who, of)),
        note_list: notes(),
        citation_list: citations(),
        ..Attribute::default()
    })
    .to_vec()
}

fn src_attributes(of: &str) -> Vec<SrcAttribute> {
    BOTH.map(|(who, private)| {
        let mut attribute = SrcAttribute::new();
        attribute.private = private;
        attribute.value = format!("{}srcattribute{of}", reader(who, of));
        attribute
    })
    .to_vec()
}

/// A public reference to the public media, a private one, and a public one to the private media.
fn media_refs(of: &str) -> Vec<MediaRef> {
    [
        ("PUBLICmedia", "PUBLIC", false),
        ("PUBLICmedia", "SECRET", true),
        ("SECRETmedia", "SECRET", false),
    ]
    .map(|(media, who, private)| {
        let mut attribute_list = attributes(&format!("mediaref{of}"));
        if who == "SECRET" {
            attribute_list.remove(0);
        }
        MediaRef {
            private,
            r#ref: some(media),
            note_list: notes(),
            citation_list: citations(),
            attribute_list,
            rect: None,
        }
    })
    .to_vec()
}

fn addresses(of: &str) -> Vec<Address> {
    BOTH.map(|(who, private)| Address {
        private,
        city: format!("{who}city{of}"),
        note_list: notes(),
        citation_list: citations(),
        ..Address::default()
    })
    .to_vec()
}

fn urls(of: &str) -> Vec<Url> {
    BOTH.map(|(who, private)| Url {
        private,
        path: format!("{who}url{of}"),
        ..Url::default()
    })
    .to_vec()
}

fn name(first_name: &str, surname: &str) -> Name {
    Name {
        first_name: first_name.to_owned(),
        surname_list: vec![Surname {
            surname: surname.to_owned(),
            ..Surname::default()
        }],
        note_list: notes(),
        citation_list: citations(),
        ..Name::default()
    }
}

/// A public reference to a public event, a private one to that event, and a public one to a private event.
fn event_refs(of: &str, event: &str) -> Vec<EventRef> {
    [
        (event, "PUBLIC", false),
        (event, "SECRET", true),
        ("SECRETevent", "SECRET", false),
    ]
    .map(|(event, who, private)| {
        let mut attribute_list = attributes(&format!("eventref{of}"));
        if who == "SECRET" {
            attribute_list.remove(0);
        }
        EventRef {
            private,
            r#ref: some(event),
            note_list: notes(),
            citation_list: citations(),
            attribute_list,
            ..EventRef::default()
        }
    })
    .to_vec()
}

/// The word a handle starts with.
fn who_of(handle: &str) -> &str {
    let end = handle.find(|c: char| c.is_ascii_lowercase());
    &handle[..end.unwrap_or(handle.len())]
}

struct Builder {
    db: DbGeneric,
    txn: DbTxn,
}

impl Builder {
    /// Commit an object whose handle is also its Gramps ID.
    fn add<T: DbObject>(&mut self, mut object: T) {
        self.db.commit(&mut object, &mut self.txn, Some(1.0));
    }

    fn event(&mut self, handle: &str, r#type: i32, when: i64, place: &str) {
        self.add(Event {
            handle: some(handle),
            gramps_id: some(handle),
            private: handle.starts_with("SECRET"),
            r#type: EventType::from_value(r#type),
            date: year(when),
            place: place.to_owned(),
            description: format!("{handle}description"),
            note_list: notes(),
            citation_list: citations(),
            media_list: media_refs(handle),
            attribute_list: attributes(handle),
            ..Event::new()
        });
    }

    /// A person with a birth and, unless they are living, a death. The events are not private: a filter that hides the person leaves them out because no one else has them.
    fn person(&mut self, handle: &str, born: i64, surname: &str) -> Person {
        let who = who_of(handle);
        let events: Vec<EventRef> = [
            (EventType::BIRTH, Some(born)),
            (
                EventType::DEATH,
                (!handle.starts_with("LIVING")).then_some(born + 50),
            ),
        ]
        .into_iter()
        .filter_map(|(r#type, when)| Some((r#type, when?)))
        .map(|(r#type, when)| {
            let event = format!("{who}vital{type}in{when}");
            self.add(Event {
                handle: some(&event),
                gramps_id: some(&event),
                r#type: EventType::from_value(r#type),
                date: year(when),
                ..Event::new()
            });
            EventRef {
                r#ref: Some(event),
                ..EventRef::default()
            }
        })
        .collect();
        Person {
            handle: some(handle),
            gramps_id: some(handle),
            private: handle.starts_with("SECRET"),
            gender: Person::MALE,
            primary_name: name(&format!("{handle}first"), surname),
            birth_ref_index: 0,
            death_ref_index: if events.len() > 1 { 1 } else { -1 },
            event_ref_list: events,
            ..Person::new()
        }
    }
}

impl Builder {
    /// What only `person` leads to, none of it private: an event, with its place and its citation, the citation's source and repository, a media object, a note and a family; and what they share with everyone.
    fn belongings(&mut self, person: &mut Person) {
        let handle = person.handle.clone().unwrap_or_default();
        let who = who_of(&handle);
        let id = |what: &str| Some(format!("{who}{what}"));
        let text = |what: &str| format!("{who}{what}text");
        let mut note = Note::new(&text("story"));
        note.handle = id("story");
        note.gramps_id = id("story");
        self.add(note);
        self.add(Repository {
            handle: id("archive"),
            gramps_id: id("archive"),
            name: text("archive"),
            ..Repository::new()
        });
        self.add(Source {
            handle: id("register"),
            gramps_id: id("register"),
            title: text("register"),
            reporef_list: vec![RepoRef {
                r#ref: id("archive"),
                ..RepoRef::default()
            }],
            ..Source::default()
        });
        self.add(Citation {
            handle: id("entry"),
            gramps_id: id("entry"),
            source_handle: id("register"),
            page: text("entry"),
            ..Citation::new()
        });
        self.add(Media {
            handle: id("portrait"),
            gramps_id: id("portrait"),
            path: format!("{who}portrait.jpg"),
            mime: "image/jpeg".to_owned(),
            desc: text("portrait"),
            ..Media::new()
        });
        self.add(Place {
            handle: id("home"),
            gramps_id: id("home"),
            title: text("home"),
            name: PlaceName {
                value: text("home"),
                ..PlaceName::new()
            },
            placeref_list: vec![PlaceRef {
                r#ref: some("PUBLICcountry"),
                ..PlaceRef::default()
            }],
            ..Place::new()
        });
        self.add(Event {
            handle: id("life"),
            gramps_id: id("life"),
            r#type: EventType::from_value(EventType::RESIDENCE),
            place: format!("{who}home"),
            description: text("life"),
            note_list: vec!["PUBLICnote".to_owned()],
            citation_list: vec![format!("{who}entry"), "PUBLICcitation".to_owned()],
            ..Event::new()
        });
        self.add(Family {
            handle: id("couple"),
            gramps_id: id("couple"),
            father_handle: Some(handle.clone()),
            note_list: vec![format!("{who}story")],
            ..Family::new()
        });
        person.family_list.push(format!("{who}couple"));
        person.event_ref_list.push(EventRef {
            r#ref: id("life"),
            ..EventRef::default()
        });
        person.media_list.push(MediaRef {
            r#ref: id("portrait"),
            ..MediaRef::default()
        });
    }
}

/// The tree: the home person, dead, with every part an object may have, public and private; the parents; a private, a living and an unrelated dead relative; one public and one private object of each other type.
fn tree(home: &str) -> DbGeneric {
    let mut db = DbGeneric::new();
    let txn = db.transaction_begin("", true);
    let mut b = Builder { db, txn };

    let hidden_people = ["SECRETperson", "LIVINGperson", "OUTSIDEperson"];
    for (who, private) in BOTH {
        let mut note = Note::new("");
        note.handle = Some(format!("{who}note"));
        note.gramps_id.clone_from(&note.handle);
        note.private = private;
        let links = [MAIN].into_iter().chain(hidden_people).map(|person| {
            StyledTextTag::new(
                StyledTextTagType::from_value(StyledTextTagType::LINK),
                Some(StyleValue::Str(format!("gramps://Person/handle/{person}"))),
                vec![(0, 4)],
            )
        });
        note.text = StyledText::new(format!("{who}text"), links.collect());
        b.add(note);

        b.add(Repository {
            handle: Some(format!("{who}repository")),
            gramps_id: Some(format!("{who}repository")),
            private,
            name: format!("{who}repositoryname"),
            note_list: notes(),
            address_list: addresses("repository"),
            urls: urls("repository"),
            ..Repository::new()
        });
        b.add(Media {
            handle: Some(format!("{who}media")),
            gramps_id: Some(format!("{who}media")),
            private,
            path: format!("{who}path.jpg"),
            mime: "image/jpeg".to_owned(),
            desc: format!("{who}mediatitle"),
            note_list: notes(),
            citation_list: citations(),
            attribute_list: attributes("media"),
            ..Media::new()
        });
        b.add(Source {
            handle: Some(format!("{who}source")),
            gramps_id: Some(format!("{who}source")),
            private,
            title: format!("{who}title"),
            note_list: notes(),
            media_list: media_refs("source"),
            attribute_list: src_attributes("source"),
            reporef_list: [
                ("PUBLICrepository", "PUBLICcall", false),
                ("PUBLICrepository", "SECRETcall", true),
                ("SECRETrepository", "SECRETcall", false),
            ]
            .map(|(repository, call, private)| RepoRef {
                private,
                r#ref: some(repository),
                call_number: call.to_owned(),
                note_list: notes(),
                ..RepoRef::default()
            })
            .to_vec(),
            ..Source::default()
        });
        b.add(Place {
            handle: Some(format!("{who}place")),
            gramps_id: Some(format!("{who}place")),
            private,
            title: format!("{who}placetitle"),
            name: PlaceName {
                value: format!("{who}placename"),
                ..PlaceName::new()
            },
            note_list: notes(),
            citation_list: citations(),
            media_list: media_refs("place"),
            urls: urls("place"),
            // The private place encloses the public one.
            placeref_list: if private {
                Vec::new()
            } else {
                ["PUBLICcountry", "SECRETplace"]
                    .map(|place| PlaceRef {
                        r#ref: some(place),
                        ..PlaceRef::default()
                    })
                    .to_vec()
            },
            ..Place::new()
        });
    }
    for (handle, source, private) in [
        ("PUBLICcitation", "PUBLICsource", false),
        ("SECRETcitation", "PUBLICsource", true),
        ("SECRETbysource", "SECRETsource", false),
    ] {
        b.add(Citation {
            handle: some(handle),
            gramps_id: some(handle),
            private,
            source_handle: some(source),
            page: format!("{handle}page"),
            note_list: notes(),
            media_list: media_refs(handle),
            attribute_list: src_attributes(handle),
            ..Citation::new()
        });
    }

    b.add(Place {
        handle: some("PUBLICcountry"),
        gramps_id: some("PUBLICcountry"),
        name: PlaceName {
            value: "PUBLICcountryname".to_owned(),
            ..PlaceName::new()
        },
        ..Place::new()
    });
    // Two notes no one refers to but each other: no filter hides anything that led to them.
    for (handle, other) in [("PUBLICloose", "PUBLICtwin"), ("PUBLICtwin", "PUBLICloose")] {
        let mut note = Note::new("");
        note.handle = some(handle);
        note.gramps_id = some(handle);
        let link = StyledTextTag::new(
            StyledTextTagType::from_value(StyledTextTagType::LINK),
            Some(StyleValue::Str(format!("gramps://Note/handle/{other}"))),
            vec![(0, 4)],
        );
        note.text = StyledText::new(format!("{handle}text"), vec![link]);
        b.add(note);
    }

    b.event("PUBLICevent", EventType::OCCUPATION, 1830, "PUBLICplace");
    b.event("PUBLICmoved", EventType::RESIDENCE, 1831, "SECRETplace");
    b.event("PUBLICwedding", EventType::MARRIAGE, 1799, "PUBLICplace");
    b.event("SECRETevent", EventType::BURIAL, 1850, "PUBLICplace");

    let mut main = b.person(MAIN, 1800, "PUBLICkin");
    main.event_ref_list
        .extend(event_refs("person", "PUBLICevent"));
    main.event_ref_list.push(EventRef {
        r#ref: some("PUBLICmoved"),
        ..EventRef::default()
    });
    main.alternate_names = BOTH
        .map(|(who, private)| Name {
            private,
            ..name(&format!("{who}alias"), &format!("{who}aliasname"))
        })
        .to_vec();
    main.attribute_list = attributes("person");
    main.address_list = addresses("person");
    main.urls = urls("person");
    main.media_list = media_refs("person");
    main.note_list = notes();
    main.citation_list = citations();
    main.lds_ord_list = [
        ("PUBLICtemple", false, "OUTSIDEfamily"),
        ("SECRETtemple", true, "PUBLICfamily"),
        ("PUBLICtemple", false, "SECRETfamily"),
    ]
    .map(|(temple, private, family)| LdsOrd {
        private,
        temple: temple.to_owned(),
        famc: some(family),
        place: "SECRETplace".to_owned(),
        note_list: notes(),
        citation_list: citations(),
        ..LdsOrd::new()
    })
    .to_vec();
    main.person_ref_list = [
        ("PUBLICfather", "PUBLICrelation", false),
        ("PUBLICfather", "SECRETrelation", true),
        ("SECRETperson", "SECRETrelation", false),
        ("LIVINGperson", "LIVINGrelation", false),
        ("OUTSIDEperson", "OUTSIDErelation", false),
    ]
    .map(|(person, relation, private)| PersonRef {
        private,
        r#ref: some(person),
        rel: relation.to_owned(),
        note_list: notes(),
        citation_list: citations(),
    })
    .to_vec();
    main.parent_family_list = vec!["PUBLICfamily".to_owned(), "SECRETfamily".to_owned()];
    b.add(main);

    for (handle, born, surname) in [
        ("PUBLICfather", 1770, "PUBLICkin"),
        ("PUBLICmother", 1771, "PUBLICkin"),
    ] {
        let mut person = b.person(handle, born, surname);
        person.family_list = vec!["PUBLICfamily".to_owned(), "SECRETfamily".to_owned()];
        b.add(person);
    }
    for (handle, born) in [
        ("SECRETperson", 1801),
        ("LIVINGperson", 2015),
        ("OUTSIDEperson", 1802),
    ] {
        let who = handle.trim_end_matches("person");
        let mut person = b.person(handle, born, &format!("{who}surname"));
        person.attribute_list = attributes(handle);
        for attribute in &mut person.attribute_list {
            attribute.value = format!("{who}value");
        }
        person.parent_family_list = vec!["PUBLICfamily".to_owned()];
        if who == "OUTSIDE" {
            person.family_list = vec!["OUTSIDEfamily".to_owned()];
        }
        b.belongings(&mut person);
        b.add(person);
    }

    let child = |person: &str| ChildRef {
        r#ref: some(person),
        note_list: notes(),
        citation_list: citations(),
        ..ChildRef::default()
    };
    for (handle, private) in [("PUBLICfamily", false), ("SECRETfamily", true)] {
        b.add(Family {
            handle: some(handle),
            gramps_id: some(handle),
            private,
            father_handle: some("PUBLICfather"),
            mother_handle: some("PUBLICmother"),
            child_ref_list: [MAIN].into_iter().chain(hidden_people).map(child).collect(),
            event_ref_list: event_refs(handle, "PUBLICwedding"),
            attribute_list: attributes(handle),
            media_list: media_refs(handle),
            note_list: notes(),
            citation_list: citations(),
            ..Family::new()
        });
    }
    b.add(Family {
        handle: some("OUTSIDEfamily"),
        gramps_id: some("OUTSIDEfamily"),
        father_handle: some("OUTSIDEperson"),
        ..Family::new()
    });

    let Builder { mut db, mut txn } = b;
    db.transaction_commit(&mut txn).unwrap();
    db.set_default_person_handle(Some(home));
    // The groups of the surnames: of the kin, of an alternate name of each reader, and of each hidden person.
    for surname in [
        "PUBLICkin",
        "PUBLICaliasname",
        "SECRETaliasname",
        "SECRETsurname",
        "LIVINGsurname",
        "OUTSIDEsurname",
    ] {
        db.set_name_group_mapping(surname, Some(&format!("{surname}group")));
    }
    let marks = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
    db.bookmarks.bookmarks = marks(&[&[MAIN], &hidden_people[..]].concat());
    db.family_bookmarks.bookmarks = marks(&["PUBLICfamily", "SECRETfamily", "OUTSIDEfamily"]);
    db.event_bookmarks.bookmarks = marks(&["PUBLICevent", "SECRETevent"]);
    db.place_bookmarks.bookmarks = marks(&["PUBLICplace", "SECRETplace"]);
    db.source_bookmarks.bookmarks = marks(&["PUBLICsource", "SECRETsource"]);
    db.citation_bookmarks.bookmarks = citations();
    db.repo_bookmarks.bookmarks = marks(&["PUBLICrepository", "SECRETrepository"]);
    db.media_bookmarks.bookmarks = marks(&["PUBLICmedia", "SECRETmedia"]);
    db.note_bookmarks.bookmarks = notes();
    db
}

/// The words of `text` that start with `who`.
fn words(text: &str, who: &str) -> BTreeSet<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| word.starts_with(who))
        .map(str::to_owned)
        .collect()
}

/// What each `start` is followed by in `text`, up to `end`.
fn values<'a>(text: &'a str, start: &str, end: char) -> BTreeSet<&'a str> {
    text.split(start)
        .skip(1)
        .filter_map(|rest| rest.split(end).next())
        .collect()
}

/// The references of a file to records it does not have.
fn dangling(text: &str, format: ExportFormat) -> Vec<String> {
    let (defined, used) = match format {
        ExportFormat::GrampsXml => {
            let mut used = values(text, " hlink=\"_", '"');
            used.extend(values(text, " home=\"_", '"'));
            used.extend(values(text, "gramps://Person/handle/", '"'));
            (values(text, " handle=\"_", '"'), used)
        }
        ExportFormat::Gedcom => {
            let pointer = |line: &'_ str| {
                let (_, rest) = line.split_once(" @")?;
                let (id, _) = rest.split_once('@')?;
                Some(id.to_owned())
            };
            let (records, lines): (Vec<_>, Vec<_>) =
                text.lines().partition(|line| line.starts_with("0 @"));
            let defined: BTreeSet<_> = records.into_iter().filter_map(pointer).collect();
            return lines
                .into_iter()
                .filter(|line| pointer(line).is_some_and(|id| !defined.contains(&id)))
                .map(str::to_owned)
                .collect();
        }
    };
    used.difference(&defined).map(|h| (*h).to_owned()).collect()
}

/// Export the tree whose home person is `home` with `choice`, in both formats, and check that no `hidden` word is in the file, that no reference points to a missing record, and that every public word of the whole tree's export is still there. The words of `kept` are hidden by another filter than the choice's: they must be there.
fn check(tag: &str, home: &str, choice: &ExportChoice, hidden: &[&str], kept: &[&str]) {
    let dir = TempDir::new(tag);
    let db = tree(home);
    let mut problems = Vec::new();
    for (format, file) in [
        (ExportFormat::GrampsXml, "out.gramps"),
        (ExportFormat::Gedcom, "out.ged"),
    ] {
        let write = |choice: ExportChoice| {
            let choice = ExportChoice {
                format,
                compress: false,
                ..choice
            };
            exchange::export_tree(&db, &dir.file(file), &choice, &mut NoUser)?;
            Ok::<_, Vec<String>>(std::fs::read_to_string(dir.file(file)).unwrap())
        };
        let whole = write(ExportChoice {
            content: Content::Whole,
            hide_living: false,
            private: false,
            ..choice.clone()
        })
        .unwrap();
        let filtered = match write(choice.clone()) {
            Ok(filtered) => filtered,
            Err(errors) => {
                problems.push(format!("{format:?}: {errors:?}"));
                continue;
            }
        };
        for who in ["PUBLIC", "SECRET", "LIVING", "OUTSIDE"] {
            // The check cannot pass on a tree that has nothing to hide or to keep.
            let all = words(&whole, who);
            assert!(
                all.len() > 2,
                "{format:?}: {who} in the whole tree: {all:?}"
            );
            let written = words(&filtered, who);
            if hidden.contains(&who) {
                if !written.is_empty() {
                    problems.push(format!("{format:?}: hidden but written: {written:?}"));
                }
            } else if who == "PUBLIC" || kept.contains(&who) {
                let lost: Vec<_> = all.difference(&written).collect();
                if !lost.is_empty() {
                    problems.push(format!("{format:?}: lost: {lost:?}"));
                }
            }
        }
        let dangling = dangling(&filtered, format);
        if !dangling.is_empty() {
            problems.push(format!("{format:?}: references to nothing: {dangling:?}"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

fn choice() -> ExportChoice {
    ExportChoice {
        content: Content::Whole,
        hide_living: false,
        private: false,
        ..ExportChoice::default()
    }
}

// `PrivateProxyDb`: the private records, and the private parts of the public ones.
#[test]
fn private_data_is_not_exported() {
    let choice = ExportChoice {
        private: true,
        ..choice()
    };
    check(
        "privacy-private",
        "SECRETperson",
        &choice,
        &["SECRET"],
        &["LIVING", "OUTSIDE"],
    );
}

// `LivingProxyDb`, `MODE_EXCLUDE_ALL`: the living people, and the references to them.
#[test]
fn living_people_are_not_exported() {
    let choice = ExportChoice {
        hide_living: true,
        ..choice()
    };
    check(
        "privacy-living",
        "LIVINGperson",
        &choice,
        &["LIVING"],
        &["SECRET", "OUTSIDE"],
    );
}

// `FilterProxyDb` with the ancestors of the home person: the other people, and the references to them.
#[test]
fn people_outside_the_ancestors_are_not_exported() {
    let choice = ExportChoice {
        content: Content::Ancestors(MAIN.to_owned()),
        ..choice()
    };
    check(
        "privacy-ancestors",
        "OUTSIDEperson",
        &choice,
        &["LIVING", "OUTSIDE"],
        &[],
    );
}

// `FilterProxyDb` with a custom filter of the user, which keeps the same people.
#[test]
fn people_outside_a_custom_filter_are_not_exported() {
    let dir = TempDir::new("privacy-custom-filter");
    let list = FilterList::new(&dir.file("custom_filters.xml").to_string_lossy());
    let mut filter = GenericFilter::new(Namespace::Person);
    filter.set_name("Kin");
    filter.add_rule(
        saga_calc::filters::rules::person::searchname::CLASS.new_rule(
            vec!["PUBLICkin".to_owned()],
            false,
            false,
        ),
    );
    list.add(Namespace::Person.name(), Arc::new(filter));
    saga_calc::filters::set_custom_filters(Some(Arc::new(list)));
    let choice = ExportChoice {
        content: Content::Filter("Kin".to_owned()),
        ..choice()
    };
    check(
        "privacy-custom",
        "OUTSIDEperson",
        &choice,
        &["LIVING", "OUTSIDE"],
        &[],
    );
}

#[test]
fn private_data_and_living_people_are_not_exported() {
    let choice = ExportChoice {
        private: true,
        hide_living: true,
        ..choice()
    };
    check(
        "privacy-private-living",
        "LIVINGperson",
        &choice,
        &["SECRET", "LIVING"],
        &["OUTSIDE"],
    );
}

#[test]
fn the_three_filters_together() {
    let choice = ExportChoice {
        private: true,
        hide_living: true,
        content: Content::Ancestors(MAIN.to_owned()),
        ..choice()
    };
    check(
        "privacy-all",
        "SECRETperson",
        &choice,
        &["SECRET", "LIVING", "OUTSIDE"],
        &[],
    );
}

// What is still shown keeps its bookmark and its place as the home person.
#[test]
fn the_home_person_and_bookmarks_shown_are_kept() {
    let dir = TempDir::new("privacy-bookmarks");
    let choice = ExportChoice {
        private: true,
        hide_living: true,
        compress: false,
        ..choice()
    };
    let path = dir.file("out.gramps");
    exchange::export_tree(&tree(MAIN), &path, &choice, &mut NoUser).unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains("<people home=\"_PUBLICmain\">"));
    for (target, handle) in [
        ("person", MAIN),
        ("person", "OUTSIDEperson"),
        ("family", "PUBLICfamily"),
        ("event", "PUBLICevent"),
        ("place", "PUBLICplace"),
        ("source", "PUBLICsource"),
        ("citation", "PUBLICcitation"),
        ("repository", "PUBLICrepository"),
        ("media", "PUBLICmedia"),
        ("note", "PUBLICnote"),
    ] {
        let line = format!("<bookmark target=\"{target}\" hlink=\"_{handle}\"/>");
        assert!(text.contains(&line), "{line}");
    }
}
