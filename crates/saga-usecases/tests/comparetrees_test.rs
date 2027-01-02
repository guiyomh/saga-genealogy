//! "Compare with another tree", a Saga addition: what the tree of someone else says more (`saga_calc::tool::comparetrees`), and adding what the user chose (`saga_usecases::comparetrees`). Both trees are of an invented family (`crates/saga-calc/tests/data/compare-mine.ged` and `compare-theirs.ged`).

mod common;

use std::path::{Path, PathBuf};

use common::TempDir;
use saga_calc::tool::comparetrees::cites_a_tree;
use saga_calc::tool::comparetrees::{
    Answers, Category, Change, Comparison, Field, Link, Offer, Row, Side,
};
use saga_db::DbGeneric;
use saga_db::user::NoUser;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placeref::PlaceRef;
use saga_model::src::Source;
use saga_usecases::comparetrees::{Choice, OtherTree, add, of_name, read};

fn data(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../saga-calc/tests/data")
        .join(name)
}

/// The user's tree, whose Vertou is in the Loire-Atlantique.
fn tree(dir: &TempDir) -> DbGeneric {
    let path = dir.file("tree.saga");
    DbGeneric::create(&path, "tree").unwrap().close().unwrap();
    saga_usecases::exchange::import_into_tree(&path, &data("compare-mine.ged"), Box::new(NoUser))
        .unwrap();
    let mut db = DbGeneric::load(&path, false).unwrap();
    db.set_mediapath(Some(&dir.0.to_string_lossy()));
    let mut vertou = db.iter_objects::<Place>().next().unwrap().unwrap();
    db.with_txn("places", |db, trans| -> Result<(), saga_db::DbError> {
        let mut department = Place::new();
        department.name.value = "Loire-Atlantique".to_owned();
        department.code = "44".to_owned();
        let outer = db.add(&mut department, trans, true)?;
        vertou.name.value = "Vertou".to_owned();
        vertou.placeref_list = vec![PlaceRef {
            r#ref: Some(outer),
            ..PlaceRef::default()
        }];
        db.commit(&mut vertou, trans, None);
        Ok(())
    })
    .unwrap();
    db
}

fn theirs(dir: &TempDir) -> OtherTree {
    let photos = dir.file("photos/old");
    std::fs::create_dir_all(&photos).unwrap();
    std::fs::write(photos.join("jean.jpg"), b"an image").unwrap();
    read(
        &data("compare-theirs.ged"),
        Some(&dir.file("photos")),
        Box::new(NoUser),
    )
    .unwrap()
}

fn side<'a>(list: &'a [Side], name: &str) -> &'a Side {
    list.iter()
        .find(|s| s.name.to_lowercase() == name.to_lowercase())
        .unwrap_or_else(|| panic!("{name} is not in {:?}", names(list)))
}

fn names(list: &[Side]) -> Vec<&str> {
    list.iter().map(|s| s.name.as_str()).collect()
}

fn row(side: &Side, wanted: impl Fn(&Field) -> bool) -> &Row {
    side.rows.iter().find(|r| wanted(&r.field)).unwrap()
}

/// Everything ticked at first for the people of both trees, and these people.
fn choice(comparison: &Comparison, people: &[&str]) -> Choice {
    let mut choice = Choice::default();
    let new = comparison
        .absent
        .iter()
        .filter(|s| people.contains(&s.name.as_str()));
    choice.people = new.clone().map(|s| s.theirs.clone()).collect();
    for row in comparison.common.iter().chain(new).flat_map(|s| &s.rows) {
        if let (true, Offer::Take(id)) = (row.default, &row.offer) {
            choice.rows.insert(id.clone());
        }
    }
    choice
}

