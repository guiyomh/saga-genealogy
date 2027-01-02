//! The notes and the other names an assistant adds (`saga_cli::mcp`, `docs/specs/assistant-ia-notes-et-noms.md`), on two invented people.

use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::channel;

use saga_cli::mcp::{Shown, serve};
use saga_db::changes::Change;
use saga_db::{DbError, DbGeneric, recentfiles};
use saga_model::SagaType;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::src::Source;
use saga_model::surname::Surname;
use saga_net::assistant::{Door, Proposal, Saved};
use saga_usecases::tree;
use serde_json::{Value, json};

const PUBLIC: Shown = Shown {
    living: false,
    private: false,
};
const ALL: Shown = Shown {
    living: true,
    private: true,
};

fn name(given: &str, surname: &str) -> Name {
    Name {
        first_name: given.to_owned(),
        surname_list: vec![Surname {
            surname: surname.to_owned(),
            primary: true,
            ..Surname::new()
        }],
        ..Name::new()
    }
}

/// Louise Garnier, dead in 1880, has a public note, a private one and a private alias; Paul Garnier, born in 2015, is living. C1 is a citation, C2 a private one. The handles are the IDs.
fn fill(db: &mut DbGeneric) -> Result<(), DbError> {
    db.with_txn("fill", |db, trans| {
        for (id, private) in [("C1", false), ("C2", true)] {
            let mut source = Source {
                title: format!("Registre {id}"),
                ..Source::default()
            };
            let mut citation = Citation {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                source_handle: Some(db.add(&mut source, trans, true)?),
                page: "vue 12".to_owned(),
                private,
                ..Citation::new()
            };
            db.add(&mut citation, trans, true)?;
        }
        for (id, text, private) in [
            ("N1", "Elle tenait une auberge.", false),
            ("N2", "Une note cachée.", true),
        ] {
            let mut note = Note {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                private,
                ..Note::default()
            };
            note.set(text);
            db.add(&mut note, trans, true)?;
        }
        for (id, kind, year) in [
            ("DEATH", EventType::DEATH, 1880),
            ("BIRTH", EventType::BIRTH, 2015),
        ] {
            let mut event = Event {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                r#type: EventType::from_value(kind),
                ..Event::default()
            };
            event.date.set_yr_mon_day(year, 1, 1, None).unwrap();
            db.add(&mut event, trans, true)?;
        }
        let event_ref = |id: &str| EventRef {
            r#ref: Some(id.to_owned()),
            ..EventRef::default()
        };
        let mut louise = Person {
            handle: Some("LOUISE".to_owned()),
            saga_id: Some("LOUISE".to_owned()),
            gender: Person::FEMALE,
            primary_name: name("Louise", "Garnier"),
            note_list: vec!["N1".to_owned(), "N2".to_owned()],
            ..Person::new()
        };
        louise.alternate_names.push(Name {
            private: true,
            r#type: NameType::from_value(NameType::AKA),
            ..name("Louison", "Cachée")
        });
        louise.set_death_ref(Some(event_ref("DEATH")));
        db.add(&mut louise, trans, true)?;
        let mut paul = Person {
            handle: Some("PAUL".to_owned()),
            saga_id: Some("PAUL".to_owned()),
            gender: Person::MALE,
            primary_name: name("Paul", "Garnier"),
            ..Person::new()
        };
        paul.set_birth_ref(Some(event_ref("BIRTH")));
        db.add(&mut paul, trans, true)?;
        Ok(())
    })
}

struct Session {
    dir: PathBuf,
}

