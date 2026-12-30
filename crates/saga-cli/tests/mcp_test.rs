//! `saga mcp` (`saga_cli::mcp`): what an assistant reads of a tree, and what it does not.

use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::mpsc::channel;

use base64::Engine;
use image::{DynamicImage, GenericImageView, Rgb, RgbImage};
use saga_cli::mcp::{Shown, serve};
use saga_db::changes::Change;
use saga_db::user::NoUser;
use saga_db::{DbGeneric, recentfiles};
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_net::assistant::{Door, Proposal, Refusal, Saved};
use saga_usecases::{exchange, tree};
use serde_json::{Value, json};

const ALL: Shown = Shown {
    living: true,
    private: true,
};

/// The tree of Gramps' example, imported once for all the tests.
fn example() -> &'static [u8] {
    static TREE: OnceLock<Vec<u8>> = OnceLock::new();
    TREE.get_or_init(|| {
        let dir = std::env::temp_dir().join(format!("saga-mcp-{}-example", std::process::id()));
        std::fs::create_dir_all(&dir).expect("directory");
        let example =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
        let tree = dir.join("family.saga");
        exchange::import_new_db(&example, &tree, Box::new(NoUser)).expect("import example.gramps");
        let bytes = std::fs::read(&tree).expect("tree");
        let _ = std::fs::remove_dir_all(&dir);
        bytes
    })
}

/// A directory for one test, with a tree of Gramps' example (`upstream/data/tests/example.gramps`); removed when dropped.
struct Session {
    dir: PathBuf,
}

impl Session {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("saga-mcp-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("directory");
        recentfiles::set_path_override(Some(dir.join("recent-files.json")));
        let session = Session { dir };
        std::fs::write(session.tree(), example()).expect("tree");
        session
    }

    fn tree(&self) -> PathBuf {
        self.dir.join("family.saga")
    }

    /// The answers to messages sent one after the other.
    fn talk(&self, shown: Shown, messages: &[Value]) -> Vec<Value> {
        self.talk_as(shown, false, messages)
    }

    fn talk_as(&self, shown: Shown, write: bool, messages: &[Value]) -> Vec<Value> {
        let input: String = messages.iter().map(|m| format!("{m}\n")).collect();
        let mut out = Vec::new();
        serve(
            &self.tree(),
            shown,
            write,
            &mut BufReader::new(input.as_bytes()),
            &mut out,
        )
        .expect("streams");
        String::from_utf8(out)
            .expect("utf-8")
            .lines()
            .map(|line| serde_json::from_str(line).expect("one message per line"))
            .collect()
    }

    /// The result of one tool.
    fn result(&self, shown: Shown, name: &str, arguments: Value) -> Value {
        let answers = self.talk(shown, &[call(name, arguments)]);
        assert_eq!(answers.len(), 1);
        answers[0]["result"].clone()
    }

    fn ask(&self, shown: Shown, name: &str, arguments: Value) -> Value {
        let result = self.result(shown, name, arguments);
        assert_eq!(result["isError"], json!(false), "{result}");
        said(&result)
    }

    fn refused(&self, shown: Shown, name: &str, arguments: Value) -> String {
        let result = self.result(shown, name, arguments);
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    }

    /// Prepare changes, then save them all in one call, in one run of the server. The answers to the preparations, and the result of the save.
    fn write(&self, changes: &[(&str, Value)]) -> (Vec<Value>, Value) {
        let mut messages: Vec<Value> = changes
            .iter()
            .map(|(name, arguments)| call(name, arguments.clone()))
            .collect();
        let prepared: Vec<Value> = self
            .talk_as(ALL, true, &messages)
            .iter()
            .map(|answer| {
                assert_eq!(answer["result"]["isError"], json!(false), "{answer}");
                said(&answer["result"])
            })
            .collect();
        messages.push(accept(&prepared));
        let mut answers = self.talk_as(ALL, true, &messages);
        (prepared, answers.pop().unwrap()["result"].take())
    }

    /// The copies of the tree made before the first change.
    fn copies(&self) -> Vec<PathBuf> {
        let files = std::fs::read_dir(&self.dir).unwrap();
        files
            .map(|file| file.unwrap().path())
            .filter(|path| path.extension().is_some_and(|e| e == "saga") && *path != self.tree())
            .collect()
    }

