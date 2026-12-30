//! "Import a trace", a Saga addition (`saga_usecases::trace`): who the people of a trace are in the tree, and creating those it does not have. The trace and the trees are of an invented family (`crates/saga-calc/tests/data/geneanet.tar` and `geneanet.ged`).

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use saga_calc::tool::comparetrees::{Field, Likeness, Link, Other};
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::person::Person;
use saga_model::src::Source;
use saga_model::tagbase::TagBase;
use saga_usecases::trace::{
    Card, Fate, Image, Kin, Plan, Said, Tick, Ticks, Totals, Trace, Who, add, row_tick,
};

const JEAN: usize = 0;
const LEA: usize = 1;
const ZOE: usize = 2;
const ULYSSE: usize = 3;
const PAUL: usize = 4;

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../saga-calc/tests/data")
        .join(name)
}

fn trace() -> Trace {
    Trace::read(std::fs::read(data("geneanet.tar")).unwrap()).unwrap()
}

/// The tree of `geneanet.ged`, with these parts of it written otherwise.
fn tree(dir: &TempDir, changes: &[(&str, &str)]) -> DbGeneric {
    let mut ged = std::fs::read_to_string(data("geneanet.ged")).unwrap();
    for (from, to) in changes {
        assert!(ged.contains(from), "{from}");
        ged = ged.replace(from, to);
    }
    let file = dir.file("mine.ged");
    std::fs::write(&file, ged).unwrap();
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    saga_usecases::exchange::import_into_tree(&path, &file, Box::new(NoUser)).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    db
}

/// The tree without Léa, the wife of Jean, nor their marriage.
const NO_WIFE: [(&str, &str); 2] = [
    (
        "0 @I3@ INDI\n1 NAME Léa /Petit/\n1 SEX F\n1 FAMS @F2@\n",
        "",
    ),
    (
        "0 @F2@ FAM\n1 HUSB @I1@\n1 WIFE @I3@\n1 MARR\n2 DATE 1 JUN 1895\n",
        "0 @F2@ FAM\n1 HUSB @I1@\n",
    ),
];

fn person(db: &DbGeneric, id: &str) -> Person {
    db.get_from_saga_id::<Person>(id).unwrap().unwrap()
}

fn handle(db: &DbGeneric, id: &str) -> String {
    person(db, id).handle.unwrap()
}

fn card(plan: &Plan, seen: usize) -> &Card {
    plan.card(seen).unwrap()
}

/// Whom each card offers, by ID.
fn offered(card: &Card) -> Vec<&str> {
    card.proposed.iter().map(|p| p.saga_id.as_str()).collect()
}

fn answers(all: &[(usize, Who)]) -> Said {
    let mut said = Said::default();
    for (seen, who) in all {
        said.set(*seen, who.clone());
    }
    said
}

#[test]
fn says_who_is_known_and_asks_about_the_others() {
    let dir = TempDir::new("trace-plan");
    let db = tree(&dir, &[]);
    let trace = trace();
    assert_eq!(trace.owner, "exemple");
    let plan = trace.plan(&db, &Said::default());
    assert_eq!(plan.total, 5);
    // Paul is known and has no image: there is nothing to say of him.
    let shown: Vec<usize> = plan.people.iter().map(|c| c.seen).collect();
    assert_eq!(shown, [JEAN, LEA, ZOE, ULYSSE]);
    let Fate::Enrich(jean) = &card(&plan, JEAN).does else {
        panic!("Jean is known");
    };
    assert_eq!(jean.saga_id, "I0001");
    assert!(jean.alike.contains(&Likeness::Birth) && jean.other.is_empty());
    let waiting: Vec<usize> = plan.waiting().map(|c| c.seen).collect();
    assert_eq!(waiting, [ZOE, ULYSSE]);
    // Two people have the name of Zoé, nobody the one of Ulysse.
    assert_eq!(offered(card(&plan, ZOE)), ["I0005", "I0006"]);
    let nobody: Vec<usize> = plan.like_nobody().map(|c| c.seen).collect();
    assert_eq!(nobody, [ULYSSE]);
    assert!(trace.file(ULYSSE, None).unwrap().exists());
}

