//! What a GEDCOM file says of a tree where every field has a value, whether it follows the standard, and what comes back from it. The specification is `docs/specs/exporter.md`.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use common::standard551::deviations;
use common::{TempDir, example_db};
use saga_calc::records::{Act, is_record};
use saga_db::DbGeneric;
use saga_db::dbconst::{ALL_KEYS, ObjKey};
use saga_db::txn::DbTxn;
use saga_db::user::NoUser;
use saga_model::attribute::Attribute;
use saga_model::attrtype::AttributeType;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::refbase::RefBase;
use saga_model::repo::Repository;
use saga_model::reporef::RepoRef;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::srcmediatype::SourceMediaType;
use saga_usecases::exchange::{ExportChoice, ExportFormat, ImportReport, export_tree, import_file};
use saga_usecases::records::mark_record;
use serde_json::Value;

/// The tree of `data/every-field.gramps`.
fn every_field() -> DbGeneric {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/every-field.gramps");
    let mut db = DbGeneric::new();
    import_file(&mut db, &file, None, Box::new(NoUser)).unwrap();
    db
}

/// The GEDCOM file written for the tree.
fn written(dir: &TempDir, db: &DbGeneric, with_private: bool) -> String {
    let choice = ExportChoice {
        format: ExportFormat::Gedcom,
        hide_living: false,
        private: !with_private,
        ..ExportChoice::default()
    };
    let report = export_tree(db, &dir.file("written"), &choice, &mut NoUser).unwrap();
    std::fs::read_to_string(report.path).unwrap()
}

/// The tree of a GEDCOM file, and what its import reports.
fn read(dir: &TempDir, text: &str) -> (DbGeneric, ImportReport) {
    let path = dir.file("read.ged");
    std::fs::write(&path, text).unwrap();
    let mut db = DbGeneric::new();
    let report = import_file(&mut db, &path, None, Box::new(NoUser)).unwrap();
    (db, report)
}

