//! `list_todo`, and the changes of a task and of a search (`saga_cli::mcp`, `docs/specs/assistant-ia-a-faire.md`), on an invented family whose home person is alive.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;

use saga_calc::records::list::{Line, List, What, lines};
use saga_calc::records::score::{board, elsewhere};
use saga_calc::records::search::Owner;
use saga_calc::records::{Act, Level};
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
use saga_usecases::records::{self, Entry};
use saga_usecases::tree;
use serde_json::{Value, json};

const ALL: Shown = Shown {
    living: true,
    private: true,
};
const PUBLIC: Shown = Shown {
    living: false,
    private: false,
};

/// An event; `cited`: with a source, private when it says so.
fn event(db: &mut DbGeneric, id: &str, kind: i32, year: i64, cited: Option<bool>) -> EventRef {
    let mut event = Event {
        saga_id: Some(id.to_owned()),
        r#type: EventType::from_value(kind),
        ..Event::default()
    };
    event.date.set_yr_mon_day(year, 1, 1, None).unwrap();
    db.with_txn("event", |db, trans| {
        if let Some(private) = cited {
            let mut source = Source {
                title: format!("Registre {id}"),
                ..Source::default()
            };
            let mut citation = Citation {
                source_handle: Some(db.add(&mut source, trans, true)?),
                page: format!("vue {year}"),
                private,
                ..Citation::new()
            };
            let citation = db.add(&mut citation, trans, true)?;
            event.citation_list.push(citation);
        }
        db.add(&mut event, trans, true)
    })
    .unwrap();
    EventRef {
        r#ref: event.handle,
        ..EventRef::default()
    }
}

/// A person whose handle is their ID, with a birth and a death (0: none), each with a source or not.
fn person(
    db: &mut DbGeneric,
    (id, first, last): (&str, &str, &str),
    gender: Gender,
    (born, born_cited): (i64, Option<bool>),
    (died, died_cited): (i64, Option<bool>),
    private: bool,
) {
    let mut person = Person {
        handle: Some(id.to_owned()),
        saga_id: Some(id.to_owned()),
        gender,
        private,
        ..Person::new()
    };
    person.primary_name.first_name = first.to_owned();
    let mut surname = Surname::new();
    surname.surname = last.to_owned();
    person.primary_name.surname_list = vec![surname];
    let birth = event(db, &format!("B{id}"), EventType::BIRTH, born, born_cited);
    person.set_birth_ref(Some(birth));
    if died > 0 {
        let death = event(db, &format!("D{id}"), EventType::DEATH, died, died_cited);
        person.set_death_ref(Some(death));
    }
    db.with_txn("person", |db, trans| db.add(&mut person, trans, true))
        .unwrap();
}

fn family(db: &mut DbGeneric, id: &str, father: &str, mother: &str, child: Option<&str>) {
    let mut family = Family {
        handle: Some(id.to_owned()),
        saga_id: Some(id.to_owned()),
        father_handle: Some(father.to_owned()),
        mother_handle: Some(mother.to_owned()),
        ..Family::new()
    };
    let children = child.map(|child| ChildRef {
        r#ref: Some(child.to_owned()),
        ..ChildRef::default()
    });
    family.child_ref_list.extend(children);
    db.with_txn("family", |db, trans| {
        let handle = db.add(&mut family, trans, true)?;
        for parent in [father, mother] {
            let mut person = db.get_person_from_handle(parent)?;
            person.family_list.push(handle.clone());
            db.commit(&mut person, trans, None);
        }
        if let Some(child) = child {
            let mut person = db.get_person_from_handle(child)?;
            person.parent_family_list.push(handle);
            db.commit(&mut person, trans, None);
        }
        Ok::<_, DbError>(())
    })
    .unwrap();
}

