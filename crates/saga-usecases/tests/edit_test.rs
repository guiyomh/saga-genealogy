//! The rules of Gramps' editors (`saga_usecases::edit`): the surname guessing, `check_for_existing_family` and the gender guess against what Gramps gives on example.gramps (`port/tools/oracle/edit_fixture.py`), then the checks and transactions of each editor's `save`, and the Undo and Redo labels.

mod common;

use common::{example_db, fixture};
use saga_calc::config::config;
use saga_calc::pyvalue::PyValue;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placename::PlaceName;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_usecases::edit::{
    self, Parent, SaveError, check_for_existing_family, guess_gender, latin_american,
    latin_american_child, north_american, north_american_child,
};
use saga_usecases::person::{self, PersonEdit};
use serde_json::{Value, json};

/// `compact` of the fixture.
fn compact(name: &Name) -> Value {
    let surnames: Vec<Value> = name
        .get_surname_list()
        .iter()
        .map(|s| {
            json!([
                s.get_surname(),
                s.get_prefix(),
                s.get_primary(),
                s.get_origintype().value(),
                s.get_connector()
            ])
        })
        .collect();
    json!([
        surnames,
        name.get_family_nick_name(),
        name.get_group_as(),
        name.get_sort_as()
    ])
}

/// The names `ChildEmbedList` and `EditFamily` guess for a new child or parent, and the duplicate family warning, for every family.
#[test]
fn surname_guessing_matches_gramps() {
    let oracle = fixture("edit_oracle.json");
    let db = example_db();
    let families = oracle["families"].as_object().expect("families");
    assert_eq!(families.len(), db.get_number_of_families());
    for (gid, expected) in families {
        let family = db
            .get_family_from_saga_id(gid)
            .expect("read")
            .expect("family");
        assert_eq!(
            compact(&north_american(&db, &family)),
            expected["north_american"],
            "{gid}"
        );
        assert_eq!(
            compact(&latin_american(&db, &family)),
            expected["latin_american"],
            "{gid}"
        );
        assert_eq!(
            compact(&north_american_child(&db, &family)),
            expected["north_american_child"],
            "{gid}"
        );
        assert_eq!(
            compact(&latin_american_child(&db, &family, Parent::Father)),
            expected["latin_american_father"],
            "{gid}"
        );
        assert_eq!(
            compact(&latin_american_child(&db, &family, Parent::Mother)),
            expected["latin_american_mother"],
            "{gid}"
        );
        for add_parent in [false, true] {
            let warned = check_for_existing_family(
                &db,
                family.get_father_handle(),
                family.get_mother_handle(),
                family.handle.as_ref(),
                add_parent,
            )
            .is_some();
            assert_eq!(
                json!(warned),
                expected[if add_parent {
                    "existing_True"
                } else {
                    "existing_False"
                }],
                "{gid} {add_parent}"
            );
        }
    }
}

/// `GenderStats.guess_gender` of every first name of the tree.
#[test]
fn gender_guess_matches_gramps() {
    let oracle = fixture("edit_oracle.json");
    let db = example_db();
    for (given, expected) in oracle["genders"].as_object().expect("genders") {
        assert_eq!(json!(guess_gender(&db, given).code()), *expected, "{given}");
    }
}

/// `behavior.surname-guessing` picks the guess: the father's surname (0), none (1), both (2).
#[test]
fn new_relatives_follow_the_preference() {
    let db = example_db();
    let family = db
        .get_family_from_saga_id("F0001")
        .expect("read")
        .expect("F0001");
    let surnames = |p: &Person| -> Vec<String> {
        p.primary_name
            .get_surname_list()
            .iter()
            .map(|s| s.get_surname().to_owned())
            .collect()
    };
    config()
        .set("behavior.surname-guessing", PyValue::Int(1))
        .expect("set");
    assert_eq!(surnames(&edit::new_child(&db, &family)), vec![""]);
    assert_eq!(surnames(&edit::new_father(&db, &family)), vec![""]);
    config()
        .set("behavior.surname-guessing", PyValue::Int(2))
        .expect("set");
    assert_eq!(
        edit::new_child(&db, &family).primary_name,
        latin_american(&db, &family)
    );
    assert_eq!(edit::new_mother(&db, &family).gender, Person::FEMALE);
    config()
        .set("behavior.surname-guessing", PyValue::Int(0))
        .expect("set");
    assert_eq!(
        edit::new_child(&db, &family).primary_name,
        north_american(&db, &family)
    );
    let father = edit::new_father(&db, &family);
    assert_eq!(father.gender, Person::MALE);
    assert_eq!(father.primary_name, north_american_child(&db, &family));
    assert_eq!(surnames(&edit::new_mother(&db, &family)), vec![""]);
}

