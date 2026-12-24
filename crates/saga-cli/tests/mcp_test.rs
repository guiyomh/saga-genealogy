//! `saga mcp` (`saga_cli::mcp`): what an assistant reads of a tree, and what it does not.

use std::io::BufReader;
use std::path::{Path, PathBuf};

use base64::Engine;
use image::{DynamicImage, GenericImageView, Rgb, RgbImage};
use saga_cli::mcp::{Shown, serve};
use saga_db::user::NoUser;
use saga_db::{DbGeneric, recentfiles};
use saga_model::citation::Citation;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_usecases::{exchange, tree};
use serde_json::{Value, json};

const ALL: Shown = Shown {
    living: true,
    private: true,
};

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
        let example =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../upstream/data/tests/example.gramps");
        exchange::import_new_db(&example, &session.tree(), Box::new(NoUser))
            .expect("import example.gramps");
        session
    }

    fn tree(&self) -> PathBuf {
        self.dir.join("family.saga")
    }

    /// The answers to messages sent one after the other.
    fn talk(&self, shown: Shown, messages: &[Value]) -> Vec<Value> {
        let input: String = messages.iter().map(|m| format!("{m}\n")).collect();
        let mut out = Vec::new();
        serve(
            &self.tree(),
            shown,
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

fn said(result: &Value) -> Value {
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
    serve(&s.tree(), ALL, &mut input, &mut out).unwrap();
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
    assert_eq!(tools.len(), 10);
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
