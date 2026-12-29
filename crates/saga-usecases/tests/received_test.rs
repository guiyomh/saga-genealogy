//! A person sent by the browser extension, a Saga addition (`saga_usecases::received`). The people are of an invented family (`crates/saga-calc/tests/data/geneanet-jean.tar`, `geneanet-anne.tar` and `geneanet.ged`).

mod common;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use common::TempDir;
use saga_calc::tool::comparetrees::{Field, Likeness, Link, Offer};
use saga_db::generic::DbGeneric;
use saga_db::user::NoUser;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::person::Person;
use saga_model::src::Source;
use saga_usecases::exchange;
use saga_usecases::received::{Does, Plan, Received, Ticks, Whom, cannot_be, images_there, keep};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../saga-calc/tests/data")
        .join(name)
}

fn received(name: &str) -> Received {
    Received::read(std::fs::read(data(name)).unwrap()).unwrap()
}

/// Jean Durand (I1) and his father Paul (I4), his wife Léa (I3), and another Jean Durand (I2).
fn tree(dir: &TempDir) -> DbGeneric {
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    exchange::import_into_tree(&path, &data("geneanet.ged"), Box::new(NoUser)).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.file("media").to_string_lossy()));
    db
}

fn person(db: &DbGeneric, id: &str) -> Person {
    db.get_from_saga_id(id).unwrap().unwrap()
}

fn family(plan: &Plan) -> Vec<(Link, &'static str)> {
    let does = |does: &Does| match does {
        Does::Linked => "linked",
        Does::Link(_) => "link",
        Does::LinkNew => "link new",
        Does::Create(_) => "create",
        Does::Other => "other",
        Does::Unsure => "unsure",
    };
    let relatives = plan.family.iter();
    relatives
        .map(|r| match r.row.field {
            Field::Relative(link, _) => (link, does(&r.does)),
            _ => panic!("not a relative"),
        })
        .collect()
}

#[test]
fn someone_of_the_tree_is_enriched() {
    let dir = TempDir::new("received-enrich");
    let mut db = tree(&dir);
    let jean = received("geneanet-jean.tar");
    assert_eq!((jean.owner.as_str(), jean.with_family), ("exemple", true));
    let plan = jean.plan(&db, &Whom::Guess);
    let mine = person(&db, "I0001");
    let known = plan.known.as_ref().unwrap();
    assert_eq!(Some(&known.person), mine.handle.as_ref());
    assert!(known.sure);
    assert_eq!(known.years.0, 1872);
    assert!(known.alike.contains(&Likeness::Birth) && known.alike.contains(&Likeness::Spouse));
    assert_eq!(
        family(&plan),
        [
            (Link::Father, "linked"),
            (Link::Mother, "create"),
            (Link::Spouse, "linked"),
            (Link::Child, "create"),
        ]
    );
    // Those the tree has are told, to compare them.
    let there: Vec<_> = plan.family.iter().map(|r| r.mine.clone()).collect();
    let handle = |id| person(&db, id).handle;
    assert_eq!(there, [handle("I0004"), None, handle("I0003"), None]);
    // The date of birth is the same: only its place is offered. That of the marriage too.
    let has = |field: &dyn Fn(&Field) -> bool| plan.facts.iter().any(|r| field(&r.field));
    assert!(!has(&|f| matches!(f, Field::Date(EventType::BIRTH, _))));
    assert!(has(&|f| matches!(f, Field::Place(EventType::BIRTH, _))));
    assert!(has(&|f| matches!(f, Field::Place(EventType::MARRIAGE, _))));

    // Without the relatives.
    assert!(plan.ticks(false).people.is_empty());
    let ticks = plan.ticks(true);
    assert_eq!(ticks.people.len(), 2);
    let people = db.get_number_of_people();
    let kept = keep(&mut db, &jean, &plan, &ticks).unwrap().unwrap();
    assert_eq!(Some(&kept.person), mine.handle.as_ref());
    assert_eq!(kept.added.people, 2);
    assert_eq!(db.get_number_of_people(), people + 2);
    let parents: Family = db
        .get_from_handle(&person(&db, "I0001").parent_family_list[0])
        .unwrap();
    let mother: Person = db
        .get_from_handle(parents.mother_handle.as_ref().unwrap())
        .unwrap();
    assert_eq!(mother.primary_name.first_name, "Anne");
    // What is added cites the tree it comes from, with a low confidence.
    let citation: Citation = db.get_from_handle(&mother.citation_list[0]).unwrap();
    assert_eq!(citation.confidence, Citation::CONF_LOW);
    let source: Source = db
        .get_from_handle(citation.source_handle.as_ref().unwrap())
        .unwrap();
    assert!(source.title.ends_with("exemple"));

    // The records are in the tree now, whatever the page they are sent from.
    let bytes = std::fs::read(data("geneanet-jean.tar")).unwrap();
    assert!(images_there(bytes, &db, &kept.person) >= 2);

    // The same page sent again offers none of it twice, and still knows the person.
    let again = jean.plan(&db, &Whom::Guess);
    assert!(again.known.is_some());
    let left = again.ticks(true);
    assert!(!again.adds(&left), "{:?}", again.facts);
    assert!(keep(&mut db, &jean, &again, &left).unwrap().is_none());
}