/// A wife the user has under another name is offered, with what differs; she is not taken for the one of the trace without an answer.
#[test]
fn a_wife_under_another_name_is_offered() {
    let dir = TempDir::new("trace-near");
    let db = tree(&dir, &[("Léa /Petit/", "Léa /Martin/")]);
    let trace = trace();
    let plan = trace.plan(&db, &Said::default());
    let lea = card(&plan, LEA);
    assert_eq!(lea.does, Fate::Ask);
    assert_eq!(offered(lea), ["I0003"]);
    assert_eq!(lea.proposed[0].other, [Other::Surname]);
    assert_eq!(lea.proposed[0].alike, [Likeness::Spouse]);
    assert_eq!(lea.relation, Some((Link::Spouse, "Jean Durand".to_owned())));

    let who = Who::Mine(lea.proposed[0].person.clone());
    let plan = trace.plan(&db, &answers(&[(LEA, who)]));
    let lea = card(&plan, LEA);
    assert!(matches!(&lea.does, Fate::Enrich(p) if p.saga_id == "I0003"));
    assert_eq!(lea.images.len(), 3);
}

/// Someone born another year is offered with the year of the tree, and nobody born a generation apart is.
#[test]
fn another_year_of_birth_is_said() {
    let dir = TempDir::new("trace-year");
    let db = tree(&dir, &[("5 APR 1872", "5 APR 1876")]);
    let plan = trace().plan(&db, &Said::default());
    let jean = card(&plan, JEAN);
    assert_eq!(jean.does, Fate::Ask);
    assert_eq!(offered(jean), ["I0001"]);
    assert_eq!(jean.proposed[0].other, [Other::Birth(1876)]);
}