    /// Change the tree as the application does: opened for writing, one transaction.
    fn change(&self, work: impl FnOnce(&mut DbGeneric, &mut saga_db::txn::DbTxn)) {
        let mut opened = tree::open(&self.tree(), false).unwrap();
        opened
            .db
            .with_txn("test", |db, txn| -> Result<(), saga_db::DbError> {
                work(db, txn);
                Ok(())
            })
            .unwrap();
        opened.db.close().unwrap();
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

/// The call that saves changes as they were prepared.
fn accept(prepared: &[Value]) -> Value {
    let changes: Vec<Value> = prepared
        .iter()
        .map(|p| json!({"number": p["number"], "change": p["change"]}))
        .collect();
    call("save_changes", json!({"changes": changes}))
}

fn said(result: &Value) -> Value {
    assert_eq!(result["isError"], json!(false), "{result}");
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn len(value: &Value) -> usize {
    value.as_array().map_or(0, Vec::len)
}

#[test]
fn both_ways_of_the_protocol_are_answered() {
    let s = Session::new("protocol");
    let meta =
        |version: &str| json!({"_meta": {"io.modelcontextprotocol/protocolVersion": version}});
    let mut modern_call = call("tree_summary", json!({}));
    modern_call["params"]["_meta"] = meta("2026-07-28")["_meta"].clone();
    let answers = s.talk(
        ALL,
        &[
            json!({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}}}),
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 2, "method": "initialize", "params": {"protocolVersion": "1999-01-01"}}),
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/list"}),
            json!({"jsonrpc": "2.0", "id": 4, "method": "server/discover", "params": meta("2026-07-28")}),
            json!({"jsonrpc": "2.0", "id": 5, "method": "tools/list", "params": meta("2026-07-28")}),
            json!({"jsonrpc": "2.0", "id": 6, "method": "tools/list", "params": meta("2030-01-01")}),
            modern_call,
            json!({"jsonrpc": "2.0", "id": 8, "method": "resources/list"}),
            json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "delete_person"}}),
            json!([1]),
            json!({"jsonrpc": "2.0", "id": 10, "method": "ping"}),
        ],
    );
    assert_eq!(answers.len(), 11, "a notification has no answer");
    assert_eq!(answers[0]["id"], json!("a"));
    assert_eq!(answers[0]["result"]["protocolVersion"], json!("2025-06-18"));
    assert_eq!(answers[1]["result"]["protocolVersion"], json!("2025-11-25"));
    assert!(answers[2]["result"].get("resultType").is_none());
    assert_eq!(
        answers[3]["result"]["supportedVersions"],
        json!(["2026-07-28"])
    );
    for modern in [&answers[3], &answers[4], &answers[6]] {
        assert_eq!(
            modern["result"]["resultType"],
            json!("complete"),
            "{modern}"
        );
        let server = &modern["result"]["_meta"]["io.modelcontextprotocol/serverInfo"];
        assert_eq!(server["name"], json!("saga"));
    }
    assert_eq!(answers[4]["result"]["cacheScope"], json!("private"));
    assert_eq!(answers[5]["error"]["code"], json!(-32022));
    assert_eq!(answers[7]["error"]["code"], json!(-32601));
    assert_eq!(answers[8]["error"]["code"], json!(-32602));
    assert_eq!(answers[9]["error"]["code"], json!(-32600));
    assert_eq!(answers[10]["result"], json!({}));

    // A line that is not JSON does not stop the server.
    let mut out = Vec::new();
    let mut input = BufReader::new(&b"not json\n\n{\"id\":1,\"method\":\"ping\"}"[..]);
    serve(&s.tree(), ALL, false, &mut input, &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("-32700") && out.lines().count() == 2, "{out}");
}

/// Every tool listed answers, and says it changes nothing.
#[test]
fn every_tool_is_there_and_only_reads() {
    let s = Session::new("tools");
    let before = std::fs::read(s.tree()).unwrap();
    let list = s.talk(
        ALL,
        &[json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})],
    );
    let tools = list[0]["result"]["tools"].as_array().unwrap().clone();
    assert_eq!(tools.len(), 12);
    let first = |tool: &str| {
        let list = s.ask(ALL, tool, json!({"limit": 1}));
        list["items"][0]["id"].clone()
    };
    for tool in &tools {
        assert_eq!(tool["annotations"]["readOnlyHint"], json!(true));
        let name = tool["name"].as_str().unwrap();
        let arguments = match name {
            "search_people" => json!({"text": "garner"}),
            "get_person" => json!({"id": "I0044"}),
            "list_relatives" => json!({"id": "I0044", "direction": "ancestors"}),
            "get_family" => json!({"id": "F0017"}),
            "search_places" => json!({"text": "usa"}),
            "get_event" => json!({"id": "E0000"}),
            "get_citation" => json!({"id": first("list_citations")}),
            "get_media" => json!({"id": first("list_media")}),
            _ => json!({}),
        };
        assert!(s.ask(ALL, name, arguments).is_object(), "{name}");
    }
    assert_eq!(std::fs::read(s.tree()).unwrap(), before);
    assert!(!s.dir.join("family.sagalock").exists());
}

#[test]
fn a_person_comes_with_family_events_and_sources() {
    let s = Session::new("person");
    let found = s.ask(ALL, "search_people", json!({"text": "garner lewis"}));
    assert!(found["total"].as_u64().unwrap() > 0, "{found}");
    let person = s.ask(ALL, "get_person", json!({"id": "I0044"}));
    assert_eq!(person["id"], json!("I0044"));
    assert!(len(&person["events"]) > 0, "{person}");
    assert!(len(&person["families"][0]["children"]) > 0, "{person}");
    let siblings = person["parents"][0]["siblings"].as_array().unwrap();
    assert!(siblings.iter().all(|p| p["id"] != json!("I0044")));
    let missing = s.refused(ALL, "get_person", json!({"id": "I9999"}));
    assert_eq!(missing, "No person with the ID “I9999”.");
    assert!(s.refused(ALL, "get_person", json!({})).contains("id"));

    // Each parent of the first generation is a parent of the person's record.
    let up = json!({"id": "I0044", "direction": "ancestors", "generations": 2});
    let up = s.ask(ALL, "list_relatives", up);
    let of = |generation: u64| {
        let people = up["people"].as_array().unwrap().iter();
        people
            .filter(|p| p["generation"] == json!(generation))
            .count()
    };
    assert_eq!(of(1), len(&person["parents"][0]["parents"]));
    assert!(of(2) > 0 && of(3) == 0, "{up}");
    assert!(up["people"][0].get("birth").is_some());
    let wrong = json!({"id": "I0044", "direction": "sideways"});
    assert!(
        s.refused(ALL, "list_relatives", wrong)
            .contains("direction")
    );
}

