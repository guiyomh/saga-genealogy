//! What the filters of the lists and of the reports keep: the examples of `docs/specs/examples/filters.toml`, which the user reads. The specification is `docs/specs/filtrer.md`.

mod common;
#[path = "../../saga-usecases/tests/common/invented.rs"]
#[allow(dead_code)]
mod invented;

use std::collections::HashSet;

use common::TempDir;
use invented::{dated, label, name_text, named, tables, texts, tree};
use saga_app::media::media_list::MediaList;
use saga_app::media::thumbnails::Thumbnails;
use saga_app::places::place_list::PlaceList;
use saga_app::records::event_list::EventList;
use saga_app::records::list::model::ListModel;
use saga_app::records::list::state::{ListState, UNTAGGED};
use saga_app::records::note_list::NoteList;
use saga_app::records::source_list::{self, SourceList};
use saga_db::dbconst::ObjKey;
use saga_db::{DbGeneric, DbObject, DbTxn};
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::place::Place;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::repo::Repository;
use saga_model::repotype::RepositoryType;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::tag::Tag;
use toml::{Table, Value};

const EXAMPLES: &str = include_str!("../../../docs/specs/examples/filters.toml");

fn known(example: &Table, keys: &[&str]) {
    for key in example.keys() {
        assert!(keys.contains(&key.as_str()), "unknown key {key}");
    }
}

fn text(about: &Table, key: &str) -> String {
    texts(about, key).concat()
}

/// The records beside the people, written in the tree. Their handle and number are "R1", "R2"…
struct Records {
    db: DbGeneric,
    txn: DbTxn,
    count: usize,
    tags: Vec<(String, String)>,
}

impl Records {
    fn id(&mut self) -> Option<String> {
        self.count += 1;
        Some(format!("R{}", self.count))
    }

    fn add<T: DbObject>(&mut self, mut object: T) {
        self.db.commit(&mut object, &mut self.txn, None);
    }

    /// The tag of a record: one for the same name.
    fn tag(&mut self, about: &Table) -> Vec<String> {
        let name = text(about, "tag");
        if name.is_empty() {
            return Vec::new();
        }
        if let Some((_, handle)) = self.tags.iter().find(|(tag, _)| *tag == name) {
            return vec![handle.clone()];
        }
        let handle = self.id();
        self.add(Tag {
            handle: handle.clone(),
            name: name.clone(),
            ..Tag::default()
        });
        self.tags
            .extend(handle.clone().map(|handle| (name, handle)));
        handle.into_iter().collect()
    }

    fn all(&mut self, file: &Table) {
        let mut places: Vec<(String, Option<String>)> = Vec::new();
        for about in tables(file, "place") {
            known(
                &about,
                &["name", "id", "within", "type", "coordinates", "code"],
            );
            let id = self.id();
            let number = texts(&about, "id").first().map(|id| (*id).to_owned());
            let mut place = Place {
                handle: id.clone(),
                saga_id: number.or(id),
                title: text(&about, "name"),
                code: text(&about, "code"),
                place_type: PlaceType::from_string(&text(&about, "type")),
                ..Place::new()
            };
            place.name.value = text(&about, "name");
            if let [lat, long] = texts(&about, "coordinates")[..] {
                (place.lat, place.long) = (lat.to_owned(), long.to_owned());
            }
            for around in texts(&about, "within") {
                let around = places.iter().find(|(name, _)| name == around);
                place.placeref_list.push(PlaceRef {
                    r#ref: around.expect("a place before this one").1.clone(),
                    ..PlaceRef::new()
                });
            }
            places.push((text(&about, "name"), place.handle.clone()));
            self.add(place);
        }
        for about in tables(file, "repository") {
            known(&about, &["name", "type"]);
            let id = self.id();
            self.add(Repository {
                handle: id.clone(),
                saga_id: id,
                name: text(&about, "name"),
                r#type: RepositoryType::from_string(&text(&about, "type")),
                ..Repository::default()
            });
        }
        for about in tables(file, "source") {
            known(&about, &["title", "author", "page", "tag"]);
            let (id, tag_list) = (self.id(), self.tag(&about));
            self.add(Source {
                handle: id.clone(),
                saga_id: id.clone(),
                title: text(&about, "title"),
                author: text(&about, "author"),
                tag_list,
                ..Source::new()
            });
            // A page is that of a citation.
            if about.contains_key("page") {
                let own = self.id();
                self.add(Citation {
                    handle: own.clone(),
                    saga_id: own,
                    source_handle: id,
                    page: text(&about, "page"),
                    ..Citation::new()
                });
            }
        }
        for about in tables(file, "note") {
            known(&about, &["text", "type", "tag"]);
            let mut note = Note::new(&text(&about, "text"));
            note.handle = self.id();
            note.saga_id = note.handle.clone();
            note.r#type = NoteType::from_string(&text(&about, "type"));
            note.tag_list = self.tag(&about);
            self.add(note);
        }
        for about in tables(file, "media") {
            known(&about, &["title", "path", "type", "date", "of", "tag"]);
            let (id, tag_list) = (self.id(), self.tag(&about));
            let date = texts(&about, "date");
            self.add(Media {
                handle: id.clone(),
                saga_id: id.clone(),
                desc: text(&about, "title"),
                path: text(&about, "path"),
                mime: text(&about, "type"),
                date: date.first().map(|date| dated(date)).unwrap_or_default(),
                tag_list,
                ..Media::default()
            });
            for who in texts(&about, "of") {
                let person = named(&self.db, who);
                let mut person = self.db.get_person_from_handle(&person).unwrap();
                person.media_list.push(MediaRef {
                    r#ref: id.clone(),
                    ..MediaRef::default()
                });
                self.add(person);
            }
        }
    }
}