/// The user has the page of the archives; the site has another copy of it.
#[test]
fn a_record_that_has_an_image_is_not_ticked() {
    let dir = TempDir::new("received-record");
    let mut db = tree(&dir);
    let mine = person(&db, "I0001");
    let bytes = std::fs::read(data("geneanet-jean.tar")).unwrap();
    let there = |db: &DbGeneric| images_there(bytes.clone(), db, mine.handle.as_ref().unwrap());
    // The tree has the address of his portrait.
    assert_eq!(there(&db), 1);
    let birth = mine.event_ref_list[0].r#ref.clone().unwrap();
    let mut trans = db.transaction_begin("image", false);
    let mut image = Media::new();
    image.path = "vue-12.jpg".into();
    image.desc = "Vue 12".into();
    let image = db.add(&mut image, &mut trans, true).unwrap();
    let mut event: Event = db.get_from_handle(&birth).unwrap();
    let mut reference = MediaRef::new();
    reference.r#ref = Some(image);
    event.media_list.push(reference);
    db.commit(&mut event, &mut trans, None);
    db.transaction_commit(&mut trans).unwrap();

    let jean = received("geneanet-jean.tar");
    let plan = jean.plan(&db, &Whom::Guess);
    let images = plan.facts.iter().filter_map(|r| match &r.field {
        Field::Media(of) => Some((of.is_some(), r.mine.as_str(), r.default)),
        _ => None,
    });
    let images: Vec<_> = images.collect();
    assert!(images.contains(&(true, "Vue 12", false)), "{images:?}");
    // The others are still ticked.
    assert_eq!(images.iter().filter(|(_, _, ticked)| !ticked).count(), 1);
    assert_eq!(there(&db), 2);
}

#[test]
fn someone_new_is_created_beside_their_relatives() {
    let dir = TempDir::new("received-create");
    let mut db = tree(&dir);
    let anne = received("geneanet-anne.tar");
    assert!(!anne.with_family);
    let plan = anne.plan(&db, &Whom::Guess);
    assert_eq!(plan.known, None);
    let (_, relative) = plan.relation.as_ref().unwrap();
    assert!(relative.contains("Durand"), "{relative}");
    assert_eq!(
        family(&plan),
        [(Link::Spouse, "link new"), (Link::Child, "link new")]
    );
    // Even with nothing ticked, she is what the user wants.
    assert!(plan.adds(&Ticks::default()));
    let kept = keep(&mut db, &anne, &plan, &plan.ticks(false))
        .unwrap()
        .unwrap();
    assert_eq!(kept.added.people, 1);
    let mother: Person = db.get_from_handle(&kept.person).unwrap();
    assert_eq!(mother.primary_name.first_name, "Anne");
    let jean = person(&db, "I0001");
    assert_eq!(jean.parent_family_list, mother.family_list);
    let family: Family = db.get_from_handle(&mother.family_list[0]).unwrap();
    assert_eq!(family.mother_handle.as_ref(), Some(&kept.person));
    assert_eq!(family.father_handle, person(&db, "I0004").handle);
    // Their marriage came too.
    assert_eq!(family.event_ref_list.len(), 1);
}