/// How a record is called in the others: what it says, since its number may change.
fn label(record: &Value) -> String {
    let text = |path: &str| {
        record
            .pointer(path)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let class = text("/_class");
    let name = match class.as_str() {
        "Person" => text("/primary_name/first_name"),
        "Event" => format!(
            "{} {} {}",
            record["type"]["value"],
            text("/type/string"),
            text("/description")
        ),
        "Citation" => text("/page"),
        "Source" | "Place" => text("/title"),
        "Media" => text("/desc"),
        "Note" => text("/text/string"),
        _ => text("/name"),
    };
    format!("{class} {}", name.lines().next().unwrap_or_default())
}

/// Each thing that the records say, and how many times: a value, or a whole attribute, name or link with what is in it. A citation counts once, since GEDCOM writes it wherever it is cited.
fn facts(db: &DbGeneric) -> BTreeMap<String, usize> {
    let rows = |key: ObjKey| db.iter_raw_data(key).map(|row| row.unwrap());
    let labels: BTreeMap<String, String> = ALL_KEYS
        .into_iter()
        .flat_map(|key| {
            rows(key)
                .map(|(handle, record)| (handle, label(&record)))
                .collect::<Vec<_>>()
        })
        .collect();
    let mut facts = BTreeMap::new();
    for key in ALL_KEYS {
        for (_, mut record) in rows(key) {
            let who = label(&record);
            name_links(&mut record, &labels);
            forget_date_texts(&mut record);
            let Value::Object(mut fields) = record else {
                panic!()
            };
            if let Some(Value::Object(name)) = fields.remove("primary_name") {
                fields.extend(
                    name.into_iter()
                        .map(|(part, value)| (format!("name.{part}"), value)),
                );
            }
            for (field, value) in fields {
                if ["handle", "change", "saga_id", "_class", "gramps_id"].contains(&field.as_str())
                    || is_nothing(&value)
                {
                    continue;
                }
                let values = match value {
                    Value::Array(list) => list,
                    value => vec![value],
                };
                for value in values {
                    let count: &mut usize = facts
                        .entry(format!("{who}: {field} {}", said(&value)))
                        .or_default();
                    *count = if key == ObjKey::Citation {
                        1
                    } else {
                        *count + 1
                    };
                }
            }
        }
    }
    facts
}

fn name_links(value: &mut Value, labels: &BTreeMap<String, String>) {
    match value {
        Value::String(text) => {
            if let Some(label) = labels.get(text) {
                *text = format!("<{label}>");
            }
        }
        Value::Array(list) => list.iter_mut().for_each(|v| name_links(v, labels)),
        Value::Object(map) => map.values_mut().for_each(|v| name_links(v, labels)),
        _ => {}
    }
}

/// A date that is understood keeps the words of the file too.
fn forget_date_texts(value: &mut Value) {
    match value {
        Value::Array(list) => list.iter_mut().for_each(forget_date_texts),
        Value::Object(map) => {
            if map.get("sortval").is_some_and(|sort| *sort != 0) {
                map.remove("text");
            }
            map.values_mut().for_each(forget_date_texts);
        }
        _ => {}
    }
}

fn is_nothing(value: &Value) -> bool {
    match value {
        Value::Null | Value::Bool(false) => true,
        Value::String(text) => text.is_empty(),
        Value::Array(list) => list.iter().all(is_nothing),
        Value::Object(map) => map.iter().all(|(k, v)| k == "_class" || is_nothing(v)),
        Value::Number(_) | Value::Bool(true) => false,
    }
}

/// A value in a few words: without the fields that say nothing.
fn said(value: &Value) -> String {
    match value {
        Value::Array(list) => list.iter().map(said).collect::<Vec<_>>().join(" "),
        Value::Object(map) => {
            let fields = map.iter().filter(|(k, v)| *k != "_class" && !is_nothing(v));
            let fields: Vec<String> = fields.map(|(k, v)| format!("{k}={}", said(v))).collect();
            format!("({})", fields.join(", "))
        }
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// What is in `before` and not in `after`.
fn missing(before: &BTreeMap<String, usize>, after: &BTreeMap<String, usize>) -> Vec<String> {
    let less = before
        .iter()
        .filter(|(fact, n)| after.get(*fact).unwrap_or(&0) < n);
    less.map(|(fact, _)| fact.clone()).collect()
}

#[test]
fn every_line_follows_the_standard() {
    let dir = TempDir::new("gedcom-standard");
    for db in [every_field(), example_db()] {
        let wrong = deviations(&written(&dir, &db, true));
        assert!(
            wrong.is_empty(),
            "{} lines\n{}",
            wrong.len(),
            wrong[..wrong.len().min(60)].join("\n")
        );
    }
}

/// The facts of the list without their value: "Person Jean: tag_list".
fn short(facts: &[String]) -> Vec<String> {
    let short = facts.iter().map(|fact| {
        let (who, said) = fact.split_once(": ").unwrap();
        format!("{who}: {}", said.split(' ').next().unwrap())
    });
    short.collect::<BTreeSet<_>>().into_iter().collect()
}

/// What an import says, without the lines of the file.
fn reported(report: &ImportReport) -> Vec<&str> {
    report
        .messages
        .iter()
        .map(|m| m.title.split("   ").next().unwrap())
        .collect()
}

#[test]
fn only_the_known_losses_are_missing_when_it_comes_back() {
    let dir = TempDir::new("gedcom-back");
    let db = every_field();
    let text = written(&dir, &db, true);
    assert!(text.contains("2 _STATUS COMPLETED\n"), "{text}");
    let (back, report) = read(&dir, &text);
    let (before, after) = (facts(&db), facts(&back));
    let lost = missing(&before, &after);
    let expected = [
        "Citation K_page8_place: confidence",
        "Citation K_page8_place: date",
        "Citation K_page8_place: page",
        "Citation K_page8_place: source_handle",
        "Citation K_page: tag_list",
        "Event 12  K_ev_desc: place",
        "Event 12  K_ev_desc: tag_list",
        "Event 42  K_resi_desc: place",
        "Family : tag_list",
        "Media K_mdesc: checksum",
        "Media K_mdesc: tag_list",
        "Person Jean: address_list",
        "Person Jean: event_ref_list",
        "Person Jean: name.famnick",
        "Person Jean: name.group_as",
        "Person Jean: name.surname_list",
        "Person Jean: tag_list",
        "Place : name",
        "Place : place_type",
        "Place K_ptitle: alt_loc",
        "Place K_ptitle: alt_names",
        "Place K_ptitle: citation_list",
        "Place K_ptitle: code",
        "Place K_ptitle: lat",
        "Place K_ptitle: long",
        "Place K_ptitle: media_list",
        "Place K_ptitle: name",
        "Place K_ptitle: note_list",
        "Place K_ptitle: place_type",
        "Place K_ptitle: placeref_list",
        "Place K_ptitle: title",
        "Place K_ptitle: urls",
        "Repository K_repo: type",
        "Repository K_repo: urls",
        "Source K_stitle: tag_list",
        "Tag K_tag: color",
        "Tag K_tag: name",
        "Tag K_tag: priority",
    ];
    assert_eq!(short(&lost), expected, "{lost:#?}");
    let new = missing(&after, &before);
    let expected = [
        "Event 11  : date",
        "Event 11  : type",
        "Event 12  K_ev_desc: citation_list",
        "Event 12  K_ev_desc: media_list",
        "Event 12  K_ev_desc: note_list",
        "Event 12  K_ev_desc: place",
        "Event 42  : attribute_list",
        "Event 42  : date",
        "Event 42  : note_list",
        "Event 42  : place",
        "Event 42  : type",
        "Event 42  K_resi_desc: media_list",
        "Event 42  K_resi_desc: place",
        "Media K_mdesc: note_list",
        "Note Records not imported into INDI (individual) Gramps ID I0001:: format",
        "Note Records not imported into INDI (individual) Gramps ID I0001:: text",
        "Note Records not imported into INDI (individual) Gramps ID I0001:: type",
        "Note Records not imported into OBJE (multi-media object) Gramps ID O0001:: format",
        "Note Records not imported into OBJE (multi-media object) Gramps ID O0001:: text",
        "Note Records not imported into OBJE (multi-media object) Gramps ID O0001:: type",
        "Person Jean: event_ref_list",
        "Person Jean: name.surname_list",
        "Person Jean: note_list",
        "Person Luc: event_ref_list",
        "Place K_paltname, K_pcountry: lat",
        "Place K_paltname, K_pcountry: long",
        "Place K_paltname, K_pcountry: name",
        "Place K_paltname, K_pcountry: note_list",
        "Place K_paltname, K_pcountry: place_type",
        "Place K_paltname, K_pcountry: title",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: alt_loc",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: name",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: place_type",
        "Place K_street, K_locality, K_city, K_state, K_postal, K_country: title",
        "Repository K_repo: type",
    ];
    assert_eq!(short(&new), expected, "{new:#?}");
    // The link to the birth has given its note and its source to the event, and kept the rest.
    let link = "Person Jean: event_ref_list (attribute_list=(type=(value=10), value=K_age) (type=(value=0, string=K_erattr_t), value=K_erattr_v), ref=<Event 12  K_ev_desc>, role=(value=1))";
    assert!(new.contains(&link.to_owned()), "{new:#?}");
    // Nothing about the words of Saga.
    assert_eq!(
        reported(&report),
        [
            "ADDR element ignored ' K_county'",
            "Could not import /x/K_file.png"
        ]
    );
}

#[test]
fn an_import_says_nothing_of_the_words_of_saga() {
    let dir = TempDir::new("gedcom-words");
    let (_, report) = read(&dir, &written(&dir, &example_db(), true));
    let about: Vec<&str> = reported(&report)
        .into_iter()
        .filter(|said| !said.starts_with("Could not import"))
        .collect();
    assert_eq!(about, [""; 0]);
}

/// A tree with one person, whose birth is told by the citations, each with these notes.
fn with_notes(citations: usize, notes: &[(NoteType, &str, bool)]) -> DbGeneric {
    let mut db = DbGeneric::new();
    let mut trans = DbTxn::new("test", false);
    let mut handles = Vec::new();
    for (kind, text, private) in notes {
        let mut note = Note::new(text);
        note.set_type(kind.clone());
        note.private = *private;
        db.add_note(&mut note, &mut trans, true).unwrap();
        handles.push(note.handle.unwrap());
    }
    let mut source = Source::new();
    source.set_title("Register".to_owned());
    db.add_source(&mut source, &mut trans, true).unwrap();
    let mut person = Person::new();
    person.set_primary_name(name("Jean"));
    for page in 1..=citations {
        let mut citation = Citation::new();
        citation.set_reference_handle(source.handle.clone());
        citation.set_page(format!("p. {page}"));
        citation.note_list.clone_from(&handles);
        db.add_citation(&mut citation, &mut trans, true).unwrap();
        let mut event = Event::new();
        event.set_type(EventType::from_value(EventType::CENSUS));
        event.add_citation(citation.handle.unwrap());
        db.add_event(&mut event, &mut trans, true).unwrap();
        let mut event_ref = EventRef::new();
        event_ref.set_reference_handle(event.handle);
        person.add_event_ref(event_ref);
    }
    db.add_person(&mut person, &mut trans, true).unwrap();
    db
}

fn name(first: &str) -> Name {
    let mut name = Name::new();
    name.set_first_name(first.to_owned());
    name
}

/// The type, the text and the privacy of the notes, sorted.
fn notes(db: &DbGeneric) -> Vec<(String, String, bool)> {
    let notes = db.iter_notes().map(Result::unwrap);
    let mut notes: Vec<_> = notes
        .map(|note| (note.r#type.xml_str(), note.get(), note.private))
        .collect();
    notes.sort();
    notes
}

fn note_type(value: i32) -> NoteType {
    NoteType::from_value(value)
}

#[test]
fn a_transcription_is_the_text_of_the_source_and_a_translation_a_note() {
    let dir = TempDir::new("gedcom-texts");
    let db = with_notes(
        1,
        &[
            (note_type(NoteType::SOURCE_TEXT), "First text", false),
            (
                note_type(NoteType::TRANSCRIPT),
                "L'an mil huit cent\ncinquante, @ Laon",
                true,
            ),
            (NoteType::from_xml_str("Translation"), "In the year", false),
            (note_type(NoteType::SOURCE_TEXT), "Second text", false),
        ],
    );
    let text = written(&dir, &db, true);
    let data = "3 DATA\n4 TEXT First text\n5 _TYPE Source text\n4 TEXT L'an mil huit cent\n5 CONT cinquante, @@ Laon\n5 _TYPE Transcript\n5 _PRIV Y\n4 TEXT Second text\n5 _TYPE Source text\n3 NOTE @N";
    assert!(text.contains(data), "{text}");
    assert_eq!(
        text.matches(" NOTE In the year\n1 _TYPE Translation\n")
            .count(),
        1
    );
    assert_eq!(text.matches("cinquante").count(), 1);
    let (back, report) = read(&dir, &text);
    assert_eq!(notes(&back), notes(&db));
    assert_eq!(reported(&report), [""; 0]);
}

#[test]
fn a_transcription_that_three_records_have_stays_one_note() {
    let dir = TempDir::new("gedcom-one-text");
    let long = "L'an mil huit cent cinquante, le douze mars à huit heures, est comparu @ la mairie.\n\n  Jean Martin, journalier \n".repeat(40);
    let db = with_notes(3, &[(note_type(NoteType::TRANSCRIPT), &long, false)]);
    let (back, _) = read(&dir, &written(&dir, &db, true));
    assert_eq!(notes(&back), notes(&db));
    for citation in back.iter_citations().map(Result::unwrap) {
        assert_eq!(citation.note_list.len(), 1);
    }
    assert_eq!(back.get_number_of_citations(), 3);
}

#[test]
fn a_citation_that_is_not_the_record_of_one_event_stays_so() {
    let dir = TempDir::new("gedcom-not-the-record");
    let mut db = with_notes(2, &[]);
    let citation = db.iter_citations().next().unwrap().unwrap();
    let mut trans = DbTxn::new("test", false);
    for mut event in db.iter_events().map(Result::unwrap).collect::<Vec<_>>() {
        event.set_type(EventType::from_value(EventType::BURIAL));
        event.citation_list = vec![citation.handle.clone().unwrap()];
        event.set_description("Another".to_owned());
        if event.saga_id.as_deref() == Some("E0000") {
            event.set_description("Marked".to_owned());
            // Without its source it is not written, nor what the event says of it.
            let mut lost = Citation::new();
            db.add_citation(&mut lost, &mut trans, true).unwrap();
            event.add_citation(lost.handle.clone().unwrap());
            mark_record(&db, &mut event, &citation, false);
            mark_record(&db, &mut event, &lost, false);
        }
        db.commit_event(&mut event, &mut trans, None);
    }
    let text = written(&dir, &db, true);
    assert!(deviations(&text).is_empty(), "{text}");
    let (back, report) = read(&dir, &text);
    assert_eq!(reported(&report), [""; 0]);
    assert_eq!(text.matches("_LINK Y").count(), 1);
    let mut found = BTreeMap::new();
    for event in back.iter_events().map(Result::unwrap) {
        let citation = back
            .get_citation_from_handle(&event.citation_list[0])
            .unwrap();
        assert!(citation.attribute_list.is_empty());
        let is = is_record(&back, &event, &citation, Act::Death);
        found.insert(event.description, is);
    }
    let wanted = [("Another", true), ("Marked", false)];
    assert_eq!(
        found,
        wanted.map(|(what, is)| (what.to_owned(), is)).into(),
        "{text}"
    );
}

/// The notes of an image and of its record are often one.
#[test]
fn a_transcription_that_something_else_has_stays_one_note() {
    let dir = TempDir::new("gedcom-shared-text");
    let mut db = with_notes(
        2,
        &[(note_type(NoteType::TRANSCRIPT), "In the year", false)],
    );
    let mut person = db.iter_people().next().unwrap().unwrap();
    person.note_list = vec![db.iter_notes().next().unwrap().unwrap().handle.unwrap()];
    let mut trans = DbTxn::new("test", false);
    db.commit_person(&mut person, &mut trans, None);
    let (back, _) = read(&dir, &written(&dir, &db, true));
    assert_eq!(notes(&back), notes(&db));
    let note = back.iter_notes().next().unwrap().unwrap().handle;
    for citation in back.iter_citations().map(Result::unwrap) {
        assert_eq!(citation.note_list.first(), note.as_ref());
    }
    let person = back.iter_people().next().unwrap().unwrap();
    assert_eq!(person.note_list.first(), note.as_ref());
}

/// The tree and the report of the lines of a person in the file of another program.
fn of_another(dir: &TempDir, lines: &str) -> (DbGeneric, ImportReport) {
    read(
        dir,
        &format!(
            "0 HEAD\n1 SOUR Another\n1 GEDC\n2 VERS 5.5.1\n1 CHAR UTF-8\n0 @I1@ INDI\n{lines}0 @M1@ OBJE\n1 FILE https://a.example/x.jpg\n2 FORM jpg\n0 TRLR\n"
        ),
    )
}

#[test]
fn the_words_of_another_program_are_not_taken_for_those_of_saga() {
    let dir = TempDir::new("gedcom-another");
    for lines in [
        "1 OBJE @M1@\n2 _CROP 10 20 300 400\n",
        "1 OBJE\n2 FILE https://a.example/y.jpg\n2 FORM jpg\n2 _TYPE PHOTO\n",
    ] {
        let (db, report) = of_another(&dir, lines);
        assert_eq!(reported(&report).len(), 1, "{lines}");
        let person = db.iter_people().next().unwrap().unwrap();
        assert_eq!(person.media_list[0].rect, None);
    }
    let (db, _) = of_another(&dir, "1 BAPM\n2 TYPE Yearly feast\n2 _ATTR five\n");
    let event = db.iter_events().next().unwrap().unwrap();
    assert_eq!(event.description, "Yearly feast");
    assert_eq!(event.attribute_list[0].r#type.xml_str(), "");
}

#[test]
fn without_private_data_no_word_of_saga_tells_them() {
    let dir = TempDir::new("gedcom-no-private");
    let text = written(&dir, &every_field(), false);
    for private in [
        "_PRIV",
        "K_evtime",
        "K_mrin",
        "K_sattr_v",
        "K_cattr_private",
        "K_note_cit_text2",
    ] {
        assert!(
            written(&dir, &every_field(), true).contains(private),
            "{private}"
        );
        assert!(!text.contains(private), "{private}");
    }
}

#[test]
fn an_owner_without_a_name_is_unknown_and_has_no_rights() {
    let dir = TempDir::new("gedcom-owner");
    let text = written(&dir, &with_notes(1, &[]), true);
    assert!(
        text.contains("0 @SUBM@ SUBM\n1 NAME Unknown\n1 _NONE Y\n"),
        "{text}"
    );
    assert!(!text.contains("COPR"));
    let (back, _) = read(&dir, &text);
    assert_eq!(back.get_researcher().get_name(), "");
    let named = text.replace("1 _NONE Y\n", "");
    let (back, _) = read(&dir, &named);
    assert_eq!(back.get_researcher().get_name(), "Unknown");
}

#[test]
fn a_description_that_repeats_the_type_of_the_event_stays() {
    let dir = TempDir::new("gedcom-baptism");
    for description in ["", "Baptism"] {
        let mut db = with_notes(1, &[]);
        let mut trans = DbTxn::new("test", false);
        let mut event = db.iter_events().next().unwrap().unwrap();
        event.set_type(EventType::from_value(EventType::BAPTISM));
        event.set_description(description.to_owned());
        event.citation_list.clear();
        db.commit_event(&mut event, &mut trans, None);
        let text = written(&dir, &db, true);
        assert!(text.contains("2 TYPE Baptism\n"), "{text}");
        assert!(deviations(&text).is_empty(), "{text}");
        let (back, report) = read(&dir, &text);
        assert_eq!(reported(&report), [""; 0]);
        let event = back.iter_events().next().unwrap().unwrap();
        assert_eq!(event.description, description);
    }
}

#[test]
fn a_nickname_keeps_its_note_and_its_source() {
    let dir = TempDir::new("gedcom-nickname");
    let mut db = with_notes(
        1,
        &[(note_type(NoteType::GENERAL), "Told by an aunt", false)],
    );
    let mut trans = DbTxn::new("test", false);
    let mut person = db.iter_people().next().unwrap().unwrap();
    let mut nickname = Attribute::new();
    nickname.r#type = AttributeType::from_value(AttributeType::NICKNAME);
    nickname.value = "Jeannot".to_owned();
    nickname.note_list = vec![db.iter_notes().next().unwrap().unwrap().handle.unwrap()];
    nickname.add_citation(db.iter_citations().next().unwrap().unwrap().handle.unwrap());
    person.attribute_list.push(nickname);
    db.commit_person(&mut person, &mut trans, None);
    let (back, _) = read(&dir, &written(&dir, &db, true));
    let person = back.iter_people().next().unwrap().unwrap();
    assert_eq!(person.primary_name.nick, "Jeannot");
    let [nickname] = &person.attribute_list[..] else {
        panic!("{:?}", person.attribute_list);
    };
    assert_eq!(nickname.value, "Jeannot");
    assert_eq!(
        (nickname.note_list.len(), nickname.citation_list.len()),
        (1, 1)
    );
}

#[test]
fn a_medium_that_is_not_known_stays_so() {
    let dir = TempDir::new("gedcom-medium");
    for number in ["", "Box 3"] {
        let mut db = with_notes(1, &[]);
        let mut trans = DbTxn::new("test", false);
        let mut repository = Repository::new();
        repository.set_name("Archives".to_owned());
        db.add_repository(&mut repository, &mut trans, true)
            .unwrap();
        let mut link = RepoRef::new();
        link.set_reference_handle(repository.handle);
        link.set_call_number(number.to_owned());
        link.set_media_type(SourceMediaType::from_value(SourceMediaType::UNKNOWN));
        let mut source = db.iter_sources().next().unwrap().unwrap();
        source.add_repo_reference(link);
        db.commit_source(&mut source, &mut trans, None);
        let (back, _) = read(&dir, &written(&dir, &db, true));
        let source = back.iter_sources().next().unwrap().unwrap();
        let medium = &source.reporef_list[0].media_type;
        assert_eq!(medium.value(), SourceMediaType::UNKNOWN);
    }
}