/// The examples, and the tree they filter.
fn examples() -> (Table, DbGeneric) {
    saga_app::i18n::init_language("en_US");
    let file: Table = EXAMPLES.parse().expect("the examples are TOML");
    assert_eq!(file.len(), 8, "six kinds of records, list and report");
    let mut db = tree(&tables(&file, "person"));
    let txn = db.transaction_begin("", true);
    let mut records = Records {
        db,
        txn,
        count: 0,
        tags: Vec::new(),
    };
    records.all(&file);
    records.db.transaction_commit(&mut records.txn).unwrap();
    (file, records.db)
}

/// The list of a screen.
fn screen(name: &str, dir: &TempDir) -> Box<dyn ListModel> {
    let tab = |mut model: Box<dyn ListModel>, tab| {
        model.set_tab(tab);
        model
    };
    let sources = |at| tab(Box::<SourceList>::default(), at);
    match name {
        "events" => Box::new(EventList),
        "places as a tree" => tab(Box::<PlaceList>::default(), 0),
        "places" => tab(Box::<PlaceList>::default(), 1),
        "sources as a tree" => sources(source_list::HIERARCHY),
        "sources" => sources(source_list::SOURCES),
        "citations" => sources(source_list::CITATIONS),
        "repositories" => sources(source_list::REPOSITORIES),
        "notes" => Box::new(NoteList),
        "media" => Box::new(MediaList::new(Thumbnails::new(dir.file("thumbs")))),
        other => panic!("no screen {other}"),
    }
}

/// A record as the examples write it, without its kind.
fn short(db: &DbGeneric, key: ObjKey, handle: &str) -> String {
    match key {
        ObjKey::Repository => db.get_repository_from_handle(handle).unwrap().name,
        ObjKey::Media => db.get_media_from_handle(handle).unwrap().desc,
        _ => {
            let label = label(db, key, handle);
            label.split_once(' ').expect("a kind").1.to_owned()
        }
    }
}

/// What differs from the example, with what Saga gives written as the example writes it.
fn differs(example: &Table, key: &str, found: &[String]) -> Option<String> {
    let found: Vec<&str> = found.iter().map(String::as_str).collect();
    assert!(example.contains_key(key), "{}", example["name"]);
    (texts(example, key) != found).then(|| format!("{}\n{key} = {found:?}", example["name"]))
}

#[test]
fn each_list_shows_what_is_expected() {
    let (file, db) = examples();
    let dir = TempDir::new("filter-examples");
    let mut wrong = Vec::new();
    for example in tables(&file, "list") {
        let keys = ["name", "screen", "filter", "text", "tags", "rules", "shows"];
        known(&example, &keys);
        let place = texts(&example, "screen")[0];
        let mut model = screen(place, &dir);
        let mut state = ListState::default();
        state.set_rows(model.load(&db), model.hierarchy());
        for filter in texts(&example, "filter") {
            // The count that follows some of the names is not part of them.
            let named = |label: &String| label.starts_with(filter);
            let at = model.filters().iter().position(named);
            state.set_filter(at.unwrap_or_else(|| panic!("no filter {filter}")));
        }
        state.set_text(&text(&example, "text"));
        let tag = |name: &str| match name {
            "Without a tag" => UNTAGGED.to_owned(),
            name => {
                let tag = model.tags().iter().find(|tag| tag.name == name);
                tag.expect("a tag").handle.clone()
            }
        };
        state.set_tags(texts(&example, "tags").into_iter().map(tag).collect());
        if let Some(rules) = example.get("rules").and_then(Value::as_table) {
            let fields = model.rule_fields();
            let rule = |(field, text): (&String, &Value)| {
                let at = fields.iter().position(|known| known == field);
                let at = at.unwrap_or_else(|| panic!("no field {field} in {fields:?}"));
                (at, text.as_str().unwrap().to_owned())
            };
            let rules: Vec<(usize, String)> = rules.iter().map(rule).collect();
            let filter = model.rule_filter(&rules).expect("a filter");
            let kept = filter.apply(&db, None, false).unwrap();
            state.set_keep(Some(kept.into_iter().collect::<HashSet<_>>()));
        }
        let shown = state.visible.iter().map(|&at| &state.rows[at]);
        let mut found: Vec<String> = shown
            .map(|row| match row.group {
                true => row.text(0).to_owned(),
                false => short(&db, row.kind.unwrap_or(model.key()), &row.handle),
            })
            .collect();
        if !model.hierarchy() {
            found.sort();
        }
        wrong.extend(differs(&example, "shows", &found));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn each_report_takes_the_people_expected() {
    let (file, db) = examples();
    let mut wrong = Vec::new();
    for example in tables(&file, "report") {
        known(&example, &["name", "choice", "of", "keeps"]);
        let person = named(&db, &text(&example, "of"));
        let person = db.get_person_from_handle(&person).unwrap();
        let id = person.saga_id.unwrap();
        let choices = saga_reports::report::utils::get_person_filters(Some(("SOMEONE", &id)), true);
        let choice = text(&example, "choice");
        let choice = choice.trim_end_matches(" alone").replace("%s", "SOMEONE");
        let filter = choices.iter().find(|filter| filter.get_name() == choice);
        let filter = filter.unwrap_or_else(|| panic!("no choice {choice}"));
        let kept = filter.apply(&db, None, false).unwrap();
        let mut found: Vec<String> = kept
            .iter()
            .map(|handle| name_text(&db.get_person_from_handle(handle).unwrap().primary_name))
            .collect();
        found.sort();
        wrong.extend(differs(&example, "keeps", &found));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