fn dialog_title(result: Result<Option<String>, SaveError>) -> String {
    match result {
        Err(SaveError::Dialog { title, .. }) => title,
        other => panic!("expected a dialog, got {other:?}"),
    }
}

fn named(first: &str, surname: &str) -> Person {
    let mut person = edit::empty_person();
    person.primary_name.set_first_name(first);
    let mut s = Surname::new();
    s.set_surname(surname);
    person
        .primary_name
        .set_surname_list(vec![s, Surname::new()]);
    person.gender = Person::FEMALE;
    person
}

/// The white space typed around a name is not saved: Gramps' entries strip it when the field is left (`MonitoredEntry._on_quit`). A name made of spaces only is no data.
#[test]
fn save_person_strips_the_names() {
    let mut db = example_db();
    let mut spaces = edit::empty_person();
    spaces.primary_name.set_first_name("  ");
    spaces.primary_name.set_nick_name(" ");
    assert_eq!(
        dialog_title(edit::save_person(&mut db, &mut spaces)),
        "Cannot save person"
    );

    let mut ada = named(" Ada\u{a0}", "\tLovelace ");
    {
        let name = &mut ada.primary_name;
        name.set_title(" Countess ");
        name.set_suffix(" Jr ");
        name.set_call_name(" Ada ");
        name.set_nick_name(" Enchantress  ");
        name.set_family_nick_name(" Byrons ");
        name.set_group_as(" Byron ");
        let mut surnames = name.get_surname_list().clone();
        surnames[0].set_prefix(" de ");
        surnames[0].set_connector(" y ");
        surnames[1].set_surname("   ");
        name.set_surname_list(surnames);
    }
    let mut other = Name::new();
    other.set_first_name(" Augusta ");
    let mut surname = Surname::new();
    surname.set_surname(" King ");
    other.set_surname_list(vec![surname]);
    ada.alternate_names.push(other);

    edit::save_person(&mut db, &mut ada).expect("save");
    let stored: Person = db
        .get_from_handle(ada.handle.as_ref().expect("handle"))
        .expect("stored");
    let name = &stored.primary_name;
    assert_eq!(
        [
            name.get_first_name(),
            name.get_title(),
            name.get_suffix(),
            name.get_call_name(),
            name.get_nick_name(),
            name.get_family_nick_name(),
            name.get_group_as(),
        ],
        [
            "Ada",
            "Countess",
            "Jr",
            "Ada",
            "Enchantress",
            "Byrons",
            "Byron"
        ]
    );
    let surnames = name.get_surname_list();
    assert_eq!(surnames.len(), 1, "a surname of spaces is an empty one");
    assert_eq!(
        [
            surnames[0].get_surname(),
            surnames[0].get_prefix(),
            surnames[0].get_connector()
        ],
        ["Lovelace", "de", "y"]
    );
    let other = &stored.alternate_names[0];
    assert_eq!(other.get_first_name(), "Augusta");
    assert_eq!(other.get_surname_list()[0].get_surname(), "King");
}

/// What a command gives is stripped too, and the change it announces is the one saved.
#[test]
fn a_command_strips_the_names() {
    let mut db = example_db();
    let edit = PersonEdit {
        given: Some(" Ada ".into()),
        surname: Some(" Lovelace ".into()),
        ..Default::default()
    };
    let prepared = person::prepare(&db, None, &edit).expect("prepare");
    let after: Vec<&str> = prepared.changes.iter().map(|c| c.after.as_str()).collect();
    assert_eq!(after, ["Ada", "Lovelace"]);
    let saved = person::save(&mut db, prepared).expect("save");
    assert_eq!(saved.primary_name.get_first_name(), "Ada");
    assert_eq!(
        saved.primary_name.get_surname_list()[0].get_surname(),
        "Lovelace"
    );
}