impl Session {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-notes-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        recentfiles::set_path_override(Some(dir.join("recent-files.json")));
        let session = Session { dir };
        tree::create(&session.tree()).unwrap();
        session.within(|db| fill(db).unwrap());
        session
    }

    fn tree(&self) -> PathBuf {
        self.dir.join("garnier.saga")
    }

    /// What `work` gives of the tree, opened as the application does.
    fn within<R>(&self, work: impl FnOnce(&mut DbGeneric) -> R) -> R {
        let mut opened = tree::open(&self.tree(), false).unwrap();
        let done = work(&mut opened.db);
        opened.db.close().unwrap();
        done
    }

    fn louise(&self) -> Person {
        self.within(|db| db.get_person_from_handle("LOUISE").unwrap())
    }

    fn talk(&self, shown: Shown, messages: &[Value]) -> Vec<Value> {
        let input: String = messages.iter().map(|m| format!("{m}\n")).collect();
        let mut out = Vec::new();
        let mut input = BufReader::new(input.as_bytes());
        serve(&self.tree(), shown, true, &mut input, &mut out).unwrap();
        let out = String::from_utf8(out).unwrap();
        out.lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap()["result"].take())
            .collect()
    }

    fn ask(&self, shown: Shown, name: &str, arguments: Value) -> Value {
        said(&self.talk(shown, &[call(name, arguments)])[0])
    }

    fn refused(&self, name: &str, arguments: Value) -> String {
        let result = self.talk(PUBLIC, &[call(name, arguments)]).remove(0);
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    }

    /// Prepare changes, and save them all at once: their texts, and the answer to the save.
    fn write(&self, changes: &[(&str, Value)]) -> (Vec<String>, Value) {
        let mut messages: Vec<Value> = changes
            .iter()
            .map(|(name, arguments)| call(name, arguments.clone()))
            .collect();
        let prepared: Vec<Value> = self.talk(PUBLIC, &messages).iter().map(said).collect();
        let accepted: Vec<Value> = prepared
            .iter()
            .map(|p| json!({"number": p["number"], "change": p["change"]}))
            .collect();
        messages.push(call("save_changes", json!({"changes": accepted})));
        let saved = self.talk(PUBLIC, &messages).pop().unwrap();
        let text = |p: &Value| p["change"].as_str().unwrap().to_owned();
        (prepared.iter().map(text).collect(), saved)
    }

    fn save(&self, name: &str, arguments: Value) -> String {
        let (mut texts, saved) = self.write(&[(name, arguments)]);
        said(&saved);
        texts.remove(0)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        recentfiles::set_path_override(None);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn call(name: &str, arguments: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": arguments}})
}

fn said(result: &Value) -> Value {
    assert_eq!(result["isError"], json!(false), "{result}");
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn note_on(class: &str, id: &str, text: &str) -> Value {
    json!({"to": {"class": class, "id": id}, "text": text})
}

/// A note is as the one written in Saga, with its paragraphs; those the person had stay, the private one too. The text to accept has all of it.
#[test]
fn a_note_is_added_to_a_person_and_to_an_event() {
    let s = Session::new("note");
    let long = format!(
        "Premier paragraphe. {}\n\nSecond paragraphe, la fin.",
        "Mot ".repeat(200)
    );
    for (class, id) in [("person", "LOUISE"), ("event", "DEATH")] {
        let text = s.save("add_note", note_on(class, id, &format!("  {long}\n")));
        assert!(text.contains("la fin."), "{text}");
        assert!(text.contains(&"Mot ".repeat(200)), "{text}");
    }
    let (louise, death) = s.within(|db| {
        let text = |h: &String| {
            let note = db.get_note_from_handle(h).unwrap();
            assert_eq!(note.get_type().value(), NoteType::GENERAL);
            note.get()
        };
        let louise = db.get_person_from_handle("LOUISE").unwrap();
        let death = db.get_event_from_handle("DEATH").unwrap();
        let all = |list: &[String]| list.iter().map(text).collect::<Vec<_>>();
        (all(&louise.note_list), all(&death.note_list))
    });
    assert_eq!(
        louise,
        ["Elle tenait une auberge.", "Une note cachée.", &long]
    );
    assert_eq!(death, [long]);
}

/// Without a type, a name is an alias; the name of the person stays, and the private alias too.
#[test]
fn another_name_is_added() {
    let s = Session::new("name");
    let text = s.save(
        "add_name",
        json!({"person": "LOUISE", "given": " Lisette ", "surname": "Garnier"}),
    );
    assert!(
        text.contains("Lisette") && text.contains("Also Known As"),
        "{text}"
    );
    let married = json!({"person": "LOUISE", "given": "Louise", "surname": "Aubry", "type": "married name", "date": "1845", "citations": ["C1"]});
    let text = s.save("add_name", married);
    for said in ["Aubry", "Married Name", "1845", "C1", "Registre C1"] {
        assert!(text.contains(said), "{said}: {text}");
    }

    let louise = s.louise();
    assert_eq!(louise.primary_name.first_name, "Louise");
    let names: Vec<(&str, i32)> = louise
        .alternate_names
        .iter()
        .map(|n| (n.first_name.as_str(), n.get_type().value()))
        .collect();
    assert_eq!(
        names,
        [
            ("Louison", NameType::AKA),
            ("Lisette", NameType::AKA),
            ("Louise", NameType::MARRIED)
        ]
    );
    assert_eq!(louise.alternate_names[2].citation_list, ["C1"]);

    let read = s.ask(PUBLIC, "get_person", json!({"id": "LOUISE"}));
    let names = read["other_names"].as_array().unwrap();
    assert_eq!(names.len(), 2, "{read}");
    assert_eq!(names[0]["type"], json!("Also Known As"));
    assert_eq!(names[1]["type"], json!("Married Name"));
    assert_eq!(names[1]["date"], json!("1845"));
    assert_eq!(names[1]["citations"][0]["id"], json!("C1"));
}

#[test]
fn what_makes_no_sense_is_refused() {
    let s = Session::new("refused");
    let before = std::fs::read(s.tree()).unwrap();
    let name = |more: Value| {
        let mut all = json!({"person": "LOUISE"});
        for (key, value) in more.as_object().unwrap() {
            all[key] = value.clone();
        }
        ("add_name", all)
    };
    for ((tool, arguments), why) in [
        (
            ("add_note", note_on("person", "LOUISE", " \n ")),
            "Give “text”",
        ),
        (
            (
                "add_note",
                note_on("person", "LOUISE", "Elle tenait une auberge."),
            ),
            "has this note already",
        ),
        (
            ("add_note", note_on("citation", "C1", "Note")),
            "a person or an event",
        ),
        (("add_note", note_on("person", "PAUL", "Note")), "No person"),
        (("add_note", note_on("event", "BIRTH", "Note")), "No event"),
        (name(json!({"given": " "})), "a given name or a surname"),
        (
            name(json!({"given": "Lise", "date": "le jour d'après"})),
            "is not understood",
        ),
        (
            name(json!({"given": "Lise", "type": "sobriquet"})),
            "Married Name",
        ),
        (
            name(json!({"given": "louise", "surname": "GARNIER"})),
            "has this name already",
        ),
        (
            name(json!({"given": "Lise", "citations": ["C2"]})),
            "No citation",
        ),
        (
            name(json!({"given": "Lise", "citations": "C1"})),
            "is a list",
        ),
        (
            ("add_name", json!({"person": "PAUL", "given": "Popaul"})),
            "No person",
        ),
    ] {
        let refusal = s.refused(tool, arguments);
        assert!(refusal.contains(why), "{why}: {refusal}");
    }
    assert_eq!(std::fs::read(s.tree()).unwrap(), before);
}

/// Who does not see a private note or name is not told that it is there, and may write the same.
#[test]
fn what_is_private_is_not_told() {
    let s = Session::new("private");
    let note = s.save("add_note", note_on("person", "LOUISE", "Une note cachée."));
    assert!(!note.contains("already"), "{note}");
    s.save(
        "add_name",
        json!({"person": "LOUISE", "given": "Louison", "surname": "Cachée"}),
    );
    let louise = s.louise();
    assert_eq!(louise.note_list.len(), 3);
    assert_eq!(louise.alternate_names.len(), 2);
    let all = s.ask(ALL, "get_person", json!({"id": "LOUISE"}));
    assert_eq!(all["other_names"].as_array().unwrap().len(), 2);
}

/// Who sees the private records is told that the note or the name is there, as for the public ones.
#[test]
fn what_is_seen_is_not_added_again() {
    let s = Session::new("seen");
    let alias = json!({"person": "LOUISE", "given": "Louison", "surname": "Cachée"});
    for change in [
        call("add_note", note_on("person", "LOUISE", "Une note cachée.")),
        call("add_name", alias),
    ] {
        let result = s.talk(ALL, &[change]).remove(0);
        assert_eq!(result["isError"], json!(true), "{result}");
        assert!(result.to_string().contains("already"), "{result}");
    }
    let lise = json!({"person": "LOUISE", "given": "Lise"});
    s.save("add_name", lise.clone());
    let why = s.refused("add_name", lise);
    assert!(why.contains("has this name already"), "{why}");
}

/// The assistant is told what a note is for, and that a name cites its record.
#[test]
fn the_instructions_say_what_a_note_is_for() {
    let s = Session::new("instructions");
    let hello = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}});
    let told = s.talk(PUBLIC, &[hello])[0]["instructions"].to_string();
    for said in [
        "Write a note only for",
        "a dated fact is an event",
        "Another name cites the record",
    ] {
        assert!(told.contains(said), "{said}: {told}");
    }
}

