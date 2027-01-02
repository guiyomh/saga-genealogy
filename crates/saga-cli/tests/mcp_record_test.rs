//! Whether a citation is the record of an event or only mentions it, said and read by an assistant (`saga_cli::mcp`, `docs/specs/source-ou-acte.md`), on an invented family: one marriage record tells two births and three deaths.

use std::io::BufReader;
use std::path::PathBuf;
use std::sync::mpsc::channel;

use saga_cli::mcp::{Shown, serve};
use saga_db::changes::Change;
use saga_db::{DbError, DbGeneric, recentfiles};
use saga_model::SagaType;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::{Gender, Person};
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
/// The events the marriage record only mentions.
const TOLD: [&str; 5] = ["BLOUISE", "BJULES", "DGEORGES", "DROSE", "DPIERRE"];

fn event_ref(handle: &str) -> EventRef {
    EventRef {
        r#ref: Some(handle.to_owned()),
        ..EventRef::default()
    }
}

/// Louise and Jules, married in 1845; her parents Georges and Rose, his father Pierre and his mother Anne. The marriage has its citation, C1; C2 is of a register that proves nothing yet, and C3 is private. The handles are the IDs.
fn fill(db: &mut DbGeneric) -> Result<(), DbError> {
    db.with_txn("fill", |db, trans| {
        for (id, private) in [("C1", false), ("C2", false), ("C3", true)] {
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
        for (id, kind, year) in [
            ("BLOUISE", EventType::BIRTH, 1818),
            ("BJULES", EventType::BIRTH, 1815),
            ("DGEORGES", EventType::DEATH, 1840),
            ("DROSE", EventType::DEATH, 1841),
            ("DPIERRE", EventType::DEATH, 1842),
            ("MARRIAGE", EventType::MARRIAGE, 1845),
            ("CENSUS", EventType::CENSUS, 1846),
        ] {
            let mut event = Event {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                r#type: EventType::from_value(kind),
                ..Event::default()
            };
            event.date.set_yr_mon_day(year, 1, 1, None).unwrap();
            if id == "MARRIAGE" {
                event.citation_list.push("C1".to_owned());
            }
            db.add(&mut event, trans, true)?;
        }
        let (man, woman) = (Person::MALE, Person::FEMALE);
        let people: [(&str, &str, Gender, Option<&str>, &str); 6] = [
            ("LOUISE", "Garnier", woman, Some("F2"), "F1"),
            ("JULES", "Aubry", man, Some("F3"), "F1"),
            ("GEORGES", "Garnier", man, None, "F2"),
            ("ROSE", "Petit", woman, None, "F2"),
            ("PIERRE", "Aubry", man, None, "F3"),
            ("ANNE", "Girard", woman, None, "F3"),
        ];
        for (id, last, gender, parents, own) in people {
            let mut person = Person {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                gender,
                ..Person::new()
            };
            person.primary_name.first_name = id.to_owned();
            let mut surname = Surname::new();
            surname.surname = last.to_owned();
            person.primary_name.surname_list = vec![surname];
            for told in TOLD.iter().filter(|told| told[1..] == *id) {
                if told.starts_with('B') {
                    person.set_birth_ref(Some(event_ref(told)));
                } else {
                    person.set_death_ref(Some(event_ref(told)));
                }
            }
            if id == "LOUISE" {
                person.event_ref_list.push(event_ref("CENSUS"));
            }
            person.parent_family_list = parents.into_iter().map(str::to_owned).collect();
            person.family_list = vec![own.to_owned()];
            db.add(&mut person, trans, true)?;
        }
        for (id, father, mother, child) in [
            ("F1", "JULES", "LOUISE", None),
            ("F2", "GEORGES", "ROSE", Some("LOUISE")),
            ("F3", "PIERRE", "ANNE", Some("JULES")),
        ] {
            let mut family = Family {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                father_handle: Some(father.to_owned()),
                mother_handle: Some(mother.to_owned()),
                ..Family::new()
            };
            family.child_ref_list.extend(child.map(|child| ChildRef {
                r#ref: Some(child.to_owned()),
                ..ChildRef::default()
            }));
            if id == "F1" {
                family.event_ref_list.push(event_ref("MARRIAGE"));
            }
            db.add(&mut family, trans, true)?;
        }
        Ok(())
    })
}

struct Session {
    dir: PathBuf,
}

impl Session {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-record-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        recentfiles::set_path_override(Some(dir.join("recent-files.json")));
        let session = Session { dir };
        tree::create(&session.tree()).unwrap();
        let mut opened = tree::open(&session.tree(), false).unwrap();
        fill(&mut opened.db).unwrap();
        opened.db.set_default_person_handle(Some("LOUISE"));
        opened.db.close().unwrap();
        session
    }

    fn tree(&self) -> PathBuf {
        self.dir.join("garnier.saga")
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

    fn event(&self, shown: Shown, id: &str) -> Value {
        self.ask(shown, "get_event", json!({"id": id}))
    }

    fn refused(&self, name: &str, arguments: Value) -> String {
        let result = self.talk(PUBLIC, &[call(name, arguments)]).remove(0);
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    }

    /// Prepare one change and save it: its text, and the ID of what it added or changed.
    fn save(&self, name: &str, arguments: Value) -> (String, String) {
        let prepare = call(name, arguments);
        let prepared = said(&self.talk(PUBLIC, std::slice::from_ref(&prepare))[0]);
        let change = json!({"number": prepared["number"], "change": prepared["change"]});
        let accept = call("save_changes", json!({"changes": [change]}));
        let saved = said(&self.talk(PUBLIC, &[prepare, accept])[1]);
        let text = prepared["change"].as_str().unwrap().to_owned();
        (text, saved["saved"][0]["id"].as_str().unwrap().to_owned())
    }

    fn attach(&self, citation: &str, event: &str, is: bool) -> String {
        let what = json!({"class": "citation", "id": citation});
        let to = json!({"class": "event", "id": event});
        let change = json!({"what": what, "to": to, "is_the_record": is});
        self.save("attach", change).0
    }

    /// The records to find of Louise and her ancestors: "GEORGES death".
    fn to_find(&self) -> Vec<String> {
        let list = self.ask(PUBLIC, "list_todo", json!({"limit": 200}));
        let items = list["items"].as_array().unwrap().iter();
        let line = |item: &Value| {
            let record = item["record"].as_str()?;
            Some(format!("{} {record}", item["person"]["id"].as_str()?))
        };
        items.filter_map(line).collect()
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

/// The marriage record stays the record of the marriage, and the five others stay to be found, wherever the assistant reads them.
#[test]
fn a_record_that_only_mentions_events_finds_none_of_them() {
    let s = Session::new("mentions");
    let before = s.to_find();
    for event in TOLD {
        let text = s.attach("C1", event, false);
        assert!(
            text.contains("only mentions this event, is not its record"),
            "{text}"
        );
    }
    assert_eq!(s.to_find(), before);
    for event in TOLD {
        let event = s.event(PUBLIC, event);
        assert_eq!(event["record"], json!("only_mentioned"));
        assert_eq!(event["citations"][0]["is_the_record"], json!(false));
        assert!(event.get("attributes").is_none(), "{event}");
    }

    let family = s.ask(PUBLIC, "get_family", json!({"id": "F1"}));
    assert_eq!(family["events"][0]["record"], json!("found"));
    assert_eq!(
        family["events"][0]["citations"][0]["is_the_record"],
        json!(true)
    );
    let person = s.ask(PUBLIC, "get_person", json!({"id": "GEORGES"}));
    assert_eq!(person["events"][0]["record"], json!("only_mentioned"));
    let louise = s.ask(PUBLIC, "get_person", json!({"id": "LOUISE"}));
    let census = louise["events"].as_array().unwrap().iter();
    let census = census.clone().find(|e| e["id"] == "CENSUS").unwrap();
    assert!(census.get("record").is_none());

    let citation = s.ask(PUBLIC, "get_citation", json!({"id": "C1"}));
    let supports = citation["supports"].as_array().unwrap();
    assert_eq!(supports.len(), 6);
    for event in supports {
        assert_eq!(event["is_the_record"], json!(event["id"] == "MARRIAGE"));
    }
    let relatives = json!({"id": "LOUISE", "direction": "ancestors"});
    let relatives = s.ask(PUBLIC, "list_relatives", relatives);
    let georges = &relatives["people"][0];
    assert_eq!(georges["id"], json!("GEORGES"));
    assert_eq!(georges["death"]["record"], json!("only_mentioned"));
    assert_eq!(georges["death"]["citations"], json!(1));
}

/// What is attached wrongly is corrected, one event at a time, and taken back.
#[test]
fn a_mark_is_set_and_taken_back() {
    let s = Session::new("mark");
    let text = s.attach("C1", "DGEORGES", true);
    assert!(text.contains("is the record of this event"), "{text}");
    s.attach("C1", "DROSE", true);
    let found = |id: &str| s.event(PUBLIC, id)["record"].clone();

    let mark = |is: bool| json!({"citation": "C1", "event": "DROSE", "is_the_record": is});
    let (text, id) = s.save("mark_record", mark(false));
    assert_eq!(id, "DROSE");
    assert!(
        text.contains(
            "“is the record of this event” → “only mentions this event, is not its record”"
        ),
        "{text}"
    );
    assert_eq!(found("DROSE"), json!("only_mentioned"));
    assert_eq!(found("DGEORGES"), json!("found"));
    assert!(s.to_find().contains(&"ROSE death".to_owned()));
    let again = s.refused("mark_record", mark(false));
    assert!(again.contains("changes nothing"), "{again}");
    s.save("mark_record", mark(true));
    assert_eq!(found("DROSE"), json!("found"));

    // `attach` with another answer changes it too.
    let text = s.attach("C1", "DROSE", false);
    assert!(text.contains(" → "), "{text}");
    assert_eq!(found("DROSE"), json!("only_mentioned"));
    assert_eq!(s.event(PUBLIC, "DROSE")["citations"][1], Value::Null);
}

/// A new citation and a new event take the answer with them.
#[test]
fn what_is_added_says_whether_it_is_the_record() {
    let s = Session::new("added");
    let source = s.ask(PUBLIC, "search_sources", json!({"text": "C2"}))["items"][0]["id"].clone();
    let supports = json!([
        {"class": "event", "id": "DPIERRE", "is_the_record": true},
        {"class": "event", "id": "BJULES", "is_the_record": false},
        {"class": "event", "id": "CENSUS"},
        {"class": "person", "id": "ANNE"},
    ]);
    let new = json!({"source": source, "page": "vue 3", "supports": supports});
    let (text, id) = s.save("add_citation", new);
    assert!(text.contains("is the record of this event"), "{text}");
    assert!(text.contains("is not its record"), "{text}");
    let citation = s.ask(PUBLIC, "get_citation", json!({"id": id}));
    let supports = citation["supports"].as_array().unwrap().iter();
    let mut told: Vec<(&str, Option<bool>)> = supports
        .map(|o| (o["id"].as_str().unwrap(), o["is_the_record"].as_bool()))
        .collect();
    told.sort();
    assert_eq!(
        told,
        [
            ("ANNE", None),
            ("BJULES", Some(false)),
            ("CENSUS", None),
            ("DPIERRE", Some(true)),
        ]
    );

    let death = json!({
        "to": {"class": "person", "id": "ANNE"},
        "type": "Death",
        "date": "1844",
        "citations": [{"id": "C1", "is_the_record": false}, {"id": "C2", "is_the_record": true}],
    });
    let (text, id) = s.save("add_event", death);
    assert!(text.contains("is not its record"), "{text}");
    let event = s.event(PUBLIC, &id);
    let is = |i: usize| event["citations"][i]["is_the_record"].clone();
    assert_eq!((is(0), is(1)), (json!(false), json!(true)));
    assert_eq!(event["record"], json!("found"));
}

/// The answer cannot be forgotten, nor given where it means nothing.
#[test]
fn what_says_nothing_or_too_much_is_refused() {
    let s = Session::new("refused");
    let citation = json!({"class": "citation", "id": "C1"});
    let to = |id: &str| json!({"class": "event", "id": id});
    let said = |name: &str, change: Value, why: &str| {
        let text = s.refused(name, change);
        assert!(text.contains(why), "{text}");
    };
    let needed = "drawn up for this very event";
    said(
        "attach",
        json!({"what": citation, "to": to("BLOUISE")}),
        needed,
    );
    let source = s.ask(PUBLIC, "search_sources", json!({"text": "C2"}))["items"][0]["id"].clone();
    said(
        "add_citation",
        json!({"source": source, "supports": [to("BLOUISE")]}),
        needed,
    );
    let death = |citations: Value| json!({"to": {"class": "person", "id": "ANNE"}, "type": "Death", "citations": citations});
    said("add_event", death(json!([{"id": "C1"}])), needed);
    said(
        "add_event",
        death(json!(["C1"])),
        "a list of {id, is_the_record}",
    );
    said(
        "add_event",
        death(json!([{"id": "C1", "record": true}])),
        "no “record” here",
    );

    let useless = "and of nothing else";
    for to in [to("CENSUS"), json!({"class": "person", "id": "ANNE"})] {
        let change = json!({"what": citation, "to": to, "is_the_record": false});
        said("attach", change, useless);
    }
    let mark = |event: &str| json!({"citation": "C1", "event": event, "is_the_record": false});
    said("mark_record", mark("BLOUISE"), "use attach");
    let mut unsaid = mark("MARRIAGE");
    unsaid["is_the_record"] = Value::Null;
    said("mark_record", unsaid, "Give “is_the_record”");
    let hidden = json!({"citation": "C3", "event": "MARRIAGE", "is_the_record": false});
    said("mark_record", hidden, "C3");
}

/// A private record the assistant does not see is not told: no answer, rather than a false one.
#[test]
fn a_hidden_record_is_not_told() {
    let s = Session::new("hidden");
    s.attach("C1", "DGEORGES", false);
    let mut opened = tree::open(&s.tree(), false).unwrap();
    let db = &mut opened.db;
    let mut event = db.get_event_from_handle("DGEORGES").unwrap();
    event.citation_list.push("C3".to_owned());
    saga_usecases::edit::save_event(db, &mut event).unwrap();
    opened.db.close().unwrap();

    let event = s.event(PUBLIC, "DGEORGES");
    assert!(event.get("record").is_none(), "{event}");
    assert_eq!(event["citations"].as_array().unwrap().len(), 1);
    assert!(!event.to_string().contains("C3"));
    assert_eq!(s.event(ALL, "DGEORGES")["record"], json!("found"));

    // Private and only a mention: the answer is the same, and it is given.
    let mut opened = tree::open(&s.tree(), false).unwrap();
    saga_usecases::records::set_is_record(&mut opened.db, "DGEORGES", "C3", false).unwrap();
    opened.db.close().unwrap();
    let event = s.event(PUBLIC, "DGEORGES");
    assert_eq!(event["record"], json!("only_mentioned"));
    assert!(event.get("attributes").is_none(), "{event}");
}

/// The Saga that has the tree open writes the citation and its mark together: one Undo takes both back.
#[test]
fn the_mark_is_saved_while_the_tree_is_open() {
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
            let event = db.get_event_from_handle("DROSE").unwrap();
            (event.citation_list.len(), event.attribute_list.len())
        };
        let saved = parts(&open.db);
        open.db.undo().unwrap();
        let after = parts(&open.db);
        open.db.close().unwrap();
        (saved, after)
    });
    opened.recv().unwrap();
    let door = Door::open(&s.tree(), proposals).unwrap();
    s.attach("C1", "DROSE", false);
    drop(door);
    assert_eq!(window.join().unwrap(), ((1, 1), (0, 0)));
}