/// Claire (1, alive), Paul (2, alive) and Hélène (3), Henri (4) and Marguerite (5), André (6, private) and Louise (7), Georges (8) and Jeanne (9); Lucien is nobody's ancestor.
fn fill(db: &mut DbGeneric) {
    let (man, woman) = (Person::MALE, Person::FEMALE);
    let people = [
        (
            "CLAIRE", "Claire", "Moreau", woman, 1985, None, 0, None, false,
        ),
        ("PAUL", "Paul", "Moreau", man, 1950, None, 0, None, false),
        (
            "HELENE",
            "Hélène",
            "Dubois",
            woman,
            1952,
            Some(true),
            2010,
            None,
            false,
        ),
        (
            "HENRI",
            "Henri",
            "Moreau",
            man,
            1920,
            Some(false),
            1990,
            None,
            false,
        ),
        (
            "MARGUERITE",
            "Marguerite",
            "Lefèvre",
            woman,
            1925,
            None,
            1999,
            None,
            false,
        ),
        (
            "ANDRE", "André", "Dubois", man, 1915, None, 1980, None, true,
        ),
        (
            "LOUISE",
            "Louise",
            "Garnier",
            woman,
            1918,
            None,
            1985,
            Some(false),
            false,
        ),
        (
            "GEORGES", "Georges", "Moreau", man, 1890, None, 1950, None, false,
        ),
        (
            "JEANNE", "Jeanne", "Petit", woman, 1895, None, 1960, None, false,
        ),
        (
            "LUCIEN", "Lucien", "Moreau", man, 1892, None, 1916, None, false,
        ),
    ];
    for (id, first, last, gender, born, born_cited, died, died_cited, private) in people {
        person(
            db,
            (id, first, last),
            gender,
            (born, born_cited),
            (died, died_cited),
            private,
        );
    }
    family(db, "F1", "PAUL", "HELENE", Some("CLAIRE"));
    family(db, "F2", "HENRI", "MARGUERITE", Some("PAUL"));
    family(db, "F3", "ANDRE", "LOUISE", Some("HELENE"));
    family(db, "F4", "GEORGES", "JEANNE", Some("HENRI"));
    db.set_default_person_handle(Some("CLAIRE"));
}

struct Session {
    dir: PathBuf,
}