/// The same name or note prepared twice is there once.
#[test]
fn the_same_is_not_saved_twice() {
    let s = Session::new("twice");
    for change in [
        ("add_name", json!({"person": "LOUISE", "given": "Lise"})),
        ("add_note", note_on("person", "LOUISE", "Une fois.")),
    ] {
        let (_, saved) = s.write(&[change.clone(), change]);
        assert_eq!(saved["isError"], json!(true));
        let why = saved["content"][0]["text"].as_str().unwrap();
        assert!(why.contains("already"), "{why}");
    }
    let louise = s.louise();
    assert_eq!(louise.alternate_names.len(), 2);
    assert_eq!(louise.note_list.len(), 3);
}

/// The Saga that has the tree open writes each change as one, and one Undo takes it back whole.
#[test]
fn a_note_and_a_name_are_saved_while_the_tree_is_open() {
    let s = Session::new("open");
    let (proposals, received) = channel::<Proposal>();
    let (ready, opened) = channel();
    let path = s.tree();
    let recent = s.dir.join("recent-files.json");
    let window = std::thread::spawn(move || {
        // The override is the thread's own.
        recentfiles::set_path_override(Some(recent));
        let mut open = tree::open(&path, false).unwrap();
        ready.send(()).unwrap();
        for proposal in received {
            assert!(proposal.take());
            for change in &proposal.changes {
                let change = Change::from_json(change).unwrap();
                saga_usecases::assistant::write(&mut open.db, &change).unwrap();
            }
            let written = proposal.changes.len();
            proposal.answer(Saved {
                written,
                refusal: None,
            });
        }
        let parts = |db: &DbGeneric| {
            let louise = db.get_person_from_handle("LOUISE").unwrap();
            let notes = db.get_number_of_notes();
            (louise.note_list.len(), notes, louise.alternate_names.len())
        };
        let mut seen = vec![parts(&open.db)];
        for _ in 0..2 {
            open.db.undo().unwrap();
            seen.push(parts(&open.db));
        }
        open.db.close().unwrap();
        seen
    });
    opened.recv().unwrap();
    let door = Door::open(&s.tree(), proposals).unwrap();
    let (_, saved) = s.write(&[
        ("add_note", note_on("person", "LOUISE", "Une note.")),
        ("add_name", json!({"person": "LOUISE", "given": "Lise"})),
    ]);
    said(&saved);
    drop(door);
    assert_eq!(window.join().unwrap(), [(3, 3, 2), (3, 3, 1), (2, 2, 1)]);
}