/// An older mark that is private does not make the text to accept say the opposite of what is saved, and a citation that only an attribute of an event has is not asked about.
#[test]
fn a_private_mark_does_not_change_the_answer() {
    use saga_model::attribute::{Attribute, AttributeRoot};
    use saga_model::srcattribute::SrcAttribute;
    use saga_model::srcattrtype::SrcAttributeType;

    let s = Session::new("private-mark");
    let mut opened = tree::open(&s.tree(), false).unwrap();
    let db = &mut opened.db;
    let mut citation = db.get_citation_from_handle("C2").unwrap();
    let mut mark = SrcAttribute::default();
    mark.set_type(SrcAttributeType::from_string("Pas l'acte"));
    mark.set_value("Acte de décès".to_owned());
    mark.private = true;
    citation.attribute_list.push(mark);
    saga_usecases::edit::save_citation(db, &mut citation).unwrap();
    let mut birth = db.get_event_from_handle("BLOUISE").unwrap();
    let mut about = Attribute::default();
    about.set_value("rousse".to_owned());
    about.citation_list.push("C2".to_owned());
    birth.attribute_list.push(about);
    saga_usecases::edit::save_event(db, &mut birth).unwrap();
    opened.db.close().unwrap();

    let text = s.attach("C2", "DGEORGES", false);
    assert!(text.contains("only mentions this event"), "{text}");
    for shown in [PUBLIC, ALL] {
        assert_eq!(
            s.event(shown, "DGEORGES")["record"],
            json!("only_mentioned")
        );
    }
    let supports = s.ask(PUBLIC, "get_citation", json!({"id": "C2"}))["supports"].take();
    let birth = supports.as_array().unwrap().iter();
    let birth = birth.clone().find(|o| o["id"] == "BLOUISE").unwrap();
    assert!(birth.get("is_the_record").is_none(), "{birth}");
}