impl Session {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-todo-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        recentfiles::set_path_override(Some(dir.join("recent-files.json")));
        let session = Session { dir };
        let (path, _) = tree::create(&session.tree()).unwrap();
        assert_eq!(path, session.tree());
        session.change(fill);
        session
    }

    fn tree(&self) -> PathBuf {
        self.dir.join("moreau.saga")
    }

    /// Change the tree as the application does.
    fn change<R>(&self, work: impl FnOnce(&mut DbGeneric) -> R) -> R {
        let mut opened = tree::open(&self.tree(), false).unwrap();
        let done = work(&mut opened.db);
        opened.db.close().unwrap();
        done
    }

    fn db(&self) -> DbGeneric {
        tree::snapshot(&self.tree()).unwrap()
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

    fn todo(&self, shown: Shown, arguments: Value) -> Value {
        said(&self.talk(shown, &[call("list_todo", arguments)])[0])
    }

    fn refused(&self, shown: Shown, name: &str, arguments: Value) -> String {
        let result = self.talk(shown, &[call(name, arguments)]).remove(0);
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    }

    /// Prepare one change and save it: its text.
    fn save(&self, shown: Shown, name: &str, arguments: Value) -> String {
        let prepare = call(name, arguments);
        let prepared = said(&self.talk(shown, std::slice::from_ref(&prepare))[0]);
        let change = json!({"number": prepared["number"], "change": prepared["change"]});
        let accept = call("save_changes", json!({"changes": [change]}));
        said(&self.talk(shown, &[prepare, accept])[1]);
        prepared["change"].as_str().unwrap().to_owned()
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

/// Each line in short: "HENRI death", "LUCIEN Photographier la tombe".
fn short(answer: &Value) -> Vec<String> {
    let items = answer["items"].as_array().unwrap().iter();
    items
        .map(|item| {
            let what = ["record", "task", "unknown"]
                .iter()
                .find_map(|key| item[*key].as_str());
            format!(
                "{} {}",
                item["person"]["id"].as_str().unwrap(),
                what.unwrap()
            )
        })
        .collect()
}

/// The same from the function the screen draws.
fn on_screen(db: &DbGeneric, list: List) -> Vec<String> {
    let root = "CLAIRE".to_owned();
    let board = board(db, &root);
    let others = elsewhere(db, &board);
    lines(list, &board, &others, Some(&root))
        .iter()
        .map(|line| {
            let what = match line.what {
                What::Record(record) => match record.act {
                    Act::Birth => "birth",
                    Act::Marriage => "marriage",
                    Act::Death => "death",
                },
                What::Task(task) => &task.title,
                What::End(_) => "both parents",
            };
            format!("{} {what}", line.person.saga_id.as_ref().unwrap())
        })
        .collect()
}

/// Some tasks and a search of the user.
fn note_some(s: &Session) {
    for (person, text) in [
        ("LUCIEN", "Photographier la tombe"),
        ("HENRI", "Demander le livret militaire"),
        ("CLAIRE", "Scanner les photos"),
    ] {
        s.save(ALL, "add_task", json!({"person": person, "text": text}));
    }
    s.save(
        ALL,
        "note_search",
        json!({"person": "HENRI", "record": "death", "note": "Décès de Laon, 1990 : rien", "cannot_be_found": true}),
    );
}

#[test]
fn the_lists_are_those_of_the_screen() {
    let s = Session::new("lists");
    note_some(&s);
    s.change(|db| records::set_level(db, Level::Image));
    let db = s.db();
    for (name, list) in [
        ("to_do", List::Find),
        ("to_finish", List::Finish),
        ("notes", List::Noted),
        ("line_ends", List::Ends),
    ] {
        let answer = s.todo(ALL, json!({"list": name}));
        let expected = on_screen(&db, list);
        assert!(!expected.is_empty(), "{name}");
        assert_eq!(short(&answer), expected, "{name}");
        assert_eq!(answer["total"], json!(expected.len()));
        assert!(answer.get("hidden").is_none());
    }
    let answer = s.todo(ALL, json!({}));
    let board = board(&db, "CLAIRE");
    assert_eq!(answer["score"]["records"], json!(board.records.len()));
    assert_eq!(answer["score"]["with_source"], json!(3));
    assert_eq!(answer["score"]["complete"], json!(0));
    let found = short(&answer);
    assert_eq!(found[0], "CLAIRE Scanner les photos");
    assert_eq!(found.last().unwrap(), "HENRI death", "what is lost is last");
}

#[test]
fn a_part_of_the_tree_is_listed_alone() {
    let s = Session::new("parts");
    note_some(&s);
    let all = s.todo(ALL, json!({}));
    let names = all["branches"].as_array().unwrap().iter();
    let names: Vec<_> = names
        .map(|b| (b["branch"].clone(), b["name"].clone()))
        .collect();
    assert_eq!(names[0], (json!(4), json!("Moreau")));
    assert_eq!(names[3], (json!(7), json!("Garnier")));
    for branch in all["branches"].as_array().unwrap() {
        let part = s.todo(ALL, json!({"branch": branch["branch"]}));
        assert_eq!(part["total"], branch["lines"]);
        assert_eq!(part["branches"], all["branches"], "the totals stay");
        let mut items = part["items"].as_array().unwrap().iter();
        assert!(items.all(|item| item["branch"] == branch["branch"]));
    }
    let db = s.db();
    let (root, whole) = ("CLAIRE".to_owned(), board(&db, "CLAIRE"));
    let others = elsewhere(&db, &whole);
    let screen = lines(List::Find, &whole, &others, Some(&root));
    for branch in all["branches"].as_array().unwrap() {
        let of = |line: &&Line<'_>| json!(line.branch()) == branch["branch"];
        assert_eq!(branch["lines"], json!(screen.iter().filter(of).count()));
    }
    for generation in all["generations"].as_array().unwrap() {
        let of = |line: &&Line<'_>| json!(line.generation()) == generation["generation"];
        assert_eq!(generation["lines"], json!(screen.iter().filter(of).count()));
    }
    for generation in all["generations"].as_array().unwrap() {
        let part = s.todo(ALL, json!({"generation": generation["generation"]}));
        assert_eq!(part["total"], generation["lines"]);
    }
    let both = s.todo(ALL, json!({"branch": 4, "generation": 4}));
    assert_eq!(
        short(&both),
        [
            "GEORGES birth",
            "GEORGES marriage",
            "GEORGES death",
            "JEANNE birth",
            "JEANNE death"
        ]
    );
    assert_eq!(both["items"][1]["partner"]["id"], json!("JEANNE"));
    let others = s.todo(ALL, json!({"others": true}));
    assert_eq!(short(&others), ["LUCIEN Photographier la tombe"]);
    // One person, with the marriage that the list tells of their partner.
    let one = s.todo(ALL, json!({"person": "JEANNE"}));
    assert_eq!(
        short(&one),
        ["JEANNE birth", "JEANNE marriage", "JEANNE death"]
    );
    assert_eq!(one["items"][0]["sosa"], json!(9));
    assert_eq!(
        short(&s.todo(ALL, json!({"person": "LUCIEN"}))),
        [
            "LUCIEN birth",
            "LUCIEN death",
            "LUCIEN Photographier la tombe"
        ]
    );

    for (arguments, word) in [
        (json!({"branch": 9}), "[4, 5, 6, 7]"),
        (json!({"generation": 8}), "from 1 to 4"),
        (json!({"branch": "Moreau"}), "whole number"),
        (json!({"others": true, "branch": 4}), "alone"),
        (json!({"person": "HENRI", "branch": 4}), "not both"),
        (json!({"person": "NOBODY"}), "NOBODY"),
        (json!({"list": "all"}), "line_ends"),
    ] {
        let refused = s.refused(ALL, "list_todo", arguments);
        assert!(refused.contains(word), "{refused}");
    }
}

#[test]
fn the_pages_give_each_line_once() {
    let s = Session::new("pages");
    let whole = short(&s.todo(ALL, json!({})));
    let (mut read, mut offset) = (Vec::new(), json!(0));
    while !offset.is_null() {
        let page = s.todo(ALL, json!({"offset": offset, "limit": 4}));
        assert!(page["items"].as_array().unwrap().len() <= 4);
        read.extend(short(&page));
        offset = page["next_offset"].clone();
    }
    assert!(whole.len() > 8);
    assert_eq!(read, whole);
}

/// The home person and their father are alive, a grandfather is private: the numbers and the score are those of the screen all the same, and nothing is said of them.
#[test]
fn what_is_hidden_is_only_counted() {
    let s = Session::new("hidden");
    note_some(&s);
    let (whole, answer) = (s.todo(ALL, json!({})), s.todo(PUBLIC, json!({})));
    assert_eq!(answer["score"], whole["score"]);
    assert_eq!(
        answer["branches"][2]["records"],
        whole["branches"][2]["records"]
    );
    assert_eq!(answer["branches"][2]["branch"], json!(6));
    assert!(answer["branches"][2].get("name").is_none());
    assert!(answer["home_person"].as_str().unwrap().contains("hidden"));
    let found = short(&answer);
    assert!(found.contains(&"GEORGES birth".to_owned()));
    assert_eq!(answer["items"][0]["sosa"], json!(3));
    let count = |v: &Value| usize::try_from(v["total"].as_u64().unwrap()).unwrap();
    let hidden = count(&whole) - count(&answer);
    assert!(hidden > 0);
    assert!(
        answer["hidden"]
            .as_str()
            .unwrap()
            .starts_with(&format!("{hidden} ")),
        "{answer}"
    );
    for list in ["to_do", "to_finish", "notes", "line_ends"] {
        let text = s
            .todo(PUBLIC, json!({"list": list, "limit": 200}))
            .to_string();
        for word in [
            "CLAIRE", "Claire", "PAUL", "Paul", "ANDRE", "André", "Scanner",
        ] {
            assert!(!text.contains(word), "{list}: {word}: {text}");
        }
    }
    // Her birth has a source, which is private: it is found, and not said to be missing.
    assert!(!found.contains(&"HELENE birth".to_owned()));
    assert!(found.contains(&"HELENE death".to_owned()));
    // The marriage of a couple of whom one is hidden.
    assert!(!found.iter().any(|line| line == "LOUISE marriage"));
    s.refused(PUBLIC, "list_todo", json!({"person": "PAUL"}));
}

#[test]
fn without_a_home_person_only_what_is_noted_is_given() {
    let s = Session::new("homeless");
    note_some(&s);
    s.change(|db| db.set_default_person_handle(None));
    let answer = s.todo(ALL, json!({}));
    assert!(answer["home_person"].as_str().unwrap().starts_with("none"));
    let mut found = short(&answer);
    found.sort();
    assert_eq!(
        found,
        [
            "CLAIRE Scanner les photos",
            "HENRI Demander le livret militaire",
            "HENRI death",
            "LUCIEN Photographier la tombe"
        ]
    );
}

#[test]
fn a_task_is_added_done_and_taken_up_again() {
    let s = Session::new("task");
    let text = s.save(
        PUBLIC,
        "add_task",
        json!({"person": "GEORGES", "text": "Demander l'acte\nà la mairie", "event": "DGEORGES"}),
    );
    assert!(text.starts_with("Add a task: "), "{text}");
    assert!(
        text.contains("Georges") && text.contains("Demander l'acte à la mairie"),
        "{text}"
    );
    let task = |list: &str| {
        let answer = s.todo(PUBLIC, json!({"list": list, "person": "GEORGES"}));
        let mut items = answer["items"].as_array().unwrap().iter();
        items.find(|item| item.get("task").is_some()).cloned()
    };
    let added = task("to_do").unwrap();
    assert_eq!(added["event"]["id"], json!("DGEORGES"));
    assert_eq!(added["done"], json!(false));
    let id = added["id"].clone();

    // As the window writes it, on another person's sheet of the same tree.
    let written = s.change(|db| {
        let death = db
            .get_event_from_saga_id("DJEANNE")
            .unwrap()
            .unwrap()
            .handle;
        let entry = Entry {
            owner: Owner::Person("JEANNE".to_owned()),
            act: None,
            title: "Demander l'acte à la mairie".to_owned(),
            looks: Vec::new(),
            not_found: false,
            event: death,
            done: false,
        };
        records::save_search(db, None, &entry).unwrap();
        ["GEORGES", "JEANNE"].map(|person| {
            let person = db.get_person_from_handle(person).unwrap();
            let note = db.get_note_from_handle(&person.note_list[0]).unwrap();
            let on = db.find_backlink_handles(&person.note_list[0], None).len();
            (note.get(), note.get_type().value(), note.tag_list.len(), on)
        })
    });
    assert_eq!(written[0], written[1]);

    let text = s.save(
        PUBLIC,
        "edit_task",
        json!({"id": id, "done": true, "note": "Reçu par courrier"}),
    );
    assert!(text.contains("done “false” → “true”"), "{text}");
    assert!(text.contains("Reçu par courrier"), "{text}");
    assert_eq!(task("to_do"), None);
    let done = task("notes").unwrap();
    assert_eq!(done["done"], json!(true));
    let today = saga_calc::alive::today_text();
    assert_eq!(
        done["noted"],
        json!([{"date": today, "text": "Reçu par courrier"}])
    );

    s.save(
        PUBLIC,
        "edit_task",
        json!({"id": id, "done": false, "text": "Relancer la mairie", "event": "BGEORGES"}),
    );
    let again = task("to_do").unwrap();
    assert_eq!(again["task"], json!("Relancer la mairie"));
    assert_eq!(again["event"]["id"], json!("BGEORGES"));
    assert_eq!(again["noted"], done["noted"], "what was noted stays");

    for (name, arguments, word) in [
        (
            "edit_task",
            json!({"id": id, "done": false}),
            "changes nothing",
        ),
        (
            "edit_task",
            json!({"id": id, "done": "yes"}),
            "true or false",
        ),
        ("edit_task", json!({"id": "N9999", "done": true}), "N9999"),
        (
            "edit_task",
            json!({"id": id, "text": " "}),
            "what is to be done",
        ),
        (
            "add_task",
            json!({"person": "GEORGES", "text": " "}),
            "text",
        ),
        (
            "add_task",
            json!({"person": "GEORGES", "text": "Acte de décès"}),
            "note_search",
        ),
        (
            "add_task",
            json!({"person": "GEORGES", "text": "Voir", "event": "BHENRI"}),
            "not one of this person",
        ),
        (
            "add_task",
            json!({"person": "PAUL", "text": "Voir"}),
            "PAUL",
        ),
    ] {
        let refused = s.refused(PUBLIC, name, arguments);
        assert!(refused.contains(word), "{word}: {refused}");
    }
}

#[test]
fn a_search_that_says_nothing_any_more_is_kept() {
    let s = Session::new("kept");
    let lost =
        |lost: bool| json!({"person": "GEORGES", "record": "death", "cannot_be_found": lost});
    s.save(PUBLIC, "note_search", lost(true));
    let only_note = || {
        let notes: Vec<_> = s.db().iter_notes().map(Result::unwrap).collect();
        assert_eq!(notes.len(), 1);
        notes.into_iter().next().unwrap()
    };
    let before = only_note();
    assert_eq!(before.tag_list.len(), 1);

    s.save(PUBLIC, "note_search", lost(false));
    let after = only_note();
    assert_eq!(after.handle, before.handle);
    assert!(after.tag_list.is_empty());
    let georges = s.db().get_person_from_handle("GEORGES").unwrap();
    assert!(georges.note_list.contains(&after.handle.unwrap()));

    // It can be taken up again, in the same note.
    s.save(PUBLIC, "note_search", lost(true));
    assert_eq!(only_note().handle, before.handle);
}

#[test]
fn a_search_is_noted_and_keeps_those_before() {
    let s = Session::new("search");
    let death = json!({"person": "GEORGES", "record": "death"});
    let with = |more: Value| {
        let mut all = death.clone();
        for (key, value) in more.as_object().unwrap() {
            all[key] = value.clone();
        }
        all
    };
    let text = s.save(
        PUBLIC,
        "note_search",
        with(json!({"note": "Décès de Vervins,\n1950-01-01: rien"})),
    );
    assert!(
        text.contains("Georges") && text.contains("death record"),
        "{text}"
    );
    assert!(text.contains("Décès de Vervins"), "{text}");
    let text = s.save(
        PUBLIC,
        "note_search",
        with(json!({"note": "Geneanet : rien", "cannot_be_found": true})),
    );
    assert!(text.contains("cannot_be_found “false” → “true”"), "{text}");
    let line = || {
        let answer = s.todo(PUBLIC, json!({}));
        let items = answer["items"].as_array().unwrap();
        let of = |item: &Value| {
            item["person"]["id"] == json!("GEORGES") && item["record"] == json!("death")
        };
        let at = items.iter().position(of).unwrap();
        (items[at].clone(), at + 1 == items.len())
    };
    let (found, last) = line();
    assert_eq!(found["looked"].as_array().unwrap().len(), 2);
    assert_eq!(found["cannot_be_found"], json!(true));
    assert!(last);
    // The note of a record is not a task.
    let note = s
        .db()
        .iter_notes()
        .next()
        .unwrap()
        .unwrap()
        .saga_id
        .unwrap();
    let refused = s.refused(PUBLIC, "edit_task", json!({"id": note, "done": true}));
    assert!(refused.contains("add_citation"), "{refused}");

    s.save(
        PUBLIC,
        "note_search",
        with(json!({"cannot_be_found": false})),
    );
    let (found, last) = line();
    assert_eq!(found["looked"].as_array().unwrap().len(), 2);
    assert!(found.get("cannot_be_found").is_none() && !last);

    // A marriage is the couple's.
    s.save(
        PUBLIC,
        "note_search",
        json!({"person": "JEANNE", "record": "marriage", "note": "Laon : rien"}),
    );
    let georges = s.todo(PUBLIC, json!({"person": "GEORGES", "list": "notes"}));
    assert!(short(&georges).contains(&"GEORGES marriage".to_owned()));

    for (person, record, word) in [
        ("HENRI", "birth", "C0"),
        ("LUCIEN", "marriage", "not expected"),
        ("GEORGES", "census", "birth, marriage, death"),
        ("PAUL", "birth", "PAUL"),
    ] {
        let arguments = json!({"person": person, "record": record, "note": "x"});
        let refused = s.refused(PUBLIC, "note_search", arguments);
        assert!(refused.contains(word), "{refused}");
    }
    // A private source is not told, nor a private husband.
    let found = s.refused(
        PUBLIC,
        "note_search",
        json!({"person": "HELENE", "record": "birth", "note": "x"}),
    );
    assert!(
        found.contains("living or private") && !found.contains("C0"),
        "{found}"
    );
    s.refused(
        PUBLIC,
        "note_search",
        json!({"person": "LOUISE", "record": "marriage", "note": "x"}),
    );
}

/// A task or a search that Gramps or the window kept on a couple, or on an event: with one of them hidden, it is neither told nor changed.
#[test]
fn a_task_about_something_hidden_is_not_told() {
    let s = Session::new("hidden-task");
    let task = |owner, title: &str, event: Option<&str>| Entry {
        owner,
        act: None,
        title: title.to_owned(),
        looks: Vec::new(),
        not_found: false,
        event: event.map(str::to_owned),
        done: false,
    };
    s.change(|db| {
        let death = db.get_event_from_saga_id("DGEORGES").unwrap().unwrap();
        let death = death.handle.unwrap();
        // The marriage of Louise and André, himself private.
        let marriage = event(db, "M3", EventType::MARRIAGE, 1940, None);
        let wedding = marriage.r#ref.clone().unwrap();
        db.with_txn("marriage", |db, trans| {
            let mut family = db.get_family_from_handle("F3")?;
            family.event_ref_list.push(marriage);
            db.commit(&mut family, trans, None);
            Ok::<_, DbError>(())
        })
        .unwrap();
        for entry in [
            // Paul is alive, André is private: their wives are neither.
            task(Owner::Family("F1".to_owned()), "Livret du couple", None),
            task(Owner::Family("F3".to_owned()), "Contrat du couple", None),
            task(Owner::Family("F4".to_owned()), "Visible", None),
            task(
                Owner::Person("GEORGES".to_owned()),
                "Inhumation",
                Some(&death),
            ),
            task(Owner::Person("LOUISE".to_owned()), "Noces", Some(&wedding)),
        ] {
            records::save_search(db, None, &entry).unwrap().unwrap();
        }
        let mut event = db.get_event_from_handle(&death).unwrap();
        event.private = true;
        db.with_txn("private", |db, trans| {
            db.commit(&mut event, trans, None);
            Ok::<_, DbError>(())
        })
        .unwrap();
    });
    let people = [
        json!({}),
        json!({"person": "HELENE"}),
        json!({"person": "LOUISE"}),
        json!({"person": "GEORGES"}),
    ];
    let mut seen = false;
    for arguments in people {
        let answer = s.todo(PUBLIC, arguments);
        assert!(answer.get("hidden").is_some());
        let text = answer.to_string();
        for word in ["couple", "Inhumation", "1950", "Noces", "1940"] {
            assert!(!text.contains(word), "{text}");
        }
        seen |= text.contains("Visible");
    }
    assert!(seen);
    for item in s.todo(ALL, json!({"list": "notes"}))["items"]
        .as_array()
        .unwrap()
    {
        let edit = json!({"id": item["id"], "done": true});
        if item["task"] == json!("Visible") {
            s.save(PUBLIC, "edit_task", edit);
        } else {
            let refused = s.refused(PUBLIC, "edit_task", edit);
            assert!(
                !refused.contains(item["task"].as_str().unwrap()),
                "{refused}"
            );
        }
    }
}

#[test]
fn several_marriages_are_told_apart() {
    let s = Session::new("marriages");
    s.change(|db| family(db, "F5", "GEORGES", "LOUISE", None));
    let search = json!({"person": "GEORGES", "record": "marriage", "note": "Laon : rien"});
    let refused = s.refused(ALL, "note_search", search.clone());
    assert!(refused.contains("F4, F5"), "{refused}");
    let mut named = search;
    named["family"] = json!("F5");
    let text = s.save(ALL, "note_search", named);
    assert!(text.contains("marriage record F5"), "{text}");
    let noted = s.todo(ALL, json!({"person": "GEORGES", "list": "notes"}));
    assert_eq!(noted["items"][0]["family"], json!("F5"));
}

/// The Saga that has the tree open writes the task, and one Undo takes it back.
#[test]
fn a_task_is_saved_while_the_tree_is_open() {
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
        let notes = open.db.get_number_of_notes();
        open.db.undo().unwrap();
        let after = open.db.get_number_of_notes();
        open.db.close().unwrap();
        (notes, after)
    });
    opened.recv().unwrap();
    let door = Door::open(Path::new(&s.tree()), proposals).unwrap();
    s.save(
        PUBLIC,
        "add_task",
        json!({"person": "HENRI", "text": "Voir le notaire"}),
    );
    assert!(short(&s.todo(PUBLIC, json!({}))).contains(&"HENRI Voir le notaire".to_owned()));
    drop(door);
    assert_eq!(window.join().unwrap(), (1, 0));
}