fn person(db: &DbGeneric, given: &str, birth: i64) -> Person {
    db.iter_objects::<Person>()
        .filter_map(Result::ok)
        .find(|p| {
            p.primary_name.first_name == given
                && p.get_birth_ref().is_none_or(|r| {
                    let event: Event = db.get_from_handle(r.r#ref.as_ref().unwrap()).unwrap();
                    (event.date.get_year() - birth).abs() < 3
                })
        })
        .unwrap()
}

fn events(db: &DbGeneric, person: &Person) -> Vec<(String, String, String)> {
    person
        .event_ref_list
        .iter()
        .map(|r| {
            let event: Event = db.get_from_handle(r.r#ref.as_ref().unwrap()).unwrap();
            (
                event.r#type.to_string(),
                saga_model::datebase::get_date(&event),
                saga_usecases::labels::place_of(db, &event),
            )
        })
        .collect()
}

#[test]
fn says_what_the_other_tree_has_more() {
    let dir = TempDir::new("compare");
    let (db, theirs) = (tree(&dir), theirs(&dir));
    assert_eq!(theirs.author(), "Paul Girard");
    let found = theirs.compare(&db, &Answers::default());
    assert_eq!(
        names(&found.common),
        ["Auguste Moreau", "Jean Moreau", "Rosalie Moreau"]
    );
    // Louis and Marie: nothing but relatives, who are among the absent.
    assert_eq!(found.same, 2);
    let jean = side(&found.common, "Jean Moreau");
    let birth = row(jean, |f| matches!(f, Field::Date(12, _)));
    assert_eq!((birth.change, birth.default), (Change::Refine, true));
    assert_eq!(birth.source, "Registres de Vertou, acte n° 27");
    let place = row(jean, |f| matches!(f, Field::Place(12, _)));
    assert_eq!(place.mine, "Vertou, Loire-Atlantique");
    assert_eq!(place.theirs, "la Barbinière, Vertou, Loire-Atlantique");
    assert_eq!((place.change, place.default), (Change::Refine, false));
    let death = row(jean, |f| matches!(f, Field::Place(13, _)));
    assert_eq!(death.theirs, "Nantes, Loire-Atlantique");
    assert_eq!(death.written, "NANTES (44)");
    assert_eq!(death.new_place.as_deref(), Some("Loire-Atlantique"));
    // Two dates of marriage: the user's stays unless they ask for both.
    let marriage = row(jean, |f| matches!(f, Field::Date(1, _)));
    assert_eq!((marriage.change, marriage.default), (Change::Differ, false));
    assert!(
        !jean
            .rows
            .iter()
            .any(|r| matches!(r.field, Field::Place(1, _)))
    );
    let media: Vec<(&str, bool)> = jean
        .rows
        .iter()
        .filter(|r| r.category == Category::Media)
        .map(|r| (r.theirs.as_str(), r.offer != Offer::NoFile))
        .collect();
    assert_eq!(
        media,
        [
            ("Jean Moreau", true),
            ("Jean en 1900", true),
            ("Perdue", false)
        ]
    );
    let family: Vec<(Link, bool, bool)> = jean
        .rows
        .iter()
        .filter_map(|r| match r.field {
            Field::Relative(link, _) => Some((
                link,
                r.offer == Offer::Same,
                matches!(r.offer, Offer::Person(_)),
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        family,
        [
            (Link::Father, true, false),
            (Link::Mother, false, true),
            (Link::Sibling, false, true),
            // Pierre is to confirm.
            (Link::Sibling, false, false),
            (Link::Sibling, true, false),
            (Link::Spouse, true, false),
            (Link::Child, true, false),
            (Link::Child, false, true),
        ]
    );
    // Those around, the closest first; nobody links Anne to the user's people.
    assert_eq!(
        names(&found.absent),
        [
            "Jeanne Bossis",
            "François Moreau",
            "Louis Moreau",
            "Mathurin Bossis"
        ]
    );
    let jeanne = side(&found.absent, "Jeanne Bossis");
    assert_eq!(
        jeanne.relation,
        Some((Link::Mother, "Jean Moreau".to_owned()))
    );
    let death = row(jeanne, |f| matches!(f, Field::Date(13, _)));
    assert_eq!(
        (death.written.as_str(), death.theirs.as_str()),
        ("ABT 1879", "about 1879")
    );
    assert_eq!(found.doubts.len(), 1);
    assert_eq!(found.doubts[0].names.1, "Pierre Moreau");
}

#[test]
fn an_answer_puts_the_person_with_the_common_or_the_absent() {
    let dir = TempDir::new("compare-answers");
    let (db, theirs) = (tree(&dir), theirs(&dir));
    let doubt = theirs.compare(&db, &Answers::default()).doubts[0].clone();
    let pair = (doubt.theirs.clone(), doubt.mine.clone());
    let same = Answers {
        same: vec![pair.clone()],
        ..Answers::default()
    };
    let found = theirs.compare(&db, &same);
    assert!(found.doubts.is_empty());
    assert_eq!(found.pairs[&doubt.theirs], doubt.mine);
    let different = Answers {
        different: [pair].into(),
        ..Answers::default()
    };
    let found = theirs.compare(&db, &different);
    assert!(found.doubts.is_empty());
    assert!(names(&found.absent).contains(&"Pierre Moreau"));
    let unknown = Answers {
        unknown: [doubt.theirs.clone()].into(),
        ..Answers::default()
    };
    let found = theirs.compare(&db, &unknown);
    assert!(found.doubts.is_empty() && !names(&found.absent).contains(&"Pierre Moreau"));
}

#[test]
fn adds_what_is_ticked_in_one_change() {
    let dir = TempDir::new("compare-add");
    let (mut db, theirs) = (tree(&dir), theirs(&dir));
    let found = theirs.compare(&db, &Answers::default());
    let mut choice = choice(&found, &["Jeanne Bossis", "François Moreau"]);
    // The other date of the marriage too.
    let jean = side(&found.common, "Jean Moreau");
    if let Offer::Take(id) = &row(jean, |f| matches!(f, Field::Date(1, _))).offer {
        choice.rows.insert(id.clone());
    }
    let (added, name) = add(&mut db, &theirs, &found, &choice, "Paul Girard")
        .unwrap()
        .unwrap();
    assert_eq!((added.people, added.images), (2, 2));
    assert_eq!(name, "Take from the family tree of Paul Girard");
    let jean = person(&db, "Jean", 1842);
    assert_eq!(
        events(&db, &jean),
        [
            (
                "Birth".into(),
                "1842-03-14".into(),
                "Vertou, Loire-Atlantique".into()
            ),
            (
                "Death".into(),
                "1911-11-02".into(),
                "Nantes, Loire-Atlantique".into()
            ),
            ("Occupation".into(), "1870".into(), String::new()),
        ]
    );
    // His two images are one file: it is added once.
    assert_eq!((jean.note_list.len(), jean.media_list.len()), (1, 1));
    // The new mother and the new brother are in the family the user had.
    let family: Family = db.get_from_handle(&jean.parent_family_list[0]).unwrap();
    let jeanne = person(&db, "Jeanne", 1815);
    assert_eq!(family.mother_handle, jeanne.handle);
    assert_eq!(jeanne.family_list, jean.parent_family_list);
    let francois = person(&db, "François", 1845);
    assert_eq!(francois.parent_family_list, jean.parent_family_list);
    assert_eq!(family.child_ref_list.len(), 3);
    // The user's date of the marriage stays, the other one is beside it.
    let union: Family = db.get_from_handle(&jean.family_list[0]).unwrap();
    let marriages: Vec<i64> = union
        .event_ref_list
        .iter()
        .map(|r| {
            let event: Event = db.get_from_handle(r.r#ref.as_ref().unwrap()).unwrap();
            event.date.get_day()
        })
        .collect();
    assert_eq!(marriages, [9, 6]);
    // One Rezé, one Nantes, both in the user's department.
    let mut places: Vec<String> = db
        .iter_objects::<Place>()
        .map(|p| p.unwrap().name.value)
        .collect();
    places.sort();
    assert_eq!(places, ["Loire-Atlantique", "Nantes", "Rezé", "Vertou"]);
    // All of it cites the other tree, with a low confidence.
    let birth: Event = db
        .get_from_handle(jean.get_birth_ref().unwrap().r#ref.as_ref().unwrap())
        .unwrap();
    let cited: Vec<(String, String, i64)> = birth
        .citation_list
        .iter()
        .map(|h| {
            let citation: Citation = db.get_from_handle(h).unwrap();
            let source: Source = db
                .get_from_handle(citation.source_handle.as_ref().unwrap())
                .unwrap();
            (source.title, citation.page, citation.confidence)
        })
        .collect();
    assert_eq!(
        cited,
        [
            ("Registres de Vertou".to_owned(), "acte n° 27".to_owned(), 2),
            (
                "Family tree of Paul Girard".to_owned(),
                "Registres de Vertou, acte n° 27".to_owned(),
                1
            ),
        ]
    );
    let photos = dir.file("Photos/MOREAU");
    let photo = std::fs::read_dir(photos).unwrap().next().unwrap().unwrap();
    let photo = photo.file_name().into_string().unwrap();
    assert!(photo.starts_with("MOREAU Jean ("), "{photo}");
    // Compared again, what was taken is not offered twice.
    let again = theirs.compare(&db, &Answers::default());
    let jean_again = side(&again.common, "Jean Moreau");
    let ticked: Vec<&Row> = jean_again.rows.iter().filter(|r| r.default).collect();
    assert!(ticked.is_empty(), "{ticked:#?}");
    assert_eq!(names(&again.absent), ["Louis Moreau", "Mathurin Bossis"]);
    // And one Undo takes it all back.
    let people = db.get_number_of(saga_db::dbconst::ObjKey::Person);
    db.undo().unwrap();
    assert_eq!(
        db.get_number_of(saga_db::dbconst::ObjKey::Person),
        people - 2
    );
    assert_eq!(db.iter_objects::<Place>().count(), 2);
}

/// An uncle and his nephew of one name, taken together, cite the other tree each on their own: what is put on the source of one is not on the other. Their years tell the two apart, and the tree is told from a record in each language.
#[test]
fn people_of_one_name_have_each_their_citation() {
    let dir = TempDir::new("compare-namesakes");
    let mut db = tree(&dir);
    let file = dir.file("theirs.ged");
    let text = std::fs::read_to_string(data("compare-theirs.ged")).unwrap();
    std::fs::write(&file, text.replace("François /", "Louis /")).unwrap();
    let theirs = read(&file, None, Box::new(NoUser)).unwrap();
    let found = theirs.compare(&db, &Answers::default());
    let choice = choice(&found, &["Louis Moreau"]);
    add(&mut db, &theirs, &found, &choice, "Paul Girard")
        .unwrap()
        .unwrap();
    let louis: Vec<Person> = db
        .iter_objects::<Person>()
        .filter_map(Result::ok)
        .filter(|p| p.primary_name.first_name == "Louis" && !p.citation_list.is_empty())
        .collect();
    assert_eq!(louis.len(), 2);
    let cited: Vec<Citation> = louis
        .iter()
        .map(|p| db.get_from_handle(&p.citation_list[0]).unwrap())
        .collect();
    assert_ne!(cited[0].handle, cited[1].handle);
    let mut pages: Vec<&str> = cited.iter().map(|c| c.page.as_str()).collect();
    pages.sort_unstable();
    assert_eq!(pages, ["Louis Moreau (1845–?)", "Louis Moreau (1874–?)"]);
    for citation in &cited {
        assert!(cites_a_tree(&db, citation));
    }
    // The titles in French, and a register that somebody wrote.
    let mut source: Source = db
        .get_from_handle(cited[0].source_handle.as_ref().unwrap())
        .unwrap();
    for (title, author, tree) in [
        ("Arbre de Paul", "Paul", true),
        ("Arbre d’Élise", "Élise", true),
        ("Registers of Vertou", "Paul", false),
        ("Arbre de Paul", "", false),
    ] {
        (source.title, source.author) = (title.to_owned(), author.to_owned());
        db.with_txn("title", |db, trans| -> Result<(), saga_db::DbError> {
            db.commit(&mut source, trans, None);
            Ok(())
        })
        .unwrap();
        assert_eq!(cites_a_tree(&db, &cited[0]), tree, "{title}");
    }
}

#[test]
fn french_elides_before_a_vowel() {
    assert_eq!(of_name("Arbre de %s", "Paul"), "Arbre de Paul");
    assert_eq!(of_name("Arbre de %s", "Élise"), "Arbre d’Élise");
}

/// Run by hand: how long a tree of 2,000 people takes.
#[test]
#[ignore]
fn compares_a_large_tree_quickly() {
    let dir = TempDir::new("compare-large");
    let path = common::example_saga(&dir.file("example.saga"));
    let db = DbGeneric::load(&path, true).unwrap();
    let theirs = read(&path, None, Box::new(NoUser)).unwrap();
    let start = std::time::Instant::now();
    let found = theirs.compare(&db, &Answers::default());
    println!(
        "{:?}: {} pairs, {} common, {} absent, {} doubts",
        start.elapsed(),
        found.pairs.len(),
        found.common.len(),
        found.absent.len(),
        found.doubts.len()
    );
    for side in found.common.iter().take(5) {
        println!("{side:#?}");
    }
}

/// Two authors write the wife's name each their way: beside the same husband, with the same years, she is one person; without years, the user is asked.
#[test]
fn a_relative_written_another_way_is_recognised() {
    let dir = TempDir::new("compare-spelling");
    let tree = |name: &str, wife: &str, years: (&str, &str)| {
        let event = |tag: &str, year: &str| match year {
            "" => String::new(),
            year => format!("1 {tag}\n2 DATE {year}\n"),
        };
        let text = format!(
            "0 HEAD\n1 SOUR SAGA\n1 GEDC\n2 VERS 5.5.1\n2 FORM LINEAGE-LINKED\n1 CHAR UTF-8\n1 SUBM @S@\n0 @S@ SUBM\n1 NAME Saga\n\
             0 @I1@ INDI\n1 NAME Luc /Durand/\n1 SEX M\n1 BIRT\n2 DATE 1765\n1 DEAT\n2 DATE 1834\n1 FAMS @F1@\n\
             0 @I2@ INDI\n1 NAME {wife}\n1 SEX F\n{}{}1 FAMS @F1@\n\
             0 @F1@ FAM\n1 HUSB @I1@\n1 WIFE @I2@\n0 TRLR\n",
            event("BIRT", years.0),
            event("DEAT", years.1),
        );
        let path = dir.file(name);
        std::fs::write(&path, text).unwrap();
        read(&path, None, Box::new(NoUser)).unwrap()
    };
    let found = |theirs: &OtherTree, mine: &OtherTree| {
        let found = theirs.compare(&mine.db, &Answers::default());
        (found.pairs.len(), found.absent.len(), found.doubts.len())
    };
    let years = ("1773", "1809");
    let mine = tree("mine.ged", "Rose-Marie /Lambert/", years);
    // A hyphen and a letter less.
    let theirs = tree("letter.ged", "Rose Marie /Lamber/", years);
    assert_eq!(found(&theirs, &mine), (2, 0, 0));
    let theirs = tree("undated.ged", "Rose Marie /Lamber/", ("", ""));
    assert_eq!(found(&theirs, &mine), (1, 0, 1));
    // One sound, more letters apart.
    let theirs = tree("sound.ged", "Rose Marie /Lambertaud/", years);
    assert_eq!(found(&theirs, &mine), (2, 0, 0));
    // Another name, or other years: another wife.
    let theirs = tree("name.ged", "Rose Marie /Lanvin/", years);
    assert_eq!(found(&theirs, &mine), (1, 1, 0));
    let theirs = tree("years.ged", "Rose Marie /Lamber/", ("1790", "1850"));
    assert_eq!(found(&theirs, &mine), (1, 1, 0));
}

/// Their tree may have links to nothing: what it has more is taken all the same.
#[test]
fn a_damaged_tree_is_still_taken_from() {
    let dir = TempDir::new("compare-damaged");
    let mut db = tree(&dir);
    let mut theirs = theirs(&dir);
    let events: Vec<Event> = theirs.db.iter_objects().map(Result::unwrap).collect();
    theirs
        .db
        .with_txn("damage", |db, trans| -> Result<(), saga_db::DbError> {
            for mut event in events {
                event.citation_list.push("nothing".to_owned());
                db.commit(&mut event, trans, None);
            }
            Ok(())
        })
        .unwrap();
    let found = theirs.compare(&db, &Answers::default());
    let rows = found.common.iter().flat_map(|side| &side.rows);
    let rows = rows.filter_map(|row| match &row.offer {
        Offer::Take(id) => Some(id.clone()),
        _ => None,
    });
    let choice = Choice {
        rows: rows.collect(),
        ..Choice::default()
    };
    let (added, _) = add(&mut db, &theirs, &found, &choice, "Paul")
        .unwrap()
        .unwrap();
    assert!(added.facts > 0);
}

/// A private event and a public one of theirs cite the same record: each gets its own citation, and the public one keeps a public proof.
#[test]
fn a_public_event_keeps_a_public_source() {
    let dir = TempDir::new("compare-shared-source");
    let mut db = tree(&dir);
    let mut theirs = theirs(&dir);
    let mut events: Vec<Event> = theirs.db.iter_objects().map(Result::unwrap).collect();
    events.sort_by_key(|e| e.saga_id.clone());
    theirs
        .db
        .with_txn("mark", |db, trans| -> Result<(), saga_db::DbError> {
            let mut source = Source::new();
            source.title = "Shared register".to_owned();
            let mut citation = Citation::new();
            citation.source_handle = Some(db.add(&mut source, trans, true)?);
            let shared = db.add(&mut citation, trans, true)?;
            for (i, event) in events.iter_mut().enumerate() {
                event.private = i % 2 == 0;
                event.citation_list = vec![shared.clone()];
                db.commit(event, trans, None);
            }
            Ok(())
        })
        .unwrap();
    let known: Vec<_> = db
        .iter_objects::<Event>()
        .map(|e| e.unwrap().handle)
        .collect();
    let found = theirs.compare(&db, &Answers::default());
    let news: Vec<&str> = names(&found.absent);
    let choice = choice(&found, &news);
    add(&mut db, &theirs, &found, &choice, "Paul")
        .unwrap()
        .unwrap();
    let mut counts = [0, 0];
    for event in db.iter_objects::<Event>().map(Result::unwrap) {
        if known.contains(&event.handle) || event.citation_list.is_empty() {
            continue;
        }
        counts[usize::from(event.private)] += 1;
        let cited = event.citation_list.iter();
        let marks: Vec<bool> = cited
            .map(|c| db.get_from_handle::<Citation>(c).unwrap().private)
            .collect();
        assert!(event.private || marks.contains(&false), "{event:?}");
        assert!(!event.private || !marks.contains(&false), "{event:?}");
    }
    assert!(counts[0] > 0 && counts[1] > 0, "{counts:?}");
}

/// Two places of theirs with one name, one of them private: the public event keeps a public place, and the private one is not said.
#[test]
fn a_public_event_keeps_a_public_place() {
    for private_first in [true, false] {
        let dir = TempDir::new("compare-shared-place");
        let mut db = tree(&dir);
        let mut theirs = theirs(&dir);
        let mut events: Vec<Event> = theirs.db.iter_objects().map(Result::unwrap).collect();
        events.sort_by_key(|e| e.saga_id.clone());
        theirs
            .db
            .with_txn("mark", |db, trans| -> Result<(), saga_db::DbError> {
                let mut places = Vec::new();
                for private in [false, true] {
                    let mut place = Place::new();
                    place.name.value = "Atlantis".to_owned();
                    place.private = private;
                    places.push(db.add(&mut place, trans, true)?);
                }
                for (i, event) in events.iter_mut().enumerate() {
                    event.private = (i % 2 == 0) == private_first;
                    event.place = places[usize::from(event.private)].clone();
                    db.commit(event, trans, None);
                }
                Ok(())
            })
            .unwrap();
        let found = theirs.compare(&db, &Answers::default());
        let news: Vec<&str> = names(&found.absent);
        let choice = choice(&found, &news);
        add(&mut db, &theirs, &found, &choice, "Paul")
            .unwrap()
            .unwrap();
        let mut counts = [0, 0];
        for event in db.iter_objects::<Event>().map(Result::unwrap) {
            let Ok(place) = db.get_from_handle::<Place>(&event.place) else {
                continue;
            };
            if place.name.value == "Atlantis" {
                counts[usize::from(event.private)] += 1;
                assert_eq!(place.private, event.private, "{event:?}");
            }
        }
        assert!(counts[0] > 0 && counts[1] > 0, "{counts:?}");
    }
}

/// A public hamlet inside a private town of theirs, which Saga keeps as one text: the text names the town, so it is private.
#[test]
fn a_text_that_names_a_private_town_is_private() {
    // The hamlet, the places around it, whether they are private, and what is made.
    let made = made_from("Le Port", &[("Atlantis", true)]);
    assert_eq!(made, [("Le Port, Atlantis".to_owned(), true)]);
    let made = made_from("Port Atlantis", &[("Atlantis", true)]);
    assert_eq!(made, [("Port Atlantis, Atlantis".to_owned(), true)]);
    // A private place that the text does not name: the hamlet has two places around it, and is known by the first.
    let made = made_from("Le Port", &[("Atlantis", false), ("Tlan", true)]);
    assert_eq!(made, [("Le Port, Atlantis".to_owned(), false)]);
}

/// The places made in the user's tree from a public place of theirs, inside these ones.
fn made_from(name: &str, around: &[(&str, bool)]) -> Vec<(String, bool)> {
    let dir = TempDir::new("compare-private-town");
    let mut db = tree(&dir);
    let mut theirs = theirs(&dir);
    let mut events: Vec<Event> = theirs.db.iter_objects().map(Result::unwrap).collect();
    theirs
        .db
        .with_txn("mark", |db, trans| -> Result<(), saga_db::DbError> {
            let mut hamlet = Place::new();
            hamlet.name.value = name.to_owned();
            for (name, private) in around {
                let mut town = Place::new();
                town.name.value = (*name).to_owned();
                town.private = *private;
                hamlet.placeref_list.push(PlaceRef {
                    r#ref: Some(db.add(&mut town, trans, true)?),
                    ..PlaceRef::default()
                });
            }
            let hamlet = db.add(&mut hamlet, trans, true)?;
            for event in &mut events {
                event.place = hamlet.clone();
                db.commit(event, trans, None);
            }
            Ok(())
        })
        .unwrap();
    let found = theirs.compare(&db, &Answers::default());
    let news: Vec<&str> = names(&found.absent);
    let choice = choice(&found, &news);
    add(&mut db, &theirs, &found, &choice, "Paul")
        .unwrap()
        .unwrap();
    db.iter_objects::<Place>()
        .map(|p| p.unwrap())
        .filter(|p| p.name.value.contains("Atlantis"))
        .map(|p| (p.name.value, p.private))
        .collect()
}

/// What their events only mention is not their record in the user's tree either.
#[test]
fn a_mention_of_theirs_stays_a_mention() {
    use saga_calc::records::{act_of, is_record};
    let dir = TempDir::new("compare-mention");
    let mut db = tree(&dir);
    let mut theirs = theirs(&dir);
    let events: Vec<Event> = theirs.db.iter_objects().map(Result::unwrap).collect();
    theirs
        .db
        .with_txn("mark", |db, trans| -> Result<(), saga_db::DbError> {
            let mut source = Source::new();
            source.title = "Shared register".to_owned();
            let mut citation = Citation::new();
            citation.source_handle = Some(db.add(&mut source, trans, true)?);
            db.add(&mut citation, trans, true)?;
            for mut event in events {
                event.citation_list = citation.handle.iter().cloned().collect();
                saga_usecases::records::mark_record(db, &mut event, &citation, false);
                db.commit(&mut event, trans, None);
            }
            Ok(())
        })
        .unwrap();
    let found = theirs.compare(&db, &Answers::default());
    let news: Vec<&str> = names(&found.absent);
    let choice = choice(&found, &news);
    add(&mut db, &theirs, &found, &choice, "Paul")
        .unwrap()
        .unwrap();
    let mut mentions = 0;
    for event in db.iter_objects::<Event>().map(Result::unwrap) {
        for citation in &event.citation_list {
            let citation: Citation = db.get_from_handle(citation).unwrap();
            let source: Source = db
                .get_from_handle(citation.source_handle.as_ref().unwrap())
                .unwrap();
            if let Some(act) = act_of(&event.r#type).filter(|_| source.title == "Shared register") {
                assert!(!is_record(&db, &event, &citation, act));
                mentions += 1;
            }
        }
    }
    assert!(mentions > 0);
}