/// `EditPerson.save`: an empty person and a used ID are refused; a new person is added with the next ID and its surnames fixed, an unchanged one commits nothing, an edited one is committed; each is one transaction.
#[test]
fn save_person_rules() {
    let mut db = example_db();
    assert_eq!(
        dialog_title(edit::save_person(&mut db, &mut edit::empty_person())),
        "Cannot save person"
    );

    let mut dupe = named("Ada", "Lovelace");
    dupe.set_saga_id(Some("I0044".into()));
    assert_eq!(
        dialog_title(edit::save_person(&mut db, &mut dupe)),
        "Cannot save person. ID already exists."
    );

    let undo_before = db.get_undodb().undo_count();
    let mut ada = named("Ada", "Lovelace");
    let msg = edit::save_person(&mut db, &mut ada).expect("save");
    assert_eq!(msg.as_deref(), Some("Add Person (Lovelace, Ada)"));
    assert_eq!(db.get_undodb().undo_count(), undo_before + 1);
    let stored: Person = db
        .get_from_handle(ada.handle.as_ref().expect("handle"))
        .expect("stored");
    assert!(!stored.get_saga_id().expect("gid").is_empty());
    assert_eq!(
        stored.primary_name.get_surname_list().len(),
        1,
        "the empty surname is dropped"
    );
    assert!(stored.primary_name.get_surname_list()[0].get_primary());

    let mut same = stored.clone();
    assert_eq!(edit::save_person(&mut db, &mut same).expect("save"), None);
    same.primary_name.set_first_name("Augusta Ada");
    assert_eq!(
        edit::save_person(&mut db, &mut same)
            .expect("save")
            .as_deref(),
        Some("Edit Person (Lovelace, Augusta Ada)")
    );
    assert_eq!(
        edit::undo_label(&db).as_deref(),
        Some("Undo Edit Person (Lovelace, Augusta Ada)")
    );
    assert_eq!(edit::redo_label(&db), None);
    assert!(db.undo().expect("undo"));
    assert_eq!(
        edit::undo_label(&db).as_deref(),
        Some("Undo Add Person (Lovelace, Ada)")
    );
    assert_eq!(
        edit::redo_label(&db).as_deref(),
        Some("Redo Edit Person (Lovelace, Augusta Ada)")
    );
}

/// `should_guess_gender`: only a new person of unknown gender.
#[test]
fn gender_guess_only_for_new_people() {
    let db = example_db();
    let mut person = Person::default();
    assert!(edit::should_guess_gender(&person));
    person.gender = Person::MALE;
    assert!(!edit::should_guess_gender(&person));
    let home = db.get_default_person().expect("read").expect("home");
    let mut unknown = home.clone();
    unknown.gender = Person::UNKNOWN;
    assert!(!edit::should_guess_gender(&unknown));
}

fn child_ref(handle: &str) -> ChildRef {
    let mut r = ChildRef::new();
    r.r#ref = Some(handle.to_owned());
    r
}