#[test]
fn someone_new_is_created_with_their_family_and_images_in_one_change() {
    let dir = TempDir::new("trace-create");
    let mut db = tree(&dir, &NO_WIFE);
    let trace = trace();
    let said = answers(&[(LEA, Who::New), (ULYSSE, Who::New)]);
    let plan = trace.plan(&db, &said);
    let lea = card(&plan, LEA);
    let Fate::Create { facts, family } = &lea.does else {
        panic!("Léa is to be created");
    };
    // The marriage comes with her: its date, its place and its source.
    assert!(facts.iter().any(|row| row.theirs.contains("1895")));
    let kin: Vec<&Kin> = family.iter().map(|r| &r.kin).collect();
    assert_eq!(kin[0], &Kin::Known);
    let Kin::Offered(rose) = kin[1] else {
        panic!("Rose is not in the trace: {kin:?}");
    };
    // The group photo, the record of the marriage, and the one of another year.
    assert_eq!(lea.images.len(), 3);
    // The record of the marriage is on her card, not a second time on Jean's.
    let titles: Vec<&str> = card(&plan, JEAN)
        .images
        .iter()
        .map(|image| match image {
            Image::Known(i) => trace.image(JEAN, i.image).unwrap().title.as_str(),
            Image::New(_) => panic!("Jean is known"),
        })
        .collect();
    assert_eq!(
        titles,
        ["Jean en 1900", "Acte de naissance", "IMAG1", "Perdu"]
    );

    // Everything but the image of another year; Rose only once she is ticked.
    let mut ticks = Ticks::default();
    let another_year = lea.images.iter().find(|image| {
        matches!(image, Image::New(row) if row.field == Field::Media(None) && row.theirs == "Acte de mariage")
    });
    ticks.set(another_year.unwrap().tick(LEA).unwrap(), false);
    let totals = plan.totals(&trace, &ticks);
    assert_eq!((totals.people, totals.images), (2, 6));
    ticks.set(Tick::Person(rose.clone()), true);
    assert_eq!(plan.totals(&trace, &ticks).people, 3);

    let (people, media) = (db.get_number_of_people(), db.get_number_of_media());
    let done = add(&mut db, &trace, &plan, &ticks).unwrap().unwrap();
    assert_eq!(
        done.totals,
        Totals {
            people: 3,
            images: 6
        }
    );
    assert_eq!(db.get_number_of_people(), people + 3);
    // The group photo is on Jean and on Léa: one media object. The portrait takes the place of the one on the web.
    assert_eq!(db.get_number_of_media(), media + 4);

    let ranks: Vec<usize> = done.created.iter().map(|(seen, _)| *seen).collect();
    assert_eq!(ranks, [LEA, ULYSSE]);
    let lea: Person = db.get_from_handle(&done.created[0].1).unwrap();
    let jean = person(&db, "I0001");
    assert_eq!(lea.primary_name.surname_list[0].surname, "Petit");
    assert_eq!(lea.family_list, jean.family_list);
    let family: Family = db.get_from_handle(&lea.family_list[0]).unwrap();
    assert_eq!(family.mother_handle, lea.handle);
    assert_eq!(family.child_ref_list.len(), 1);
    let refs = |list: &[saga_model::mediaref::MediaRef]| -> Vec<Media> {
        let handles = list.iter().filter_map(|r| r.r#ref.as_ref());
        handles.map(|h| db.get_from_handle(h).unwrap()).collect()
    };
    let wedding = family.event_ref_list[0].r#ref.as_ref().unwrap();
    let wedding = db.get_event_from_handle(wedding).unwrap();
    let act = refs(&wedding.media_list);
    assert_eq!(act.len(), 1);
    let tag = db.get_tag_from_handle(&act[0].get_tag_list()[0]).unwrap();
    assert_eq!(tag.get_name(), "Record");
    assert!(act[0].path.starts_with("Records/"), "{}", act[0].path);
    // She cites the online tree.
    let citation = db.get_citation_from_handle(&lea.citation_list[0]).unwrap();
    let source: Source = db
        .get_from_handle(citation.source_handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(source.author, "exemple");

    // Read again, she is known, and there is nothing more to add.
    let mut again = Said::default();
    for (seen, person) in &done.created {
        again.set(*seen, Who::Mine(person.clone()));
    }
    let plan = trace.plan(&db, &again);
    assert!(
        matches!(&card(&plan, LEA).does, Fate::Enrich(p) if Some(&p.person) == lea.handle.as_ref())
    );

    // Undone at once.
    db.undo().unwrap();
    assert_eq!(db.get_number_of_people(), people);
    assert_eq!(db.get_number_of_media(), media);
    // The answer names nobody any more: the user is asked again.
    let plan = trace.plan(&db, &again);
    assert_eq!(card(&plan, LEA).does, Fate::Ask);
}

/// Two people of the trace who are both new are linked to each other; one not answered is said to be waited for, and one left aside too.
#[test]
fn the_relatives_of_someone_new_follow_the_other_answers() {
    let dir = TempDir::new("trace-kin");
    let none: Vec<(&str, &str)> = vec![("Paul /Durand/", "Aristide /Lenoir/")]
        .into_iter()
        .chain([("Jean /Durand/", "Félix /Lenoir/")])
        .chain(NO_WIFE)
        .collect();
    let mut db = tree(&dir, &none);
    let trace = trace();
    let father = |plan: &Plan| {
        let Fate::Create { family, .. } = &card(plan, JEAN).does else {
            panic!("Jean is to be created");
        };
        let is_father = |r: &&saga_usecases::trace::Relative| r.row.theirs.contains("Paul");
        family.iter().find(is_father).unwrap().kin.clone()
    };
    let jean = (JEAN, Who::New);
    let plan = trace.plan(&db, &answers(std::slice::from_ref(&jean)));
    assert_eq!(father(&plan), Kin::Ask(PAUL));
    let plan = trace.plan(&db, &answers(&[jean.clone(), (PAUL, Who::Aside)]));
    assert_eq!(father(&plan), Kin::Aside);
    assert_eq!(card(&plan, PAUL).does, Fate::Aside);
    let plan = trace.plan(&db, &answers(&[jean, (PAUL, Who::New)]));
    assert_eq!(father(&plan), Kin::Created);

    let done = add(&mut db, &trace, &plan, &Ticks::default())
        .unwrap()
        .unwrap();
    assert_eq!(done.totals.people, 2);
    let jean: Person = db.get_from_handle(&done.created[0].1).unwrap();
    let family: Family = db.get_from_handle(&jean.parent_family_list[0]).unwrap();
    assert_eq!(family.father_handle.as_ref(), Some(&done.created[1].1));
    // Nobody whom the user did not ask for.
    assert_eq!(family.mother_handle, None);
}

/// A fact the user unticks is not written.
#[test]
fn a_fact_unticked_is_left_out() {
    let dir = TempDir::new("trace-facts");
    let mut db = tree(&dir, &[("Jean /Durand/", "Félix /Lenoir/")]);
    let trace = trace();
    let plan = trace.plan(&db, &answers(&[(JEAN, Who::New)]));
    let Fate::Create { facts, .. } = &card(&plan, JEAN).does else {
        panic!("Jean is to be created");
    };
    let mut ticks = Ticks::default();
    for row in facts.iter().filter(|row| row.theirs == "Cultivateur") {
        ticks.set(row_tick(row).unwrap(), false);
    }
    let done = add(&mut db, &trace, &plan, &ticks).unwrap().unwrap();
    let jean: Person = db.get_from_handle(&done.created[0].1).unwrap();
    let kinds: Vec<String> = jean
        .event_ref_list
        .iter()
        .map(|r| {
            let event = db.get_event_from_handle(r.r#ref.as_ref().unwrap());
            event.unwrap().r#type.to_string()
        })
        .collect();
    assert!(kinds.iter().any(|k| k == "Birth"), "{kinds:?}");
    assert!(!kinds.iter().any(|k| k == "Occupation"), "{kinds:?}");
}

/// The user may say that someone recognised is another person, whom nobody else of the trace is then.
#[test]
fn an_answer_goes_before_what_saga_found() {
    let dir = TempDir::new("trace-answer");
    let db = tree(&dir, &[]);
    let trace = trace();
    let zoe = Who::Mine(handle(&db, "I0005"));
    let mut said = answers(&[(JEAN, Who::Mine(handle(&db, "I0002"))), (ZOE, zoe.clone())]);
    let plan = trace.plan(&db, &said);
    assert!(matches!(&card(&plan, JEAN).does, Fate::Enrich(p) if p.saga_id == "I0002"));
    assert!(matches!(&card(&plan, ZOE).does, Fate::Enrich(p) if p.saga_id == "I0005"));
    // Said of Ulysse afterwards, Zoé is asked about again.
    said.set(ULYSSE, zoe);
    let plan = trace.plan(&db, &said);
    assert_eq!(card(&plan, ZOE).does, Fate::Ask);
    assert_eq!(offered(card(&plan, ZOE)), ["I0006"]);
}

/// An older extension saved only the images: they are added as before, and nobody can be created.
#[test]
fn an_old_trace_has_only_images() {
    let dir = TempDir::new("trace-old");
    let mut db = tree(&dir, &[]);
    let mut old = std::fs::read(data("geneanet.tar")).unwrap();
    for at in 0..old.len() - 8 {
        if &old[at..at + 8] == b"\"events\"" {
            old[at..at + 8].copy_from_slice(b"\"eventz\"");
        }
    }
    let trace = Trace::read(old).unwrap();
    assert!(!trace.can_create());
    let plan = trace.plan(&db, &answers(&[(ULYSSE, Who::New)]));
    assert_eq!(card(&plan, ULYSSE).does, Fate::Ask);
    assert!(!card(&plan, ULYSSE).can_create);
    assert_eq!(offered(card(&plan, ZOE)), ["I0005", "I0006"]);
    let done = add(&mut db, &trace, &plan, &Ticks::default())
        .unwrap()
        .unwrap();
    assert_eq!((done.totals.people, done.totals.images), (0, 6));
}