#[test]
fn the_user_says_who_the_person_is() {
    let dir = TempDir::new("received-whom");
    let mut db = tree(&dir);
    let jean = received("geneanet-jean.tar");
    // The other Jean Durand.
    let other = person(&db, "I0002").handle.unwrap();
    let plan = jean.plan(&db, &Whom::Mine(other.clone()));
    let known = plan.known.as_ref().unwrap();
    assert_eq!((&known.person, known.sure), (&other, true));

    // Somebody else than the one Saga found: he is created, though the tree has one like him.
    let plan = jean.plan(&db, &Whom::New);
    assert_eq!(plan.known, None);
    let dates = plan
        .facts
        .iter()
        .filter(|r| matches!(r.field, Field::Date(..)));
    assert!(dates.clone().count() > 0);
    assert!(
        dates
            .into_iter()
            .all(|r| matches!(r.offer, Offer::Take(_)) && r.mine.is_empty())
    );
    let people = db.get_number_of_people();
    let kept = keep(&mut db, &jean, &plan, &plan.ticks(false))
        .unwrap()
        .unwrap();
    assert_ne!(Some(&kept.person), person(&db, "I0001").handle.as_ref());
    assert_eq!(db.get_number_of_people(), people + 1);
}

/// The father sent has the name of a brother of the user's Jean, and his wife's name is written with a letter more: the user says who they are.
#[test]
fn the_user_says_who_the_relatives_are() {
    let dir = TempDir::new("received-relatives");
    let ged = dir.file("tree.ged");
    let text = "0 HEAD\n1 SOUR SAGA\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n1 SUBM @S@\n0 @S@ SUBM\n1 NAME Saga\n\
        0 @I1@ INDI\n1 NAME Jean /Durand/\n1 SEX M\n1 BIRT\n2 DATE 5 APR 1872\n1 FAMC @F1@\n1 FAMS @F2@\n\
        0 @I2@ INDI\n1 NAME Paul /Durand/\n1 SEX M\n1 FAMC @F1@\n\
        0 @I3@ INDI\n1 NAME Léa /Petitt/\n1 SEX F\n1 FAMS @F2@\n\
        0 @F1@ FAM\n1 CHIL @I1@\n1 CHIL @I2@\n\
        0 @F2@ FAM\n1 HUSB @I1@\n1 WIFE @I3@\n0 TRLR\n";
    std::fs::write(&ged, text).unwrap();
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    exchange::import_into_tree(&path, &ged, Box::new(NoUser)).unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.file("media").to_string_lossy()));
    let handle = |db: &DbGeneric, id: &str| person(db, id).handle.unwrap();
    let (me, brother, wife) = (
        handle(&db, "I0001"),
        handle(&db, "I0002"),
        handle(&db, "I0003"),
    );

    let jean = received("geneanet-jean.tar");
    let plan = jean.plan(&db, &Whom::Guess);
    assert_eq!(
        family(&plan),
        [
            (Link::Father, "unsure"),
            (Link::Mother, "create"),
            (Link::Spouse, "unsure"),
            (Link::Child, "create"),
        ]
    );
    let (father, spouse) = (&plan.family[0], &plan.family[2]);
    assert_eq!(father.mine.as_ref(), Some(&brother));
    assert_eq!(spouse.mine.as_ref(), Some(&wife));
    // A brother cannot be the father, nor a person their own relative.
    let not_father = cannot_be(&db, &me, Link::Father);
    assert!(not_father.contains(&brother) && not_father.contains(&me));
    assert!(!not_father.contains(&wife));

    let said = HashMap::from([
        (father.theirs.clone(), Whom::New),
        (spouse.theirs.clone(), Whom::Mine(wife.clone())),
    ]);
    let plan = jean.plan_with(&db, &Whom::Mine(me), &said);
    assert_eq!(
        family(&plan),
        [
            (Link::Father, "create"),
            (Link::Mother, "create"),
            (Link::Spouse, "linked"),
            (Link::Child, "create"),
        ]
    );
    let people = db.get_number_of_people();
    keep(&mut db, &jean, &plan, &plan.ticks(true))
        .unwrap()
        .unwrap();
    assert_eq!(db.get_number_of_people(), people + 3);
    let main = person(&db, "I0001");
    assert_eq!(
        (main.parent_family_list.len(), main.family_list.len()),
        (1, 1)
    );
    let parents: Family = db.get_from_handle(&main.parent_family_list[0]).unwrap();
    let father = parents.father_handle.unwrap();
    assert_ne!(father, brother);
    // The brother is a child of the same family still.
    assert_eq!(
        person(&db, "I0002").parent_family_list,
        main.parent_family_list
    );

    // Someone of the tree, not linked yet, is linked.
    let other = Whom::Mine(handle(&db, "I0002"));
    let child = plan.family[3].theirs.clone();
    let plan = jean.plan_with(&db, &Whom::Guess, &HashMap::from([(child, other)]));
    assert_eq!(family(&plan)[3], (Link::Child, "link"));
}