/// Pages of a list follow each other without a gap, up to the total.
#[test]
fn lists_come_in_pages() {
    let s = Session::new("pages");
    let all = s.ask(ALL, "list_citations", json!({"limit": 5}));
    let total = usize::try_from(all["total"].as_u64().unwrap()).unwrap();
    assert!(total > 200 && len(&all["items"]) == 5);
    let mut ids = Vec::new();
    let mut offset = json!(0);
    while !offset.is_null() {
        let page = s.ask(
            ALL,
            "list_citations",
            json!({"limit": 1000, "offset": offset}),
        );
        assert!(len(&page["items"]) <= 200);
        ids.extend(
            page["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| c["id"].clone()),
        );
        offset = page["next_offset"].clone();
    }
    assert_eq!(ids.len(), total);
    let past = s.ask(ALL, "list_citations", json!({"offset": total + 5}));
    assert_eq!(len(&past["items"]), 0);
    assert!(
        s.refused(ALL, "list_citations", json!({"only": "x"}))
            .contains("unused")
    );
}

/// The citations and media to complete, on objects made for the test, and the image of a record.
#[test]
fn citations_and_media_to_complete_are_found() {
    let s = Session::new("records");
    let file = s.dir.join("record.png");
    let mut picture = RgbImage::from_pixel(3000, 2000, Rgb([255, 255, 255]));
    for (x, _, pixel) in picture.enumerate_pixels_mut() {
        if x >= 1500 {
            *pixel = Rgb([200, 0, 0]);
        }
    }
    DynamicImage::ImageRgb8(picture).save(&file).unwrap();
    let media = |id: &str, path: String, notes: Vec<String>| Media {
        handle: Some(id.to_owned()),
        saga_id: Some(id.to_owned()),
        path,
        mime: "image/png".to_owned(),
        desc: format!("Title of {id}"),
        note_list: notes,
        ..Media::new()
    };
    let citation = |id: &str, page: &str, of: &[&str]| Citation {
        handle: Some(id.to_owned()),
        saga_id: Some(id.to_owned()),
        page: page.to_owned(),
        media_list: of
            .iter()
            .map(|handle| MediaRef {
                r#ref: Some((*handle).to_owned()),
                ..MediaRef::default()
            })
            .collect(),
        ..Citation::new()
    };
    s.change(|db, txn| {
        let mut note = Note::new("Le douze mars mil huit cent");
        note.handle = Some("TEXT".to_owned());
        note.saga_id = Some("TEXT".to_owned());
        note.r#type = NoteType::from_value(NoteType::TRANSCRIPT);
        db.commit(&mut note, txn, None);
        let there = file.to_string_lossy().into_owned();
        db.commit(
            &mut media("ZREAD", there, vec!["TEXT".to_owned()]),
            txn,
            None,
        );
        let gone = "/home/someone/secret/gone.png".to_owned();
        db.commit(&mut media("ZGONE", gone, vec![]), txn, None);
        let web = "https://archives.example/view/1".to_owned();
        db.commit(&mut media("ZWEB", web, vec![]), txn, None);
        db.commit(
            &mut citation("ZFULL", "vue 12, acte n° 3", &["ZREAD"]),
            txn,
            None,
        );
        db.commit(&mut citation("ZBARE", "vue 12", &[]), txn, None);
    });
    let has = |tool: &str, only: &str, id: &str| {
        let text = if tool == "list_media" {
            "title of z"
        } else {
            "VUE 12"
        };
        let list = s.ask(ALL, tool, json!({"only": only, "text": text}));
        list["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == json!(id))
    };
    for (only, full, bare) in [
        ("without_image", false, true),
        ("without_record_number", false, true),
        ("unused", true, true),
    ] {
        assert_eq!(has("list_citations", only, "ZFULL"), full, "{only}");
        assert_eq!(has("list_citations", only, "ZBARE"), bare, "{only}");
    }
    for (only, read, gone, web) in [
        ("without_citation", false, true, true),
        ("unused", false, true, true),
        ("missing_file", false, true, false),
        ("without_transcription", false, true, true),
    ] {
        assert_eq!(has("list_media", only, "ZREAD"), read, "{only}");
        assert_eq!(has("list_media", only, "ZGONE"), gone, "{only}");
        assert_eq!(has("list_media", only, "ZWEB"), web, "{only}");
    }
    let cited = s.ask(ALL, "get_citation", json!({"id": "ZFULL"}));
    assert_eq!(cited["record_number"], json!("3"));
    assert_eq!(cited["media"][0]["id"], json!("ZREAD"));

    let record = s.result(ALL, "get_media", json!({"id": "ZREAD"}));
    assert_eq!(len(&record["content"]), 1, "no image unless asked");
    let known = said(&record);
    assert_eq!(known["transcription"], json!("Le douze mars mil huit cent"));
    assert_eq!(known["used_by"][0]["id"], json!("ZFULL"));
    assert_eq!(known["file_name"], json!("record.png"));
    assert!(
        known.get("notes").is_none(),
        "the transcription is told once"
    );

    let sent = |arguments: Value| {
        let result = s.result(ALL, "get_media", arguments);
        let image = &result["content"][1];
        assert_eq!(image["mimeType"], json!("image/jpeg"), "{result}");
        let data = image["data"].as_str().unwrap();
        let data = base64::engine::general_purpose::STANDARD
            .decode(data)
            .unwrap();
        image::load_from_memory(&data).unwrap()
    };
    assert_eq!(
        sent(json!({"id": "ZREAD", "image": true})).dimensions(),
        (1568, 1045)
    );
    let right = sent(json!({"id": "ZREAD", "region": [75, 50, 100, 100]}));
    assert_eq!(right.dimensions(), (750, 1000));
    assert!(right.get_pixel(10, 10)[1] < 60, "the right half is red");
    for region in [
        json!([50, 0, 10, 100]),
        json!([0, 0, 101, 5]),
        json!([1, 2]),
        json!("all"),
    ] {
        let wrong = json!({"id": "ZREAD", "region": region});
        assert!(s.refused(ALL, "get_media", wrong).contains("region"));
    }

    // Without its image, a media object still says what is known, and not where the user keeps their files.
    let gone = s.result(ALL, "get_media", json!({"id": "ZGONE", "image": true}));
    assert_eq!(len(&gone["content"]), 1);
    assert_eq!(said(&gone)["file"], json!("missing"));
    assert!(said(&gone)["image_error"].is_string());
    assert!(!gone.to_string().contains("someone"), "{gone}");
    let web = s.ask(ALL, "get_media", json!({"id": "ZWEB", "image": true}));
    assert_eq!(web["file_name"], json!("https://archives.example/view/1"));
}

/// The living people and the private records are out of every answer, by default.
#[test]
fn living_and_private_people_are_left_out() {
    let s = Session::new("privacy");
    let year = saga_calc::alive::today().get_year();
    s.change(|db, txn| {
        for (id, private) in [("ILIVING", false), ("ISECRET", true)] {
            let mut person = Person {
                handle: Some(id.to_owned()),
                saga_id: Some(id.to_owned()),
                private,
                ..Person::new()
            };
            person.primary_name.first_name = format!("Zoltan{id}");
            let born = if private { 1700 } else { year - 30 };
            let mut birth = saga_model::event::Event::new();
            birth.r#type = saga_model::eventtype::EventType::from_value(
                saga_model::eventtype::EventType::BIRTH,
            );
            birth.date.set_yr_mon_day(born, 1, 1, None).unwrap();
            let handle = db.add(&mut birth, txn, true).unwrap();
            person.event_ref_list.push(saga_model::eventref::EventRef {
                r#ref: Some(handle),
                ..Default::default()
            });
            person.birth_ref_index = 0;
            db.commit(&mut person, txn, None);
        }
    });
    let public = Shown::default();
    let summary = s.ask(public, "tree_summary", json!({}));
    let whole = s.ask(ALL, "tree_summary", json!({}));
    let count = |v: &Value, key: &str| v[key].as_u64().unwrap();
    assert!(count(&summary, "people_left_out") >= 2);
    assert_eq!(count(&whole, "people_left_out"), 0);
    assert_eq!(
        count(&summary, "people") + count(&summary, "people_left_out"),
        count(&whole, "people")
    );
    let found = |shown: Shown| {
        let found = s.ask(shown, "search_people", json!({"text": "zoltan"}));
        let ids = found["items"].as_array().unwrap().iter();
        ids.map(|p| p["id"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(found(public), Vec::<String>::new());
    assert_eq!(found(ALL), ["ILIVING", "ISECRET"]);
    let (living, private) = (true, true);
    assert_eq!(found(Shown { living, ..public }), ["ILIVING"]);
    assert_eq!(found(Shown { private, ..public }), ["ISECRET"]);
    for id in ["ILIVING", "ISECRET"] {
        let refused = s.refused(public, "get_person", json!({"id": id}));
        assert!(refused.contains("left out"), "{refused}");
    }
}

/// The tree stays open in the application, which saves while the assistant reads; the next answer has what was saved.
#[test]
fn a_tree_open_in_the_application_is_read_and_followed() {
    use std::io::{BufRead, Write};
    let s = Session::new("open");
    let mut opened = tree::open(&s.tree(), false).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_saga"))
        .args(["mcp", &s.tree().to_string_lossy()])
        .env("SAGAHOME", s.dir.join("home"))
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("saga");
    let mut to = child.stdin.take().unwrap();
    let mut from = BufReader::new(child.stdout.take().unwrap());
    let mut people = || {
        writeln!(to, "{}", call("search_people", json!({"text": "zebulon"}))).unwrap();
        let mut line = String::new();
        from.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap();
        said(&answer["result"])["total"].as_u64().unwrap()
    };
    assert_eq!(people(), 0);
    for n in 1..=3 {
        let before = std::time::Instant::now();
        opened
            .db
            .with_txn("test", |db, txn| -> Result<(), saga_db::DbError> {
                let mut person = Person::new();
                person.primary_name.first_name = "Zebulon".to_owned();
                let mut death = saga_model::event::Event::new();
                death.r#type = saga_model::eventtype::EventType::from_value(
                    saga_model::eventtype::EventType::DEATH,
                );
                death.date.set_yr_mon_day(1800, 1, 1, None).unwrap();
                let handle = db.add(&mut death, txn, true)?;
                person.event_ref_list.push(saga_model::eventref::EventRef {
                    r#ref: Some(handle),
                    ..Default::default()
                });
                person.death_ref_index = 0;
                db.add(&mut person, txn, true).map(|_| ())
            })
            .unwrap();
        assert!(
            before.elapsed().as_secs() < 3,
            "the reader does not hold the file"
        );
        assert_eq!(people(), n);
    }
    assert!(
        s.dir.join("family.sagalock").exists(),
        "the lock is the application's"
    );
    drop(to);
    assert!(child.wait().unwrap().success());
    opened.db.close().unwrap();
}

/// A tree that is not there, or no longer, is told to the assistant.
#[test]
fn a_tree_that_cannot_be_read_is_told() {
    let s = Session::new("gone");
    std::fs::remove_file(s.tree()).unwrap();
    let answers = s.talk(
        ALL,
        &[
            call("tree_summary", json!({})),
            call("tree_summary", json!({})),
            json!({"jsonrpc": "2.0", "id": 3, "method": "ping"}),
        ],
    );
    assert_eq!(answers.len(), 3);
    assert_eq!(answers[0]["result"]["isError"], json!(true));
    assert_eq!(answers[2]["result"], json!({}));
}

/// Without `--write` the tools that change the tree are neither listed nor answered; with it, only the one that saves says that it writes, and Claude Code asks the user before it whatever they allowed.
#[test]
fn the_tools_that_write_are_asked_for() {
    let s = Session::new("asked");
    let list = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let answers = s.talk(ALL, &[list.clone(), call("add_person", json!({}))]);
    assert_eq!(len(&answers[0]["result"]["tools"]), 12);
    assert_eq!(answers[1]["error"]["code"], json!(-32602));
    let answers = s.talk_as(ALL, true, &[list]);
    let tools = answers[0]["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 27);
    let writing: Vec<&Value> = tools
        .iter()
        .filter(|tool| tool["annotations"]["readOnlyHint"] != json!(true))
        .collect();
    assert_eq!(writing.len(), 1);
    assert_eq!(writing[0]["name"], json!("save_changes"));
    assert_eq!(
        writing[0]["_meta"]["anthropic/requiresUserInteraction"],
        json!(true)
    );
}

/// Preparing writes nothing; saving makes what was shown, once the tree was copied.
#[test]
fn a_change_is_shown_then_saved() {
    let s = Session::new("save");
    let before = std::fs::read(s.tree()).unwrap();
    let person =
        s.ask(ALL, "search_people", json!({"text": "Lewis", "limit": 1}))["items"][0]["id"].clone();
    let source = s.ask(ALL, "search_sources", json!({"limit": 1}))["items"][0]["id"].clone();
    let place = s.ask(ALL, "search_places", json!({"text": "a", "limit": 1}))["items"][0].clone();
    let mut changes = vec![
        (
            "add_event",
            json!({"to": {"class": "person", "id": person}, "type": "census", "date": "1850-03-12", "place": place["id"]}),
        ),
        ("edit_person", json!({"id": person, "given": "Louis"})),
        (
            "add_person",
            json!({"given": "Jeanne", "surname": "Martin", "gender": "female", "birth": {"date": "1801"}}),
        ),
        (
            "add_citation",
            json!({"source": source, "page": "vue 12", "record_number": "3", "confidence": "high", "supports": [{"class": "person", "id": person}]}),
        ),
    ];
    let (prepared, result) = s.write(&changes);
    let text = |i: usize| prepared[i]["change"].as_str().unwrap().to_owned();
    assert!(
        text(0).starts_with("Add an event: type “Census”"),
        "{}",
        text(0)
    );
    assert!(
        text(0).contains(place["name"].as_str().unwrap()),
        "{}",
        text(0)
    );
    assert!(text(1).contains("Louis") && text(1).contains(" → "));
    assert!(
        text(2).contains("Martin") && text(2).contains("1801"),
        "{}",
        text(2)
    );
    assert_eq!(result["isError"], json!(false), "{result}");
    let result = said(&result);
    let id = |i: usize| result["saved"][i]["id"].clone();
    let event = s.ask(ALL, "get_event", json!({"id": id(0)}));
    assert_eq!(event["date"], json!("1850-03-12"));
    assert_eq!(event["participants"][0]["id"], person);
    let citation = s.ask(ALL, "get_citation", json!({"id": id(3)}));
    assert_eq!(citation["record_number"], json!("3"));
    assert_eq!(citation["supports"][0]["id"], person);
    let read = s.ask(ALL, "get_person", json!({"id": person}));
    assert!(
        read["name"].as_str().unwrap().contains("Louis"),
        "{}",
        read["name"]
    );
    // The copy is the tree as it was.
    let copies = s.copies();
    assert_eq!(copies.len(), 1);
    assert_eq!(
        result["copy_of_the_tree_before"],
        json!(copies[0].display().to_string())
    );
    assert_eq!(std::fs::read(&copies[0]).unwrap(), before);
    assert!(!saga_db::utils::lock_path(&s.tree()).exists());

    // The rest of what can be changed, on what was just added.
    let image = s.dir.join("record.png");
    RgbImage::new(4, 4).save(&image).unwrap();
    changes = vec![
        (
            "add_family",
            json!({"mother": id(2), "add_children": [person], "relationship": "married"}),
        ),
        (
            "add_participant",
            json!({"event": id(0), "person": id(2), "role": "witness"}),
        ),
        ("edit_event", json!({"id": id(0), "date": "1851"})),
        (
            "edit_citation",
            json!({"id": id(3), "record_number": "4", "date": "1850"}),
        ),
        (
            "add_media",
            json!({"file": image, "title": "Acte", "to": {"class": "citation", "id": id(3)}}),
        ),
        (
            "attach",
            json!({"what": {"class": "citation", "id": id(3)}, "to": {"class": "event", "id": id(0)}}),
        ),
        ("add_source", json!({"title": "Registre"})),
    ];
    let (prepared, result) = s.write(&changes);
    assert_eq!(result["isError"], json!(false), "{result}");
    assert_eq!(prepared[2]["before"]["date"], json!("1850-03-12"));
    assert_eq!(prepared[2]["after"]["date"], json!("1851"));
    let saved = said(&result);
    let event = s.ask(ALL, "get_event", json!({"id": id(0)}));
    assert_eq!(len(&event["participants"]), 2);
    assert_eq!(event["date"], json!("1851"));
    assert_eq!(event["citations"][0]["id"], id(3));
    let citation = s.ask(ALL, "get_citation", json!({"id": id(3)}));
    assert_eq!(citation["record_number"], json!("4"));
    assert_eq!(citation["media"][0]["title"], json!("Acte"));
    let family = s.ask(ALL, "get_family", json!({"id": saved["saved"][0]["id"]}));
    assert_eq!(family["children"][0]["id"], person);
    let media = saved["saved"][4]["id"].clone();
    let (_, result) = s.write(&[
        (
            "save_transcription",
            json!({"media": media, "text": "L'an mil huit cent"}),
        ),
        ("edit_media", json!({"id": media, "title": "Naissance"})),
        (
            "edit_family",
            json!({"id": saved["saved"][0]["id"], "relationship": "Unmarried"}),
        ),
    ]);
    assert_eq!(result["isError"], json!(false), "{result}");
    let media = s.ask(ALL, "get_media", json!({"id": media}));
    // The image shows one record: the text is with its citation.
    let records = &media["record_transcriptions"];
    assert_eq!(records[0]["citation"], id(3));
    assert_eq!(records[0]["text"], json!("L'an mil huit cent"));
    assert!(media.get("transcription").is_none());
    let (_, result) = s.write(&[(
        "save_transcription",
        json!({"citation": id(3), "text": "L'an mil huit cent dix", "translation": "In 1810"}),
    )]);
    assert_eq!(result["isError"], json!(false), "{result}");
    let citation = s.ask(ALL, "get_citation", json!({"id": id(3)}));
    assert_eq!(citation["transcription"], json!("L'an mil huit cent dix"));
    assert_eq!(citation["translation"], json!("In 1810"));
    assert_eq!(media["title"], json!("Naissance"));
}

/// The address of a record becomes a link of its citation, beside its other notes and links, and is shown before it is saved.
#[test]
fn the_address_of_a_record_is_added_to_its_citation() {
    let s = Session::new("address");
    let source = s.ask(ALL, "search_sources", json!({"limit": 1}))["items"][0]["id"].clone();
    let first = "https://archives.example.org/ark:/1/abc/12?vue=(3)";
    let second = "https://archives.example.org/ark:/1/abc/13";
    let (prepared, result) = s.write(&[(
        "add_citation",
        json!({"source": source, "page": "vue 12", "address": first}),
    )]);
    let text = prepared[0]["change"].as_str().unwrap();
    assert!(text.contains(&format!("links “{first}”")), "{text}");
    let id = said(&result)["saved"][0]["id"].clone();
    let citation = |id: &Value| s.ask(ALL, "get_citation", json!({"id": id}));
    let read = citation(&id);
    assert_eq!(read["links"], json!([first]));
    // One note, as for a link pasted in Saga.
    assert_eq!(len(&read["notes"]), 1);
    assert_eq!(read["notes"][0]["text"], json!(first));

    // The link it has already is not written twice; the rest of the change is made.
    let (_, result) = s.write(&[(
        "edit_citation",
        json!({"id": id, "page": "vue 13", "address": first}),
    )]);
    assert_eq!(result["isError"], json!(false), "{result}");
    let read = citation(&id);
    assert_eq!(read["page"], json!("vue 13"));
    assert_eq!(len(&read["notes"]), 1);

    let (prepared, _) = s.write(&[("edit_citation", json!({"id": id, "address": second}))]);
    let text = prepared[0]["change"].as_str().unwrap();
    assert!(text.contains(&format!("links + “{second}”")), "{text}");
    let read = citation(&id);
    assert_eq!(read["links"], json!([first, second]));
    assert_eq!(read["page"], json!("vue 13"));

    let refused = |address: &str| {
        let edit = call("edit_citation", json!({"id": id, "address": address}));
        let result = &s.talk_as(ALL, true, &[edit])[0]["result"];
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    };
    assert!(refused(second).contains("changes nothing"));
    for address in [
        "",
        "vue 12",
        "archives.example.org/12",
        "https://",
        "javascript:alert(1)",
        "see https://archives.example.org/12",
        "https://archives.example.org/1 https://archives.example.org/2",
    ] {
        assert!(refused(address).contains("not a web address"), "{address}");
    }
}

/// What stands for the Saga that has the tree open: it writes each proposal as the window does, `refusal` in place of the changes after the first `accepted`.
fn open_saga(
    path: &Path,
    accepted: usize,
    refusal: Option<Refusal>,
) -> (Door, std::thread::JoinHandle<Vec<Option<String>>>) {
    let (proposals, received) = channel::<Proposal>();
    let (ready, opened) = channel();
    let tree = path.to_owned();
    let window = std::thread::spawn(move || {
        let mut open = tree::open(&tree, false).unwrap();
        ready.send(()).unwrap();
        let mut undone = Vec::new();
        for proposal in received {
            assert!(proposal.take());
            let changes: Vec<Change> = proposal
                .changes
                .iter()
                .map(|change| Change::from_json(change).unwrap())
                .collect();
            let written = accepted.min(changes.len());
            for change in &changes[..written] {
                saga_usecases::assistant::write(&mut open.db, change).unwrap();
            }
            undone.push(saga_usecases::edit::undo_label(&open.db));
            let refusal = refusal.clone().filter(|_| written < changes.len());
            proposal.answer(Saved { written, refusal });
        }
        open.db.close().unwrap();
        undone
    });
    opened.recv().unwrap();
    (Door::open(path, proposals).unwrap(), window)
}

/// The Saga that has the tree open writes the changes, and the tree is copied as it was before them.
#[test]
fn a_change_is_saved_while_the_tree_is_open() {
    let s = Session::new("open-write");
    let (door, window) = open_saga(&s.tree(), usize::MAX, None);
    let (_, result) = s.write(&[
        ("edit_event", json!({"id": "E0000", "description": "Vu"})),
        ("add_source", json!({"title": "Registre"})),
    ]);
    let result = said(&result);
    assert_eq!(len(&result["saved"]), 2);
    assert!(result["undo"].as_str().unwrap().contains("one by one"));
    let source = result["saved"][1]["id"].clone();
    // Read while it is still open.
    let event = s.ask(ALL, "get_event", json!({"id": "E0000"}));
    assert_eq!(event["description"], json!("Vu"));
    drop(door);
    let undone = window.join().unwrap();
    assert!(undone[0].is_some(), "it can be undone");

    let found = s.ask(ALL, "search_sources", json!({"text": "Registre"}));
    assert_eq!(found["items"][0]["id"], source);
    let copies = s.copies();
    assert_eq!(copies.len(), 1);
    let before = tree::read(&copies[0], false).unwrap();
    let event = before.get_event_from_saga_id("E0000").unwrap();
    assert_ne!(event.unwrap().description, "Vu");
}

/// What the open Saga refuses is told, with what it saved before.
#[test]
fn what_the_open_saga_refuses_is_told() {
    let s = Session::new("editing");
    let changes = [
        ("edit_event", json!({"id": "E0000", "description": "Vu"})),
        ("edit_event", json!({"id": "E0001", "description": "Lu"})),
    ];
    let text = |accepted, refusal| {
        let (door, window) = open_saga(&s.tree(), accepted, Some(refusal));
        let (_, result) = s.write(&changes[..]);
        assert_eq!(result["isError"], json!(true), "{result}");
        drop(door);
        window.join().unwrap();
        result["content"][0]["text"].as_str().unwrap().to_owned()
    };
    let nothing = text(0, Refusal::Editing);
    assert!(nothing.starts_with("Nothing is saved"), "{nothing}");
    assert!(nothing.contains("editor of Saga"), "{nothing}");
    let one = text(1, Refusal::Changed);
    assert!(one.starts_with("The change 2 is not saved"), "{one}");
    assert!(one.contains("E0000"), "{one}");
    let description = |id| s.ask(ALL, "get_event", json!({"id": id}))["description"].clone();
    assert_eq!(description("E0000"), json!("Vu"));
    assert_ne!(description("E0001"), json!("Lu"));
}

/// Nothing is written while the tree is open in a Saga that does not answer, when it has changed since, or when the text the user reads is not Saga's.
#[test]
fn a_save_that_is_not_what_was_shown_is_refused() {
    let s = Session::new("refuse");
    let edit = call("edit_event", json!({"id": "E0000", "description": "Vu"}));
    let prepared = said(&s.talk_as(ALL, true, std::slice::from_ref(&edit))[0]["result"]);
    let save = accept(std::slice::from_ref(&prepared));
    let refusal = |answers: &[Value]| {
        let result = &answers.last().unwrap()["result"];
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    };
    let before = std::fs::read(s.tree()).unwrap();

    let open = tree::open(&s.tree(), false).unwrap();
    let text = refusal(&s.talk_as(ALL, true, &[edit.clone(), save.clone()]));
    assert!(text.contains("open in Saga"), "{text}");
    drop(open);
    saga_db::utils::clear_lock_file(&s.tree());

    let mut other = save.clone();
    other["params"]["arguments"]["changes"][0]["change"] = json!("Edit an event: nothing much");
    let text = refusal(&s.talk_as(ALL, true, &[edit.clone(), other]));
    assert!(
        text.contains(prepared["change"].as_str().unwrap()),
        "{text}"
    );
    assert_eq!(std::fs::read(s.tree()).unwrap(), before);

    let answers = s.talk_as(
        ALL,
        true,
        &[
            edit.clone(),
            call("get_event", json!({"id": "E0000"})),
            save.clone(),
            save,
            call("get_event", json!({"id": "E0000"})),
        ],
    );
    assert_eq!(answers[2]["result"]["isError"], json!(false), "{answers:?}");
    assert!(refusal(&answers[..4]).contains("saved already"));
    assert_eq!(said(&answers[4]["result"])["description"], json!("Vu"));
    assert_eq!(s.copies().len(), 1);

    // Prepared before the change of another, saved after it.
    let mut stale = std::io::Cursor::new(Vec::new());
    let tree = s.tree();
    struct Later<'a> {
        lines: Vec<String>,
        change: Option<Box<dyn FnOnce() + 'a>>,
    }
    impl std::io::Read for Later<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.lines.is_empty() {
                return Ok(0);
            }
            if self.lines.len() == 1
                && let Some(change) = self.change.take()
            {
                change();
            }
            let line = self.lines.remove(0);
            buf[..line.len()].copy_from_slice(line.as_bytes());
            Ok(line.len())
        }
    }
    let edit = call("edit_event", json!({"id": "E0000", "description": "Lu"}));
    let prepared = said(&s.talk_as(ALL, true, std::slice::from_ref(&edit))[0]["result"]);
    let later = Later {
        lines: vec![format!("{edit}\n"), format!("{}\n", accept(&[prepared]))],
        change: Some(Box::new(|| {
            s.change(|db, txn| {
                let mut event: saga_model::event::Event =
                    db.get_from_saga_id("E0000").unwrap().unwrap();
                event.description = "Encore".to_owned();
                db.commit(&mut event, txn, None);
            })
        })),
    };
    serve(&tree, ALL, true, &mut BufReader::new(later), &mut stale).unwrap();
    let out = String::from_utf8(stale.into_inner()).unwrap();
    assert!(
        out.lines().last().unwrap().contains("has changed since"),
        "{out}"
    );
}

/// What cannot be understood, what the assistant does not see and what changes nothing is refused when it is prepared.
#[test]
fn a_change_that_makes_no_sense_is_refused() {
    let s = Session::new("nonsense");
    let hidden = Shown::default();
    let living = {
        let all = s.ask(ALL, "search_people", json!({"text": "a", "limit": 200}));
        let ids: Vec<Value> = all["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].clone())
            .collect();
        let reads: Vec<Value> = ids
            .iter()
            .map(|id| call("get_person", json!({"id": id})))
            .collect();
        let answers = s.talk(hidden, &reads);
        let hidden = answers
            .iter()
            .position(|a| a["result"]["isError"] == json!(true));
        ids[hidden.expect("a living person")].clone()
    };
    let refused = |shown: Shown, name: &str, arguments: Value| {
        let answers = s.talk_as(shown, true, &[call(name, arguments)]);
        let result = &answers[0]["result"];
        assert_eq!(result["isError"], json!(true), "{result}");
        result["content"][0]["text"].as_str().unwrap().to_owned()
    };
    let text = refused(hidden, "edit_person", json!({"id": living, "given": "X"}));
    assert!(text.contains("left out"), "{text}");
    let attach = json!({"to": {"class": "person", "id": living}, "type": "Census"});
    refused(hidden, "add_event", attach);
    let event = |key: &str, value: &str| {
        let mut arguments = json!({"id": "E0000"});
        arguments[key] = json!(value);
        refused(ALL, "edit_event", arguments)
    };
    assert!(event("type", "Birht").contains("not a type"));
    assert!(event("date", "one day").contains("not understood"));
    assert!(event("place", "P99999").contains("No place"));
    assert!(event("dates", "1850").contains("no “dates”"));
    let same = s.ask(ALL, "get_event", json!({"id": "E0000"}))["type"].clone();
    assert!(event("type", same.as_str().unwrap()).contains("changes nothing"));
    let file = json!({"file": "/nowhere/record.png", "to": {"class": "event", "id": "E0000"}});
    assert!(refused(ALL, "add_media", file).contains("not a file"));
    assert!(refused(ALL, "save_changes", json!({"changes": []})).contains("changes"));
}

/// Someone the assistant would not see once saved is prepared all the same, and it is told.
#[test]
fn a_new_living_person_is_said_to_be_hidden() {
    let s = Session::new("newborn");
    let add = call(
        "add_person",
        json!({"given": "Zoe", "surname": "Martin", "birth": {"date": "2020"}}),
    );
    let answers = s.talk_as(Shown::default(), true, &[add]);
    let answer = said(&answers[0]["result"]);
    assert!(answer["hidden"].is_string(), "{answer}");
    assert!(answer["change"].as_str().unwrap().contains("Zoe, Martin"));
}