/// `EditFamily.save`: a parent who is a child, an empty family and a used ID are refused; a new family links its parents and children in one transaction; removing a child unlinks them.
#[test]
fn save_family_rules() {
    let mut db = example_db();
    let a = db
        .get_person_from_saga_id("I0001")
        .expect("read")
        .expect("I0001");
    let b = db
        .get_person_from_saga_id("I0002")
        .expect("read")
        .expect("I0002");
    let c = db
        .get_person_from_saga_id("I0003")
        .expect("read")
        .expect("I0003");
    let (ha, hb, hc) = (
        a.handle.clone().unwrap(),
        b.handle.clone().unwrap(),
        c.handle.clone().unwrap(),
    );

    let new_family = || Family {
        handle: Some(saga_db::id::create_id()),
        ..Default::default()
    };
    let mut f = new_family();
    f.set_father_handle(Some(ha.clone()));
    f.add_child_ref(child_ref(&ha));
    assert_eq!(
        dialog_title(edit::save_family(&mut db, &mut f)),
        "A father cannot be his own child"
    );
    let mut f = new_family();
    f.set_mother_handle(Some(hb.clone()));
    f.add_child_ref(child_ref(&hb));
    assert_eq!(
        dialog_title(edit::save_family(&mut db, &mut f)),
        "A mother cannot be her own child"
    );
    assert_eq!(
        dialog_title(edit::save_family(&mut db, &mut new_family())),
        "Cannot save family"
    );
    let mut f = new_family();
    f.set_father_handle(Some(ha.clone()));
    f.set_saga_id(Some("F0001".into()));
    assert_eq!(
        dialog_title(edit::save_family(&mut db, &mut f)),
        "Cannot save family. ID already exists."
    );

    let undo_before = db.get_undodb().undo_count();
    let mut f = new_family();
    f.set_father_handle(Some(ha.clone()));
    f.set_mother_handle(Some(hb.clone()));
    f.add_child_ref(child_ref(&hc));
    assert_eq!(
        edit::save_family(&mut db, &mut f).expect("save").as_deref(),
        Some("Add Family")
    );
    assert_eq!(db.get_undodb().undo_count(), undo_before + 1);
    let fh = f.handle.clone().unwrap();
    let a: Person = db.get_from_handle(&ha).unwrap();
    let c: Person = db.get_from_handle(&hc).unwrap();
    assert!(a.get_family_handle_list().contains(&fh));
    assert!(c.get_parent_family_handle_list().contains(&fh));
    assert!(!f.get_saga_id().unwrap().is_empty());

    let mut edited: Family = db.get_from_handle(&fh).unwrap();
    edited.remove_child_handle(&hc);
    edited.set_mother_handle(None);
    assert_eq!(
        edit::save_family(&mut db, &mut edited)
            .expect("save")
            .as_deref(),
        Some("Edit Family")
    );
    let b: Person = db.get_from_handle(&hb).unwrap();
    let c: Person = db.get_from_handle(&hc).unwrap();
    assert!(!b.get_family_handle_list().contains(&fh));
    assert!(!c.get_parent_family_handle_list().contains(&fh));
    let mut same: Family = db.get_from_handle(&fh).unwrap();
    assert_eq!(edit::save_family(&mut db, &mut same).expect("save"), None);

    // Emptied by the edit, the family keeps its Gramps ID and change time, so `object_is_empty` is false and Gramps commits it as is.
    let mut emptied: Family = db.get_from_handle(&fh).unwrap();
    emptied.set_father_handle(None);
    assert_eq!(
        edit::save_family(&mut db, &mut emptied)
            .expect("save")
            .as_deref(),
        Some("Edit Family")
    );
    assert!(db.has_handle(ObjKey::Family, &fh));
    let a: Person = db.get_from_handle(&ha).unwrap();
    assert!(!a.get_family_handle_list().contains(&fh));
}

