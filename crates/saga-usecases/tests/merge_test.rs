//! Find duplicates (D10) and the merges of two people (D11) and two families (D11 bis): the models of `saga_usecases::merge` on Gramps' example.

mod common;

use std::collections::HashSet;

use common::example_db;
use saga_calc::tool::finddupes::{DuplicatePeople, THRESHOLDS};
use saga_date::Date;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_usecases::edit::SaveError;
use saga_usecases::merge::{
    self, FamilyField, FamilyMerge, ItemKind, Keep, PersonField, PersonMerge, Side,
};

fn person(db: &DbGeneric, saga_id: &str) -> Person {
    db.get_from_saga_id::<Person>(saga_id).unwrap().unwrap()
}

fn family(db: &DbGeneric, saga_id: &str) -> Family {
    db.get_from_saga_id::<Family>(saga_id).unwrap().unwrap()
}

fn h<T: saga_model::tableobj::TableObject>(obj: &T) -> String {
    obj.handle().cloned().unwrap()
}

fn event_handles(p: &Person) -> Vec<String> {
    p.event_ref_list
        .iter()
        .map(|r| r.r#ref.clone().unwrap())
        .collect()
}

/// Each threshold gives the pairs of `DuplicatePeople`, highest score first, fewer as the threshold rises; without soundex, fewer than with it.
#[test]
fn duplicates_found_at_each_threshold() {
    let db = example_db();
    let mut counts = Vec::new();
    for (thresh, _) in THRESHOLDS {
        let pairs = merge::find_duplicates(&db, thresh, true, &HashSet::new()).unwrap();
        let mut tool = DuplicatePeople::new(&db);
        tool.find_potentials(thresh).unwrap();
        assert_eq!(pairs.len(), tool.matches().len(), "threshold {thresh}");
        assert!(pairs.windows(2).all(|w| w[0].score >= w[1].score));
        assert!(pairs.iter().all(|p| p.score >= thresh));
        assert!(
            pairs
                .iter()
                .all(|p| p.why[0].what == "Name" && p.why.len() == 6)
        );
        counts.push(pairs.len());
    }
    assert_eq!(counts, vec![255, 222, 146]);
    let plain = merge::find_duplicates(&db, 0.25, false, &HashSet::new()).unwrap();
    assert_eq!(plain.len(), 97);
    assert!(plain.iter().all(|p| p.why.len() == 5), "no soundex line");
    // The people merged away leave the list (Gramps' `dellist`).
    let gone: HashSet<String> = [counts_first(&db)].into_iter().collect();
    let left = merge::find_duplicates(&db, 0.25, true, &gone).unwrap();
    assert!(left.len() < 255);
    assert!(
        left.iter()
            .all(|p| !gone.contains(&p.first.handle) && !gone.contains(&p.second.handle))
    );
}

fn counts_first(db: &DbGeneric) -> String {
    merge::find_duplicates(db, 0.25, true, &HashSet::new()).unwrap()[0]
        .first
        .handle
        .clone()
}

/// Gramps' `on_handle1_toggled`: the name, gender and ID follow the base; a field whose two values read the same cannot be chosen.
#[test]
fn the_choices_follow_the_base() {
    let db = example_db();
    let (a, b) = (person(&db, "I1370"), person(&db, "I1371"));
    let mut m = PersonMerge::new(&db, &h(&a), &h(&b)).unwrap();
    let lines = m.lines();
    assert_eq!(
        lines[0].choice,
        Some(Keep::One(Side::First)),
        "the names differ"
    );
    assert_eq!(lines[1].choice, None, "the same gender");
    assert!(lines[0].differ && !lines[1].differ);
    m.set_base(Side::Second);
    assert_eq!(
        (m.name, m.gender, m.saga_id),
        (Side::Second, Side::Second, Side::Second)
    );
    m.choose(PersonField::Name, Keep::One(Side::First));
    let (phoenix, titanic) = m.prepared();
    assert_eq!(phoenix.handle, b.handle);
    assert_eq!(
        phoenix.primary_name, a.primary_name,
        "the name of the first person kept"
    );
    assert_eq!(titanic.primary_name, b.primary_name);
    // The items of the person that goes: the first one now.
    assert!(m.items().iter().any(|i| i.kind == ItemKind::Citation));
}

/// The handle of the event `at` of the list of a person, for their birth or death.
fn vital(p: &Person, at: i64) -> String {
    event_handles(p)[usize::try_from(at).unwrap()].clone()
}

/// The births and the deaths both people have are chosen on their lines and are not among the items to take or leave. Both births kept, the one of the person that goes is one more event, as Gramps' merge does; the deaths united, one stays. One undo brings both people and the events back.
#[test]
fn keep_both_births_and_one_death_then_undo() {
    let mut db = example_db();
    let (kept, gone) = (person(&db, "I0569"), person(&db, "I1491"));
    let (birth, death) = (
        vital(&kept, kept.birth_ref_index),
        vital(&kept, kept.death_ref_index),
    );
    let (other_birth, other_death) = (
        vital(&gone, gone.birth_ref_index),
        vital(&gone, gone.death_ref_index),
    );
    let mut m = PersonMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    assert!(
        m.items()
            .iter()
            .filter(|i| i.kind == ItemKind::Event)
            .all(|i| i.on_its_line)
    );
    assert!(m.records().contains(&other_death), "held while merging");
    m.choose(PersonField::Birth, Keep::Both);
    m.choose(PersonField::Death, Keep::One(Side::First));
    let lines = m.lines();
    assert_eq!(lines[3].choice, Some(Keep::Both));
    assert_eq!(lines[4].choice, Some(Keep::One(Side::First)));
    let undo = db.get_undodb().undo_count();
    let merged = m.execute(&mut db).unwrap();
    assert_eq!(merged.kept, h(&kept));
    assert_eq!(merged.message, "Merge Person");
    assert!(merged.warning.is_none());
    assert_eq!(db.get_undodb().undo_count(), undo + 1, "one transaction");

    assert!(!db.has_handle(ObjKey::Person, &h(&gone)));
    let after = db.get_person_from_handle(&h(&kept)).unwrap();
    assert_eq!(vital(&after, after.birth_ref_index), birth);
    assert_eq!(vital(&after, after.death_ref_index), death);
    assert!(event_handles(&after).contains(&other_birth));
    assert!(!event_handles(&after).contains(&other_death));
    assert!(!db.has_handle(ObjKey::Event, &other_death), "united");
    assert!(
        after.attribute_list.iter().any(|a| a.value == "I1491"),
        "Merged Gramps ID"
    );

    assert!(db.undo().unwrap());
    assert_eq!(db.get_person_from_handle(&h(&gone)).unwrap(), gone);
    assert_eq!(db.get_person_from_handle(&h(&kept)).unwrap(), kept);
    assert!(db.has_handle(ObjKey::Event, &other_death));
}

/// Two records of one invented person, each with a birth made by `edit`.
fn two_births(edit: [fn(&mut Event); 2]) -> (DbGeneric, [String; 2], [String; 2]) {
    let mut db = example_db();
    let mut txn = db.transaction_begin("", true);
    let mut births = Vec::new();
    let mut people = Vec::new();
    for edit in edit {
        let mut birth = Event::new();
        birth.set_type(EventType::Birth);
        edit(&mut birth);
        let birth = db.add(&mut birth, &mut txn, true).unwrap();
        let mut reference = EventRef::new();
        reference.r#ref = Some(birth.clone());
        let mut person = Person::new();
        person.event_ref_list = vec![reference];
        person.birth_ref_index = 0;
        people.push(db.add(&mut person, &mut txn, true).unwrap());
        births.push(birth);
    }
    db.transaction_commit(&mut txn).unwrap();
    (db, people.try_into().unwrap(), births.try_into().unwrap())
}

/// The birth with the most precise date is chosen at first, whoever the base is. It takes what is missing in it, the place here, and the sources and notes of the other, which leaves the tree.
#[test]
fn the_most_precise_birth_takes_in_the_other() {
    let (mut db, people, births) = two_births([
        |e| {
            e.date = Date::from_ymd(1912, 0, 0);
            e.place = "nantes".to_owned();
            e.description = "At home".to_owned();
            e.citation_list = vec!["census".to_owned()];
            e.note_list = vec!["note".to_owned()];
        },
        |e| {
            e.date = Date::from_ymd(1912, 3, 14);
            e.citation_list = vec!["record".to_owned()];
        },
    ]);
    let mut m = PersonMerge::new(&db, &people[0], &people[1]).unwrap();
    for base in [Side::Second, Side::First] {
        m.set_base(base);
        assert_eq!(m.lines()[3].choice, Some(Keep::One(Side::Second)));
    }
    assert_eq!(
        m.lines()[3].hint.as_deref(),
        Some(
            "The place, missing here, is taken from the other record. The sources, notes and media of both are combined."
        )
    );
    assert_eq!(m.preview().event_ref_list.len(), 1);
    let after = |m: &PersonMerge| m.events_after()[0].1.clone();
    assert_eq!(after(&m), "1912-03-14");
    m.choose(PersonField::Birth, Keep::Both);
    assert_eq!(after(&m), "1912 and 1912-03-14");
    m.choose(PersonField::Birth, Keep::One(Side::Second));
    m.execute(&mut db).unwrap();
    let after = db.get_person_from_handle(&people[0]).unwrap();
    assert_eq!(event_handles(&after), [births[1].clone()]);
    assert_eq!(after.birth_ref_index, 0);
    assert!(!db.has_handle(ObjKey::Event, &births[0]));
    let birth = db.get_event_from_handle(&births[1]).unwrap();
    assert_eq!(birth.date, Date::from_ymd(1912, 3, 14));
    assert_eq!(birth.place, "nantes");
    assert_eq!(birth.description, "At home");
    assert_eq!(birth.citation_list, ["record", "census"]);
    assert_eq!(birth.note_list, ["note"]);
}

/// The user's choice wins over the most precise date, and stays when the base changes.
#[test]
fn the_birth_chosen_stays() {
    let (mut db, people, births) = two_births([
        |e| e.date = Date::from_ymd(1912, 0, 0),
        |e| e.date = Date::from_ymd(1913, 3, 14),
    ]);
    let mut m = PersonMerge::new(&db, &people[0], &people[1]).unwrap();
    m.choose(PersonField::Birth, Keep::One(Side::First));
    m.set_base(Side::Second);
    assert_eq!(m.lines()[3].choice, Some(Keep::One(Side::First)));
    m.execute(&mut db).unwrap();
    let after = db.get_person_from_handle(&people[1]).unwrap();
    assert_eq!(event_handles(&after), [births[0].clone()]);
    let birth = db.get_event_from_handle(&births[0]).unwrap();
    assert_eq!(birth.date, Date::from_ymd(1912, 0, 0));
}

/// Two births that read the same leave nothing to choose, and become one. Two descriptions that differ are shown, since one of them is lost.
#[test]
fn births_that_read_the_same_are_united() {
    let (mut db, people, _) = two_births([
        |e| e.date = Date::from_ymd(1912, 3, 14),
        |e| e.date = Date::from_ymd(1912, 3, 14),
    ]);
    let m = PersonMerge::new(&db, &people[0], &people[1]).unwrap();
    let line = &m.lines()[3];
    assert_eq!(
        (line.differ, line.choice, line.hint.clone()),
        (false, None, None)
    );
    m.execute(&mut db).unwrap();
    let after = db.get_person_from_handle(&people[0]).unwrap();
    assert_eq!(after.event_ref_list.len(), 1);

    let (db, people, _) = two_births([
        |e| e.description = "At home".to_owned(),
        |e| e.description = "At the hospital".to_owned(),
    ]);
    let m = PersonMerge::new(&db, &people[0], &people[1]).unwrap();
    let line = &m.lines()[3];
    assert_eq!(
        (line.first.as_str(), line.second.as_str()),
        ("At home", "At the hospital")
    );
    assert!(line.choice.is_some());
}

/// A birth that only one of the two has goes to the person kept, without a choice.
#[test]
fn a_birth_on_one_side_is_taken() {
    let (mut db, people, births) = two_births([
        |e| e.date = Date::from_ymd(1912, 0, 0),
        |e| e.date = Date::from_ymd(1912, 3, 14),
    ]);
    let mut first = db.get_person_from_handle(&people[0]).unwrap();
    first.event_ref_list.clear();
    first.birth_ref_index = -1;
    let mut txn = db.transaction_begin("", true);
    db.commit(&mut first, &mut txn, None);
    db.transaction_commit(&mut txn).unwrap();
    let mut m = PersonMerge::new(&db, &people[0], &people[1]).unwrap();
    assert_eq!(m.lines()[3].choice, None);
    assert!(!m.items()[0].on_its_line);
    assert_eq!(
        m.events_after(),
        [("Birth".to_owned(), "1912-03-14".to_owned())]
    );
    m.set_add(0, false);
    assert!(m.events_after().is_empty(), "left out");
    m.set_add(0, true);
    m.execute(&mut db).unwrap();
    let after = db.get_person_from_handle(&people[0]).unwrap();
    assert_eq!(vital(&after, after.birth_ref_index), births[1]);
}

/// Merge into I1469 a second record of them whose birth is changed by `edit`, and give whether the dialog takes the birth at first, its "duplicate?", and the number of births after the merge.
fn merge_a_second_record(edit: impl FnOnce(&mut Event)) -> (bool, bool, usize) {
    let mut db = example_db();
    let mut kept = person(&db, "I1469");
    let mut birth = db.get_event_from_handle(&event_handles(&kept)[0]).unwrap();
    assert_eq!(birth.r#type.to_string(), "Birth");
    let mut txn = db.transaction_begin("", true);
    birth.date = Date::from_ymd(1828, 10, 8);
    birth.description.clear();
    db.commit(&mut birth, &mut txn, None);
    birth.handle = None;
    birth.saga_id = None;
    edit(&mut birth);
    let birth_handle = db.add(&mut birth, &mut txn, true).unwrap();
    let mut second = Person::new();
    second.primary_name = kept.primary_name.clone();
    second.gender = kept.gender;
    let mut reference = kept.event_ref_list[0].clone();
    reference.r#ref = Some(birth_handle);
    second.event_ref_list = vec![reference];
    // Not said to be their birth: it is then an event like any other, without a line of its own.
    second.birth_ref_index = -1;
    let second = db.add(&mut second, &mut txn, true).unwrap();
    db.commit(&mut kept, &mut txn, None);
    db.transaction_commit(&mut txn).unwrap();

    let m = PersonMerge::new(&db, &h(&kept), &second).unwrap();
    let item = m
        .items()
        .iter()
        .find(|i| i.kind == ItemKind::Event)
        .unwrap()
        .clone();
    m.execute(&mut db).unwrap();
    let after = db.get_person_from_handle(&h(&kept)).unwrap();
    let births = event_handles(&after)
        .iter()
        .filter(|e| {
            let event = db.get_event_from_handle(e).unwrap();
            event.r#type == "Birth"
        })
        .count();
    (item.add, item.maybe_duplicate, births)
}

/// An event that only repeats one of the person kept, or says less, is ignored at first: the merge keeps one birth.
#[test]
fn an_event_that_repeats_a_kept_one_is_ignored_at_first() {
    assert_eq!(merge_a_second_record(|_| {}), (false, true, 1), "the same");
    let vaguer = |e: &mut Event| {
        e.date = Date::from_ymd(1828, 10, 0);
        // As a GEDCOM file gives it.
        e.date.set_text_value("OCT 1828");
        e.place.clear();
        e.citation_list.clear();
    };
    assert_eq!(merge_a_second_record(vaguer), (false, true, 1), "vaguer");
    let typed = |e: &mut Event| e.date.set_text_value("8 OCT 1828");
    assert_eq!(merge_a_second_record(typed), (false, true, 1), "typed");
}

/// An event that says anything more is added at first, as Gramps does: the merge loses nothing by itself.
#[test]
fn an_event_that_says_more_is_added_at_first() {
    let added = (true, true, 2);
    let day = |e: &mut Event| e.date = Date::from_ymd(1828, 10, 9);
    assert_eq!(merge_a_second_record(day), added, "another day");
    let source = |e: &mut Event| e.citation_list.push("another".to_owned());
    assert_eq!(merge_a_second_record(source), added, "another source");
    let text = |e: &mut Event| e.description = "At home".to_owned();
    assert_eq!(merge_a_second_record(text), added, "a description");
    let private = |e: &mut Event| e.private = true;
    assert_eq!(merge_a_second_record(private), added, "private");
}

/// Gramps' `MergePersonQuery` refuses to merge two spouses: the "Cannot merge people" dialog, and nothing changes.
#[test]
fn spouses_cannot_be_merged() {
    let mut db = example_db();
    let f = family(&db, "F0461");
    let (father, mother) = (
        f.father_handle.clone().unwrap(),
        f.mother_handle.clone().unwrap(),
    );
    let m = PersonMerge::new(&db, &father, &mother).unwrap();
    let undo = db.get_undodb().undo_count();
    match m.execute(&mut db) {
        Err(SaveError::Dialog { title, text }) => {
            assert_eq!(title, "Cannot merge people");
            assert!(text.starts_with("Spouses cannot be merged."), "{text}");
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(db.get_undodb().undo_count(), undo);
    assert!(db.has_handle(ObjKey::Person, &mother));
}

/// Two families of the same man: the two wives are different people and are merged too (the warning says so), the children are combined, the family that goes is removed, in one undoable transaction.
#[test]
fn merge_two_families() {
    let mut db = example_db();
    let (kept, gone) = (family(&db, "F0461"), family(&db, "F0462"));
    let m = FamilyMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    let lines = m.lines();
    assert_eq!(lines[0].choice, None, "the same father");
    assert_eq!(lines[1].choice, Some(Keep::One(Side::First)), "two mothers");
    assert!(
        m.parents_warning()
            .is_some_and(|w| w.contains("two mothers"))
    );
    let merged = m.execute(&mut db).unwrap();
    assert_eq!(merged.message, "Merge Family");
    assert!(!db.has_handle(ObjKey::Family, &h(&gone)));
    assert!(!db.has_handle(ObjKey::Person, gone.mother_handle.as_ref().unwrap()));
    let after = db.get_family_from_handle(&h(&kept)).unwrap();
    assert_eq!(after.child_ref_list.len(), 11);
    for child in &gone.child_ref_list {
        let c = db
            .get_person_from_handle(child.r#ref.as_ref().unwrap())
            .unwrap();
        assert_eq!(c.parent_family_list, vec![h(&kept)]);
    }
    assert!(db.undo().unwrap());
    assert!(db.has_handle(ObjKey::Family, &h(&gone)));
    assert_eq!(db.get_family_from_handle(&h(&gone)).unwrap(), gone);
}

/// The two families, each with a marriage on its line: one stays, in the undo step of the merge, which restores both families and the marriage that went.
#[test]
fn merge_two_families_and_their_marriages() {
    let mut db = example_db();
    let (kept, gone) = (family(&db, "F0079"), family(&db, "F0073"));
    let gone_event = gone.event_ref_list[0].r#ref.clone().unwrap();
    let kept_event = kept.event_ref_list[0].r#ref.clone().unwrap();
    let mut m = FamilyMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    assert!(m.items()[0].on_its_line);
    m.choose(FamilyField::Marriage, Keep::Both);
    assert_eq!(m.preview().event_ref_list.len(), 2);
    m.choose(FamilyField::Marriage, Keep::One(Side::Second));
    assert_eq!(m.preview().event_ref_list.len(), 1);
    let undo = db.get_undodb().undo_count();
    m.execute(&mut db).unwrap();
    assert_eq!(db.get_undodb().undo_count(), undo + 1, "one transaction");
    let after = db.get_family_from_handle(&h(&kept)).unwrap();
    assert_eq!(after.event_ref_list.len(), 1);
    assert_eq!(after.event_ref_list[0].r#ref.as_ref(), Some(&gone_event));
    assert!(!db.has_handle(ObjKey::Event, &kept_event));
    assert!(db.undo().unwrap());
    assert_eq!(db.get_family_from_handle(&h(&gone)).unwrap(), gone);
    assert_eq!(db.get_family_from_handle(&h(&kept)).unwrap(), kept);
    assert!(db.has_handle(ObjKey::Event, &kept_event));
}

/// A family merge with its event ignored: the event stays in the tree, unlinked, and one undo restores both families.
#[test]
fn merge_two_families_with_an_ignored_event() {
    let mut db = example_db();
    let (kept, mut gone) = (family(&db, "F0079"), family(&db, "F0073"));
    // Banns: an event without a line of its own.
    let mut event = db
        .get_event_from_handle(gone.event_ref_list[0].r#ref.as_ref().unwrap())
        .unwrap();
    event.set_type(EventType::MarrBanns);
    let mut txn = db.transaction_begin("", true);
    db.commit(&mut event, &mut txn, None);
    db.commit(&mut gone, &mut txn, None);
    db.transaction_commit(&mut txn).unwrap();
    let gone_event = gone.event_ref_list[0].r#ref.clone().unwrap();
    let mut m = FamilyMerge::new(&db, &h(&kept), &h(&gone)).unwrap();
    let i = m
        .items()
        .iter()
        .position(|i| i.kind == ItemKind::Event)
        .unwrap();
    m.set_add(i, false);
    assert!(
        !m.preview()
            .event_ref_list
            .iter()
            .any(|r| r.r#ref.as_ref() == Some(&gone_event))
    );
    let undo = db.get_undodb().undo_count();
    let merged = m.execute(&mut db).unwrap();
    assert_eq!(merged.message, "Merge Family");
    assert_eq!(db.get_undodb().undo_count(), undo + 1, "one transaction");
    assert!(!db.has_handle(ObjKey::Family, &h(&gone)));
    let after = db.get_family_from_handle(&h(&kept)).unwrap();
    assert!(
        !after
            .event_ref_list
            .iter()
            .any(|r| r.r#ref.as_ref() == Some(&gone_event))
    );
    assert_eq!(
        after.child_ref_list.len(),
        kept.child_ref_list.len() + gone.child_ref_list.len()
    );
    assert!(db.has_handle(ObjKey::Event, &gone_event));
    assert!(db.find_backlink_handles(&gone_event, None).is_empty());
    assert!(db.undo().unwrap());
    assert_eq!(db.get_family_from_handle(&h(&gone)).unwrap(), gone);
    assert_eq!(db.get_family_from_handle(&h(&kept)).unwrap(), kept);
}