#[test]
fn a_person_nobody_is_related_to_is_created_too() {
    let dir = TempDir::new("received-alone");
    let path = dir.file("empty.saga");
    let mut db = DbGeneric::create(&path, "empty").unwrap();
    let anne = received("geneanet-anne.tar");
    let plan = anne.plan(&db, &Whom::Guess);
    assert_eq!((plan.known.as_ref(), plan.relation.as_ref()), (None, None));
    assert_eq!(
        family(&plan),
        [(Link::Spouse, "create"), (Link::Child, "create")]
    );
    keep(&mut db, &anne, &plan, &plan.ticks(true))
        .unwrap()
        .unwrap();
    assert_eq!(db.get_number_of_people(), 3);
    assert_eq!(db.iter_objects::<Family>().count(), 1);
}

#[test]
fn what_is_not_a_person_of_the_extension_is_refused() {
    assert!(Received::read(b"<html>".to_vec()).is_err());
}

/// FamilySearch tells its people by an identifier alone, the person of the page too.
#[test]
fn someone_of_familysearch_is_linked_to_her_parents() {
    let dir = TempDir::new("received-familysearch");
    let mut db = tree(&dir);
    let marie = received("familysearch-marie.tar");
    assert_eq!(marie.owner, "FamilySearch");
    let plan = marie.plan(&db, &Whom::Guess);
    assert!(plan.known.is_none());
    let (link, parent) = plan.relation.clone().unwrap();
    assert_eq!((link, parent.contains("Durand")), (Link::Child, true));
    assert_eq!(
        family(&plan),
        [
            (Link::Father, "link new"),
            (Link::Mother, "link new"),
            (Link::Spouse, "create"),
            (Link::Child, "create"),
        ]
    );
    let kept = keep(&mut db, &marie, &plan, &plan.ticks(true))
        .unwrap()
        .unwrap();
    let created: Person = db.get_from_handle(&kept.person).unwrap();
    let parents: Family = db.get_from_handle(&created.parent_family_list[0]).unwrap();
    assert_eq!(parents.father_handle, person(&db, "I0001").handle);
    // Married, with the day and the place.
    let own: Family = db.get_from_handle(&created.family_list[0]).unwrap();
    let wedding = own.event_ref_list[0].r#ref.as_ref().unwrap();
    let wedding: Event = db.get_from_handle(wedding).unwrap();
    assert!(wedding.r#type.is_marriage());
    assert_eq!(wedding.date.get_ymd(), (1920, 4, 16));
    assert!(!wedding.place.is_empty());
}