/// `EditEvent.save` and `EditEventRef.ok_clicked`: an empty event, a used ID and an empty custom type are refused; a new event from a person's sheet is added with the person's reference in one transaction.
#[test]
fn save_event_rules() {
    let mut db = example_db();
    assert_eq!(
        dialog_title(edit::save_event(&mut db, &mut Event::default())),
        "Cannot save event"
    );
    let mut dupe = Event::default();
    dupe.set_description("x");
    dupe.set_saga_id(Some("E0001".into()));
    assert_eq!(
        dialog_title(edit::save_event(&mut db, &mut dupe)),
        "Cannot save event. ID already exists."
    );
    let mut custom = Event::default();
    custom.set_description("x");
    custom.set_type(EventType::from_string(""));
    if custom.get_type().is_custom() {
        assert_eq!(
            dialog_title(edit::save_event(&mut db, &mut custom)),
            "Cannot save event"
        );
    }

    let mut event = Event::default();
    event.set_type(EventType::from_value(EventType::BURIAL));
    let home = db.get_default_person().unwrap().unwrap();
    let home_handle = home.handle.clone().unwrap();
    let before = db.get_undodb().undo_count();
    let msg = edit::save_event_ref(&mut db, &mut event, |db, event, trans| {
        let mut person: Person = db.get_from_handle(&home_handle)?;
        let mut eref = saga_model::eventref::EventRef::new();
        eref.r#ref = event.handle.clone();
        person.add_event_ref(eref);
        db.commit(&mut person, trans, None);
        Ok(())
    })
    .expect("save");
    assert_eq!(msg.as_deref(), Some("Add Event"));
    assert_eq!(db.get_undodb().undo_count(), before + 1);
    let person: Person = db.get_from_handle(&home_handle).unwrap();
    assert!(
        person
            .get_event_ref_list()
            .iter()
            .any(|r| r.r#ref == event.handle)
    );
    assert!(db.undo().unwrap());
    assert!(!db.has_handle(ObjKey::Event, event.handle.as_ref().unwrap()));

    let mut existing = db.get_event_from_saga_id("E0001").unwrap().unwrap();
    assert_eq!(
        edit::save_event(&mut db, &mut existing.clone()).expect("save"),
        None
    );
    existing.set_description("Changed");
    let gid = existing.get_saga_id().unwrap().clone();
    assert_eq!(
        edit::save_event(&mut db, &mut existing).expect("save"),
        Some(format!("Edit Event ({gid})"))
    );
}

/// The other primary editors: their emptiness rule, their duplicate ID dialog and their transaction descriptions.
#[test]
fn save_other_objects() {
    let mut db: DbGeneric = example_db();
    assert_eq!(
        dialog_title(edit::save_source(&mut db, &mut Source::new())),
        "Cannot save source"
    );
    let mut source = Source::new();
    source.set_title("Parish register".into());
    assert_eq!(
        edit::save_source(&mut db, &mut source).unwrap().as_deref(),
        Some("Add Source (Parish register)")
    );

    assert_eq!(
        dialog_title(edit::save_citation(&mut db, &mut Citation::new())),
        "No source selected"
    );
    let mut citation = Citation::new();
    citation.set_reference_handle(source.handle.clone());
    citation.set_page("f. 12".into());
    assert_eq!(
        edit::save_citation(&mut db, &mut citation)
            .unwrap()
            .as_deref(),
        Some("Add Citation (f. 12)")
    );

    assert_eq!(
        dialog_title(edit::save_place(&mut db, &mut Place::new())),
        "Cannot save place. Name not entered."
    );
    let mut place = Place::new();
    let mut name = PlaceName::new();
    name.set_value("Lanvézec".into());
    place.set_name(name);
    assert_eq!(
        edit::save_place(&mut db, &mut place).unwrap().as_deref(),
        Some("Add Place (Lanvézec)")
    );

    assert_eq!(
        dialog_title(edit::save_repository(&mut db, &mut Repository::new())),
        "Cannot save repository"
    );
    let mut repo = Repository::new();
    repo.set_name("Archives".into());
    repo.set_saga_id(Some("R0002".into()));
    assert_eq!(
        dialog_title(edit::save_repository(&mut db, &mut repo)),
        "Cannot save repository. ID already exists."
    );
    repo.set_saga_id(None);
    assert_eq!(
        edit::save_repository(&mut db, &mut repo)
            .unwrap()
            .as_deref(),
        Some("Add Repository (Archives)")
    );

    assert_eq!(
        dialog_title(edit::save_note(&mut db, &mut Note::default())),
        "Cannot save note"
    );
    let mut note = Note::default();
    note.set("Transcription");
    assert_eq!(
        edit::save_note(&mut db, &mut note).unwrap().as_deref(),
        Some("Add Note")
    );
    note.set("Transcription, read again");
    assert_eq!(
        edit::save_note(&mut db, &mut note).unwrap().as_deref(),
        Some("Edit Note")
    );
    assert!(edit::validate_iso("fr"));
}
