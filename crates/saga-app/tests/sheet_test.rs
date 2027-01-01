//! The person sheet (`saga_app::person::sheet::model`) on Gramps' example.gramps, whose home person is I0044, Lewis Anderson Garner.

mod common;

use common::example_db;
use saga_app::person::home_link::{HomeLink, Side, sosa_number, sosa_numbers};
use saga_app::person::identity::{Identities, Identity};
use saga_app::person::life::{self, LifeWhat};
use saga_app::person::sheet::model::{PersonSheet, Sourcing};
use saga_db::DbGeneric;

fn sheet(db: &DbGeneric, saga_id: &str) -> PersonSheet {
    let person = db.get_person_from_saga_id(saga_id).unwrap().unwrap();
    PersonSheet::build(db, person.handle.as_deref().unwrap()).unwrap()
}

/// The home person's sheet: name, Sosa 1, names, vital events and their sourcing, events by date with citations, associations, media, notes, parents with siblings, unions with children.
#[test]
fn home_person_sheet() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let s = sheet(&db, "I0044");
    assert_eq!(s.card.name, "Garner von Zieliński, Lewis Anderson Sr");
    assert_eq!(s.card.years, "1855–1911");
    assert_eq!(s.gender_name, "male");
    assert_eq!(s.sosa.as_ref().map(|s| s.number), Some(1));
    assert_eq!(s.relationship(), None);
    assert_eq!(s.home_link, HomeLink::Home);

    let names: Vec<(&str, &str, bool)> = s
        .names
        .iter()
        .map(|n| (n.type_name.as_str(), n.name.as_str(), n.primary))
        .collect();
    assert_eq!(
        names,
        [
            (
                "Birth Name",
                "Garner von Zieliński, Lewis Anderson Sr",
                true
            ),
            ("Also Known As", "Garner, Louis", false),
            ("Other Name", "Garner, Louie", false),
        ]
    );

    let vitals: Vec<(&str, &str, &str)> = s
        .vitals
        .iter()
        .map(|v| {
            (
                v.kind.as_str(),
                v.event.date.as_str(),
                v.event.place.as_str(),
            )
        })
        .collect();
    assert_eq!(
        vitals,
        [
            ("Birth", "1855-06-21", "Great Falls, MT, USA"),
            ("Marriage", "1875-04-01", "Paragould, Greene, AR, USA"),
            ("Death", "1911-06-28", "Twin Falls, Twin Falls, ID, USA"),
            ("Burial", "1911-07-01", "Twin Falls, Twin Falls, ID, USA"),
        ]
    );
    assert_eq!(s.todo.sourcing, Sourcing::Partial);
    let birth = &s.vitals[0].event;
    assert_eq!(
        birth
            .citations
            .iter()
            .map(|c| c.confidence)
            .collect::<Vec<_>>(),
        [3, 2]
    );
    assert_eq!(birth.citations[1].text, "All possible citations, page 17");

    let events: Vec<&str> = s.events.iter().map(|e| e.type_name.as_str()).collect();
    assert_eq!(events, ["Birth", "Marriage", "Death", "Burial"]);
    assert!(
        s.events
            .windows(2)
            .all(|w| w[0].sort_value <= w[1].sort_value)
    );
    assert!(s.events.iter().all(|e| e.role.is_none()));

    assert_eq!(s.associations.len(), 1);
    assert_eq!(s.associations[0].relation, "Godfather");
    assert_eq!(s.associations[0].person.name, "Garner, Anderson");
    assert_eq!(s.media.len(), 2);
    assert_eq!(s.notes.len(), 4);

    assert_eq!(s.parents.len(), 1);
    let parents = &s.parents[0];
    assert_eq!(parents.father.as_ref().unwrap().name, "Garner, Robert W.");
    assert_eq!(
        parents.mother.as_ref().unwrap().name,
        "Zieliński, Phoebe Emily"
    );
    assert_eq!(parents.marriage, "1849-10-04, Paragould, Greene, AR, USA");
    assert_eq!(parents.siblings.len(), 11);
    assert!(parents.siblings.iter().all(|c| c.handle != s.card.handle));

    assert_eq!(s.unions.len(), 1);
    let union = &s.unions[0];
    assert_eq!(
        union.spouse.as_ref().unwrap().name,
        "Martel, Luella Jacques"
    );
    assert_eq!(union.relationship, "Married");
    assert_eq!(union.marriage, "1875-04-01, Paragould, Greene, AR, USA");
    assert_eq!(union.children[0].name, "Garner, Eugene Stanley");
}

/// The children a parent had in another union are on that parent's side, with their other parent when known; an adopted child is not one of them, and full siblings are not repeated.
#[test]
fn half_siblings_by_side() {
    use saga_model::childref::ChildRef;
    use saga_model::childreftype::ChildRefType;
    use saga_model::family::Family;
    use saga_model::person::Person;

    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let [
        mother,
        husband,
        first_wife,
        eldest,
        full,
        younger,
        adopted,
        stepchild,
    ] = db
        .with_txn("people", |db, trans| {
            let mut handles: [String; 8] = Default::default();
            for handle in &mut handles {
                *handle = db.add_person(&mut Person::new(), trans, true)?;
            }
            Ok::<_, saga_db::DbError>(handles)
        })
        .unwrap();
    // The mother had two daughters of an unknown father, then married a widower: one child together, one she did not bear.
    let families = [
        (None, Some(&mother), vec![&eldest, &full]),
        (Some(&husband), Some(&mother), vec![&younger, &adopted]),
        (Some(&husband), Some(&first_wife), vec![&stepchild]),
    ];
    db.with_txn("families", |db, trans| {
        for (father, mother, children) in families {
            let mut family = Family::new();
            family.father_handle = father.cloned();
            family.mother_handle = mother.cloned();
            for child in &children {
                let mut reference = ChildRef::new();
                reference.r#ref = Some((*child).clone());
                if *child == &adopted {
                    reference.set_mother_relation(ChildRefType::Adopted);
                }
                family.child_ref_list.push(reference);
            }
            let handle = db.add_family(&mut family, trans, true)?;
            for parent in [father, mother].into_iter().flatten() {
                let mut parent = db.get_person_from_handle(parent)?;
                parent.family_list.push(handle.clone());
                db.commit_person(&mut parent, trans, None);
            }
            for child in children {
                let mut child = db.get_person_from_handle(child)?;
                child.parent_family_list.push(handle.clone());
                db.commit_person(&mut child, trans, None);
            }
        }
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();

    // The side, the other parent and the children.
    let half = |handle: &str| -> Vec<(Side, Option<String>, Vec<String>)> {
        PersonSheet::build(&db, handle)
            .unwrap()
            .half_siblings
            .into_iter()
            .map(|half| {
                let children = half.children.into_iter().map(|c| c.handle).collect();
                (half.side, half.other_parent.map(|p| p.handle), children)
            })
            .collect()
    };
    assert_eq!(
        half(&eldest),
        [(Side::Mother, Some(husband.clone()), vec![younger.clone()])]
    );
    assert_eq!(
        half(&younger),
        [
            (
                Side::Father,
                Some(first_wife.clone()),
                vec![stepchild.clone()]
            ),
            (Side::Mother, None, vec![eldest.clone(), full.clone()]),
        ]
    );
    // Adopted by the mother: only the father's other children.
    assert_eq!(
        half(&adopted),
        [(Side::Father, Some(first_wife), vec![stepchild.clone()])]
    );
    assert_eq!(
        half(&stepchild),
        [(Side::Father, Some(mother), vec![younger, adopted])]
    );
    assert_eq!(sheet(&db, "I0044").half_siblings, []);
}

/// The parents of the home person are Sosa 2 and 3; a child is no ancestor, and is the home person's son.
#[test]
fn sosa_and_relationship() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let home = sheet(&db, "I0044");
    let parents = &home.parents[0];
    let father = PersonSheet::build(&db, &parents.father.as_ref().unwrap().handle).unwrap();
    let mother = PersonSheet::build(&db, &parents.mother.as_ref().unwrap().handle).unwrap();
    assert_eq!(father.sosa.as_ref().map(|s| s.number), Some(2));
    assert_eq!(mother.sosa.as_ref().map(|s| s.number), Some(3));
    assert_eq!(father.sosa.unwrap().of.name, home.card.name);
    let child = PersonSheet::build(&db, &home.unions[0].children[0].handle).unwrap();
    assert_eq!(child.sosa, None);
    let (relationship, of) = child.relationship().unwrap();
    assert_eq!(relationship, "son");
    assert_eq!(of.handle, home.card.handle);
}

/// What tells a person from their namesakes: ID, Sosa number, dates with places, parents, spouse with the marriage, children, the last ones counted.
#[test]
fn what_tells_a_person_from_a_namesake() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let mut people = Identities::default();
    let home = sheet(&db, "I0044");
    let me = people.get(&db, &home.card.handle).unwrap();
    assert_eq!(me.summary(), "I0044 · Sosa 1 · 1855–1911");
    assert_eq!(
        me.parents_text(),
        "Parents: Robert W. Garner, Phoebe Emily Zieliński"
    );
    let lines = |of: &Identity, title: &str| {
        let found = of.details.iter().find(|(t, _)| t == title);
        found.map(|(_, lines)| lines.clone()).unwrap_or_default()
    };
    assert_eq!(lines(&me, "Birth"), ["1855-06-21, Great Falls, MT, USA"]);
    assert_eq!(
        lines(&me, "Death"),
        ["1911-06-28, Twin Falls, Twin Falls, ID, USA"]
    );
    assert_eq!(lines(&me, "Parents").len(), 2);
    let spouses = lines(&me, "Spouses");
    assert_eq!(spouses.len(), 1);
    assert!(spouses[0].starts_with("Luella Jacques Martel"));
    assert!(spouses[0].ends_with(" · 1875-04-01, Paragould, Greene, AR, USA"));
    assert_eq!(
        lines(&me, "Children").len(),
        home.unions[0].children.len().min(13)
    );

    // Their father has twelve children, all named; a child is no ancestor.
    let father = &home.parents[0].father.as_ref().unwrap().handle;
    let father = people.get(&db, father).unwrap();
    assert_eq!(father.sosa, Some(2));
    assert_eq!(lines(&father, "Children").len(), 12);
    let child = &home.unions[0].children[0].handle;
    assert_eq!(people.get(&db, child).unwrap().sosa, None);
    assert!(people.get(&db, "nobody").is_none());
}

/// The numbers of all the ancestors, read at once, are those that each one is given alone.
#[test]
fn every_sosa_number_at_once() {
    let db = example_db();
    let home = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let all = sosa_numbers(&db, &home);
    assert!(all.len() > 3);
    for handle in db.get_person_handles() {
        assert_eq!(sosa_number(&db, &home, &handle), all.get(&handle).copied());
    }
}

/// Every person of example.gramps has a sheet; an event names its other participants with their role, never the person.
#[test]
fn every_sheet_builds() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let mut with_participants = 0;
    for handle in db.get_person_handles() {
        let s = PersonSheet::build(&db, &handle).unwrap();
        assert_eq!(s.card.handle, handle);
        for event in &s.events {
            assert!(event.participants.iter().all(|(p, _)| p.handle != handle));
            if !event.participants.is_empty() {
                with_participants += 1;
            }
        }
    }
    assert!(with_participants > 0);
}

/// The photo of the sheet's header is the person's first media when it is an image, as in Gramps' relationship view (`write_person`); some people of the example have one.
#[test]
fn photo_is_the_first_image_media() {
    let db = example_db();
    let mut photos = 0;
    for person in db.iter_people().filter_map(Result::ok) {
        let sheet = PersonSheet::build(&db, person.handle.as_deref().unwrap()).unwrap();
        let photo = sheet.portrait.as_ref();
        match sheet.media.first() {
            Some(first) if first.mime.starts_with("image") => {
                assert_eq!(photo, Some(first));
                photos += 1;
            }
            _ => assert_eq!(photo, None),
        }
    }
    assert!(photos > 0);
}

/// The web addresses of a citation's text, which the sheet makes links, without the punctuation after them.
#[test]
fn web_addresses_of_a_text() {
    let text = "AD 56, https://recherche.archives.morbihan.fr/ark:/15049/vta5/daogrp/0/11. Voir aussi http://a.fr/x, fin";
    let urls: Vec<&str> = saga_app::ui::text::url_ranges(text)
        .into_iter()
        .map(|r| &text[r])
        .collect();
    assert_eq!(
        urls,
        [
            "https://recherche.archives.morbihan.fr/ark:/15049/vta5/daogrp/0/11",
            "http://a.fr/x"
        ]
    );
    assert!(saga_app::ui::text::url_ranges("no address; http:// alone").is_empty());
}

/// The civil status cards: an icon per kind, and the age at death beside the death (`get_age`).
#[test]
fn vitals_icons_and_age_at_death() {
    let db = example_db();
    let mut aged = 0;
    for person in db.iter_people().filter_map(Result::ok) {
        let sheet = PersonSheet::build(&db, person.handle.as_deref().unwrap()).unwrap();
        for vital in &sheet.vitals {
            assert!(["birth", "baptism", "marriage", "death", "burial"].contains(&vital.icon));
            if vital.icon != "death" {
                assert_eq!(vital.age, None);
            }
            if let Some(age) = &vital.age {
                assert!(age.starts_with("aged "), "{age}");
                aged += 1;
            }
        }
    }
    assert!(aged > 0);
}

/// The age at death in the header is in whole years, as in the timeline: someone who dies before their birthday has not turned that age. Gramps rounds to the nearest year.
#[test]
fn the_age_at_death_is_not_rounded_up() {
    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let death = sheet(&db, "I0044").vitals[2].event.handle.clone();
    let mut event = db.get_event_from_handle(&death).unwrap();
    // Born on 1855-06-21.
    event.date = date("1912-05-01");
    saga_usecases::edit::save_event(&mut db, &mut event).unwrap();
    let sheet = sheet(&db, "I0044");
    assert_eq!(sheet.vitals[2].age.as_deref(), Some("aged 56 years"));
}

/// The marriages of the civil status: one per family that has a marriage or an event standing for it; each union says who the spouse was, their parents and their death.
#[test]
fn marriages_in_the_civil_status() {
    let db = example_db();
    let home = sheet(&db, "I0044");
    let icons: Vec<&str> = home.vitals.iter().map(|v| v.icon).collect();
    assert_eq!(icons, ["birth", "marriage", "death", "burial"]);
    let mut with_parents = 0;
    for person in db.iter_people().filter_map(Result::ok) {
        let sheet = PersonSheet::build(&db, person.handle.as_deref().unwrap()).unwrap();
        let marriages = sheet.vitals.iter().filter(|v| v.icon == "marriage").count();
        assert!(marriages <= sheet.unions.len());
        for union in &sheet.unions {
            let summary = union.summary.as_ref();
            assert_eq!(summary.map(|s| &s.card), union.spouse.as_ref());
            with_parents +=
                usize::from(summary.is_some_and(|s| s.father.is_some() || s.mother.is_some()));
        }
    }
    assert!(with_parents > 0);
}

/// A marriage counts in the light: without a source it keeps the civil status from being complete, with one it does not (the user's decision of 2026-12-25).
#[test]
fn a_marriage_counts_in_the_light() {
    let mut db = example_db();
    let before = sheet(&db, "I0044");
    let source = db
        .get_event_from_handle(&before.vitals[0].event.handle)
        .unwrap()
        .citation_list;
    let mut cite = |index: usize, citations: Vec<String>| {
        let mut event = db
            .get_event_from_handle(&before.vitals[index].event.handle)
            .unwrap();
        event.citation_list = citations;
        saga_usecases::edit::save_event(&mut db, &mut event).unwrap();
        sheet(&db, "I0044").todo.sourcing
    };
    for index in [0, 2, 3] {
        cite(index, source.clone());
    }
    assert_eq!(cite(1, Vec::new()), Sourcing::Partial);
    assert_eq!(cite(1, source.clone()), Sourcing::Complete);
}

fn date(text: &str) -> saga_date::Date {
    saga_date::datehandler::parse(text)
}

/// The age at an event: exact between two full dates, an interval when a date does not say the day, "about" for an approximate one, nothing before the birth or without a year.
#[test]
fn the_age_at_an_event() {
    saga_app::i18n::init_language("en_US");
    let age = |birth: &str, at: &str| life::age(&date(birth), &date(at));
    assert_eq!(age("1872-04-15", "1905-05-14").as_deref(), Some("33 years"));
    assert_eq!(age("1872-04-15", "1905-04-14").as_deref(), Some("32 years"));
    assert_eq!(age("1872-04-15", "1901").as_deref(), Some("28–29 years"));
    assert_eq!(
        age("1872", "1901-06").as_deref(),
        Some("28–29 years"),
        "a year of birth alone"
    );
    assert_eq!(
        age("1872-04-15", "1872-05").as_deref(),
        Some("under 1 year")
    );
    assert_eq!(age("1872-04-15", "1873-05-01").as_deref(), Some("1 year"));
    assert_eq!(
        age("about 1872", "1901-06-01").as_deref(),
        Some("about 28–29 years")
    );
    assert_eq!(age("1872-04-15", "1850"), None);
    assert_eq!(age("1872-04-15", "after 1900"), None);
    assert_eq!(age("", "1900"), None);
}

/// The age beside the year of the timeline has the signs of the dates it comes from.
#[test]
fn the_age_has_the_signs_of_the_dates() {
    saga_app::i18n::init_language("en_US");
    let mark = |birth: &str, at: &str| {
        life::age_mark(&date(birth), &date(at)).map(|age| age.replace('\u{a0}', " "))
    };
    let born = "1874-11-11";
    assert_eq!(mark(born, "1898-11-06").as_deref(), Some("23 years"));
    assert_eq!(mark(born, "1921").as_deref(), Some("46–47 years"));
    assert_eq!(mark(born, "after 1921").as_deref(), Some("> 46 years"));
    assert_eq!(mark(born, "before 1921").as_deref(), Some("< 47 years"));
    assert_eq!(mark(born, "about 1921").as_deref(), Some("~ 46–47 years"));
    assert_eq!(
        mark(born, "between 1918 and 1921").as_deref(),
        Some("43 / 47 years")
    );
    assert_eq!(
        mark("before 1874", "1921-06-01").as_deref(),
        Some("> 46 years")
    );
    assert_eq!(
        mark("after 1874", "1921-06-01").as_deref(),
        Some("< 48 years")
    );
    // Nothing can be said of an age open on both sides, nor before the birth.
    assert_eq!(mark("after 1874", "after 1921"), None);
    assert_eq!(mark("before 1874", "before 1921"), None);
    assert_eq!(mark(born, "before 1850"), None);
    assert_eq!(mark(born, "from 1900"), None);
    assert_eq!(mark("", "after 1921"), None);
}

/// A father who died "after 1890" is not said to have died in 1890: the year has the sign, on the timeline and beside his name, and the date is written in words.
#[test]
fn a_death_after_a_year_says_so() {
    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let fathers_death = |line: &life::LifeLine| matches!(&line.what, LifeWhat::Relative { text, .. } if text == "Father's death,");
    let orphan = db
        .iter_people()
        .filter_map(Result::ok)
        .filter_map(|person| person.handle)
        .find(|handle| {
            let s = PersonSheet::build(&db, handle).unwrap();
            s.life.iter().any(fathers_death)
        })
        .unwrap();
    let death = |db: &DbGeneric| {
        let s = PersonSheet::build(db, &orphan).unwrap();
        let line = s
            .life
            .iter()
            .find(|line| fathers_death(line))
            .cloned()
            .unwrap();
        let LifeWhat::Relative { person, when, .. } = line.what else {
            unreachable!()
        };
        (line.year.replace('\u{a0}', " "), person, when)
    };
    let (known, father, _) = death(&db);
    let father = db.get_person_from_handle(&father.handle).unwrap();
    let event = father
        .get_death_ref()
        .and_then(|r| r.r#ref.clone())
        .unwrap();
    let mut set = |text: &str| {
        db.with_txn("death", |db, trans| {
            let mut event = db.get_event_from_handle(&event)?;
            event.date = date(text);
            db.commit_event(&mut event, trans, None);
            Ok::<_, saga_db::DbError>(())
        })
        .unwrap();
        death(&db)
    };
    let after = format!("after {known}");
    let (year, person, when) = set(&after);
    assert_eq!(year, format!("> {known}"));
    assert_eq!(when.as_deref(), Some(after.as_str()));
    let years = person.years.replace('\u{a0}', " ");
    assert!(years.ends_with(&format!(" – > {known}")), "{years}");
    assert!(person.dates.unwrap().ends_with(&format!(" – {after}")));
    let (year, _, when) = set(&format!("{known}-05-02"));
    assert_eq!((year, when), (known, None));
}

/// The life: every event of the sheet once, in its order, with the marriage's spouse and family; and among them those of the close family, during the person's life only.
#[test]
fn the_life_holds_every_event_once_and_the_close_family() {
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let s = sheet(&db, "I0044");
    let own: Vec<usize> = s
        .life
        .iter()
        .filter_map(|line| match &line.what {
            LifeWhat::Own { event, .. } => Some(*event),
            LifeWhat::Relative { .. } => None,
        })
        .collect();
    assert_eq!(own, (0..s.events.len()).collect::<Vec<_>>());
    let marriage = s
        .life
        .iter()
        .find(|line| {
            matches!(
                &line.what,
                LifeWhat::Own {
                    icon: "marriage",
                    ..
                }
            )
        })
        .unwrap();
    let LifeWhat::Own { family, spouse, .. } = &marriage.what else {
        unreachable!()
    };
    assert_eq!(family.as_ref(), Some(&s.unions[0].handle));
    assert_eq!(spouse, &s.unions[0].spouse);
    assert_eq!(marriage.year, "1875");
    assert_eq!(marriage.age.as_deref(), Some("19 years"));
    assert_eq!(s.life[0].age, None, "no age at the birth");

    let relatives: Vec<&str> = s
        .life
        .iter()
        .filter_map(|line| match &line.what {
            LifeWhat::Relative { text, .. } => Some(text.as_str()),
            LifeWhat::Own { .. } => None,
        })
        .collect();
    assert!(relatives.contains(&"Birth of a son,"), "{relatives:?}");
    for line in &s.life {
        if matches!(line.what, LifeWhat::Relative { .. }) {
            let year: i32 = line.year.parse().unwrap();
            assert!((1855..=1911).contains(&year), "{line:?}");
        }
    }
    // Someone with an event without a date: it comes last.
    for person in db.iter_people().filter_map(Result::ok) {
        let s = PersonSheet::build(&db, person.handle.as_deref().unwrap()).unwrap();
        let undated: Vec<bool> = s
            .life
            .iter()
            .map(|line| match &line.what {
                LifeWhat::Own { event, .. } => s.events[*event].sort_value == 0,
                LifeWhat::Relative { .. } => false,
            })
            .collect();
        assert!(undated.windows(2).all(|w| w[0] <= w[1]));
        let own = undated.len()
            - s.life
                .iter()
                .filter(|l| matches!(l.what, LifeWhat::Relative { .. }))
                .count();
        assert_eq!(own, s.events.len());
    }
}

/// The link with the home person: up to them for an ancestor, by the common ancestor for the others, a sentence alone for the home person and for someone without a link.
#[test]
fn the_link_with_the_home_person() {
    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let home = sheet(&db, "I0044");
    let steps = |s: &PersonSheet| match &s.home_link {
        HomeLink::Related { steps, .. } => steps.clone(),
        other => panic!("{other:?}"),
    };

    // A grandmother: herself, the parent, the home person.
    let side = home
        .grandparents
        .iter()
        .find(|g| g.family.mother.is_some())
        .unwrap();
    let handle = &side.family.mother.as_ref().unwrap().handle;
    let grandmother = PersonSheet::build(&db, handle).unwrap();
    let list = steps(&grandmother);
    let number = grandmother.sosa.as_ref().unwrap().number;
    assert_eq!(grandmother.sosa.as_ref().unwrap().generation(), 3);
    assert_eq!(
        list.iter().map(|s| s.sosa).collect::<Vec<_>>(),
        [Some(number), Some(number / 2), Some(1)]
    );
    assert_eq!(list[0].card.handle, *handle);
    assert_eq!(list[2].card, home.card);
    // A child of this line is not its mother's by birth in the example.
    assert_eq!(list[0].relation, "stepgrandmother");
    let parent = PersonSheet::build(&db, &list[1].card.handle).unwrap();
    assert_eq!(
        Some(list[1].relation.as_str()),
        parent.relationship().map(|(text, _)| text),
        "the words of the calculator all along the line"
    );
    assert!(list.iter().all(|s| !s.common));
    let HomeLink::Related { side: of, .. } = &grandmother.home_link else {
        unreachable!()
    };
    assert_eq!(*of, Some(side.side));
    assert!([Side::Father, Side::Mother].contains(&side.side));

    // A sibling's line turns at a parent.
    let sibling = &home.parents[0].siblings[0];
    let list = steps(&PersonSheet::build(&db, &sibling.handle).unwrap());
    assert_eq!(list.len(), 3);
    assert_eq!(list[0].card, *sibling);
    assert!(list[1].common && !list[0].common && !list[2].common);
    assert!([Some(2), Some(3)].contains(&list[1].sosa));

    // A child is under the home person, who ends the list.
    let child = &home.unions[0].children[0];
    let list = steps(&PersonSheet::build(&db, &child.handle).unwrap());
    assert_eq!(list.len(), 2);
    assert_eq!(list[1].card, home.card);

    // Every kind of link ends at the home person.
    let mut unrelated = 0;
    for person in db.iter_people().filter_map(Result::ok).take(400) {
        let s = PersonSheet::build(&db, person.handle.as_deref().unwrap()).unwrap();
        match &s.home_link {
            HomeLink::Related { steps, .. } if !steps.is_empty() => {
                assert_eq!(steps[0].card, s.card);
                assert_eq!(steps.last().unwrap().card, home.card);
                assert!(steps.iter().filter(|s| s.common).count() <= 1);
                for step in &steps[1..steps.len() - 1] {
                    let other = PersonSheet::build(&db, &step.card.handle).unwrap();
                    let word = other.relationship().map(|(text, _)| text.to_owned());
                    assert_eq!(word.as_deref(), Some(step.relation.as_str()));
                }
            }
            HomeLink::Unrelated(_) => unrelated += 1,
            _ => {}
        }
    }
    assert!(unrelated > 0);

    db.set_default_person_handle(None);
    assert_eq!(sheet(&db, "I0044").home_link, HomeLink::NoHome);
}

/// The sheet's map: the places with coordinates of the person's events, then of the person's families' events, each once, with the kinds of the events held there (`GeoPerson._createmap_for_one_person`).
#[test]
fn sheet_map_holds_the_places_of_the_events() {
    use saga_app::places::place_map::Kind;
    use saga_model::eventbase::EventBase;
    saga_app::i18n::init_language("en_US");
    let db = example_db();
    let s = sheet(&db, "I0044");
    let person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    let mut events: Vec<String> = person
        .get_event_ref_list()
        .iter()
        .filter_map(|r| r.r#ref.clone())
        .collect();
    for family in person.get_family_handle_list() {
        let family = db.get_family_from_handle(family).unwrap();
        events.extend(
            family
                .get_event_ref_list()
                .iter()
                .filter_map(|r| r.r#ref.clone()),
        );
    }
    let mut expected: Vec<String> = Vec::new();
    let mut marriages = 0;
    for event in &events {
        let event = db.get_event_from_handle(event).unwrap();
        let place = db.get_place_from_handle(&event.place);
        let Ok(place) = place else { continue };
        if saga_app::places::osm_map::decimal(&place.lat, &place.long).is_none() {
            continue;
        }
        if Kind::of(event.get_type()) == Kind::Marriage {
            marriages += 1;
        }
        if !expected.contains(&event.place) {
            expected.push(event.place.clone());
        }
    }
    assert!(!expected.is_empty());
    let got: Vec<&String> = s.places.iter().map(|p| &p.handle).collect();
    assert_eq!(got, expected.iter().collect::<Vec<_>>());
    assert!(
        s.places
            .iter()
            .all(|p| !p.title.is_empty() && p.events() > 0)
    );
    assert_eq!(
        s.places.iter().map(|p| p.counts[2]).sum::<usize>(),
        marriages
    );
    assert!(s.places.iter().all(|p| !p.kinds().is_empty()));
}

/// An event in a hamlet without coordinates is on the sheet's map, at the commune around the hamlet, on the same marker as the events of the commune; the marker names the hamlet.
#[test]
fn sheet_map_shows_a_hamlet_without_coordinates_at_its_commune() {
    use saga_app::places::place_map::Kind;
    use saga_model::place::Place;
    use saga_model::placeref::PlaceRef;
    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let before = sheet(&db, "I0044");
    let mut commune = Place::new();
    commune.name.set_value("Valbrune".to_owned());
    commune.lat = "45.8".to_owned();
    commune.long = "1.2".to_owned();
    let commune = db
        .with_txn("commune", |db, trans| {
            db.add_place(&mut commune, trans, true)
        })
        .unwrap();
    let mut hamlet = Place::new();
    hamlet.name.set_value("Le Moulin".to_owned());
    let mut within = PlaceRef::new();
    within.r#ref = Some(commune.clone());
    hamlet.placeref_list.push(within);
    let hamlet = db
        .with_txn("hamlet", |db, trans| db.add_place(&mut hamlet, trans, true))
        .unwrap();
    for (vital, place) in [(0, &commune), (2, &hamlet)] {
        let handle = &before.vitals[vital].event.handle;
        let mut event = db.get_event_from_handle(handle).unwrap();
        event.place = place.clone();
        db.with_txn("event", |db, trans| {
            db.commit_event(&mut event, trans, None);
            Ok::<_, saga_db::DbError>(())
        })
        .unwrap();
    }

    let s = sheet(&db, "I0044");
    let place = s.places.iter().find(|p| p.handle == commune).unwrap();
    assert!(s.places.iter().all(|p| p.handle != hamlet));
    assert_eq!(place.kinds(), [Kind::Birth, Kind::Death]);
    assert_eq!(place.stands_for, ["Le Moulin"]);
    assert_eq!(
        place.tip(),
        "Valbrune · 2 events · Shown here, without coordinates of their own: Le Moulin"
    );
}

/// "Records" holds the media of the events and of their citations, each once with its events, apart from the person's own media (a Saga addition).
#[test]
fn records_are_the_media_of_the_events_and_their_citations() {
    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let before = sheet(&db, "I0044");
    let shown = before.all_media();
    let media: Vec<String> = db
        .iter_media()
        .filter_map(|m| m.ok()?.handle)
        .filter(|h| shown.iter().all(|line| line.handle != *h))
        .take(2)
        .collect();
    let reference = |handle: &String| {
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = Some(handle.clone());
        media_ref
    };
    let mut birth = db
        .get_event_from_handle(&before.vitals[0].event.handle)
        .unwrap();
    let mut death = db
        .get_event_from_handle(&before.vitals[2].event.handle)
        .unwrap();
    let mut citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    // One image on the citation of the birth and on the death, another on the death only.
    citation.media_list.push(reference(&media[0]));
    citation.page = "view 4".to_owned();
    death
        .media_list
        .extend([reference(&media[0]), reference(&media[1])]);
    db.with_txn("test", |db, trans| {
        db.commit_citation(&mut citation, trans, None);
        db.commit_event(&mut birth, trans, None);
        db.commit_event(&mut death, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let after = sheet(&db, "I0044");
    assert_eq!(after.media, before.media);
    let events = |handle: &String| {
        let mut found = after.records.iter().filter(|r| r.line.handle == *handle);
        let record = found.next().unwrap();
        assert!(found.next().is_none());
        record.events.clone()
    };
    assert_eq!(
        events(&media[0]),
        ["Birth, 1855-06-21", "Death, 1911-06-28"]
    );
    assert_eq!(events(&media[1]), ["Death, 1911-06-28"]);
    let page = |handle: &String| {
        let record = after.records.iter().find(|r| r.line.handle == *handle);
        record.unwrap().page.clone()
    };
    assert_eq!(
        (page(&media[0]).as_str(), page(&media[1]).as_str()),
        ("view 4", "")
    );
    assert_eq!(
        after.all_media().len(),
        after.media.len() + after.records.len()
    );
}

/// A record the person has a region on is shown once, under "Records", cropped to the region, and is not their portrait; a photograph of an event stays with the person's own media.
#[test]
fn a_record_framed_on_the_person_is_shown_once() {
    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let before = sheet(&db, "I0044");
    let mut person = db.get_person_from_handle(&before.card.handle).unwrap();
    let mut birth = db
        .get_event_from_handle(&before.vitals[0].event.handle)
        .unwrap();
    let mut citation = db
        .get_citation_from_handle(&birth.citation_list[0])
        .unwrap();
    let shown = before.all_media();
    let record = db
        .iter_media()
        .filter_map(Result::ok)
        .find(|m| {
            m.mime.starts_with("image")
                && shown.iter().all(|l| Some(&l.handle) != m.handle.as_ref())
        })
        .and_then(|m| m.handle)
        .unwrap();
    let mut reference = saga_model::mediaref::MediaRef::new();
    reference.r#ref = Some(record.clone());
    citation.media_list.push(reference.clone());
    birth.media_list.push(person.media_list[0].clone());
    // The frame drawn on the record comes first among the person's media.
    reference.rect = Some([10, 20, 60, 80]);
    person.media_list.insert(0, reference);
    db.with_txn("test", |db, trans| {
        db.commit_citation(&mut citation, trans, None);
        db.commit_event(&mut birth, trans, None);
        db.commit_person(&mut person, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let after = sheet(&db, "I0044");
    assert_eq!(after.media, before.media);
    assert_eq!(after.portrait, before.portrait);
    let all = after.all_media();
    let lines: Vec<_> = all.iter().filter(|l| l.handle == record).collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].rect, Some([10, 20, 60, 80]));
    assert_eq!(all.len(), before.all_media().len() + 1);
    // The document view shows a record alone, and the person's own media together.
    let at = all.iter().position(|l| l.handle == record).unwrap();
    assert_eq!(after.viewer(at), (vec![all[at].clone()], 0));
    assert_eq!(after.viewer(0), (after.media.clone(), 0));
}

/// The record of a union is about both spouses: the frame drawn for one crops it on the sheet of the other, who may have their own; a media of the family itself is on both sheets.
#[test]
fn the_record_of_a_union_is_on_both_sheets() {
    use saga_model::mediaref::MediaRef;

    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let husband = sheet(&db, "I0044");
    let union = &husband.unions[0];
    let wife = union.spouse.clone().unwrap();
    let mut family = db.get_family_from_handle(&union.handle).unwrap();
    let mut event = family
        .event_ref_list
        .iter()
        .find_map(|r| db.get_event_from_handle(r.r#ref.as_deref()?).ok())
        .unwrap();
    let mut citation = saga_model::citation::Citation::new();
    citation.source_handle = db.iter_sources().find_map(|s| s.ok()?.handle);
    let (mut record, mut photo) = (
        saga_model::media::Media::new(),
        saga_model::media::Media::new(),
    );
    record.mime = "image/jpeg".to_owned();
    photo.mime = "image/jpeg".to_owned();
    let mut person = db.get_person_from_handle(&husband.card.handle).unwrap();
    let frame = [40, 30, 95, 90];
    db.with_txn("test", |db, trans| {
        let mut reference = MediaRef::new();
        reference.r#ref = Some(db.add_media(&mut record, trans, true)?);
        citation.media_list.push(reference.clone());
        reference.rect = Some(frame);
        person.media_list.push(reference);
        let mut reference = MediaRef::new();
        reference.r#ref = Some(db.add_media(&mut photo, trans, true)?);
        family.media_list.push(reference);
        let handle = db.add_citation(&mut citation, trans, true)?;
        event.citation_list.push(handle);
        db.commit_event(&mut event, trans, None);
        db.commit_person(&mut person, trans, None);
        db.commit_family(&mut family, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let find = |sheet: &PersonSheet, media: &saga_model::media::Media| {
        let found = |r: &&saga_app::media::record_media::RecordMedia| {
            Some(&r.line.handle) == media.handle.as_ref()
        };
        sheet.records.iter().find(found).cloned().unwrap()
    };
    let wife_id = db.get_person_from_handle(&wife.handle).unwrap().saga_id;
    let wife_id = wife_id.unwrap();
    let (his, hers) = (sheet(&db, "I0044"), sheet(&db, &wife_id));
    assert_eq!(find(&his, &record).line.rect, Some(frame));
    assert_eq!(find(&hers, &record).line.rect, Some(frame));
    assert_eq!(
        find(&his, &photo).events,
        [format!("Union with {}", wife.name)]
    );
    assert_eq!(
        find(&hers, &photo).events,
        [format!("Union with {}", husband.card.name)]
    );

    // Her own frame is hers.
    let media = record.handle.clone().unwrap();
    saga_usecases::media::save_region(
        &mut db,
        &wife.handle,
        &media,
        None,
        Some([1, 2, 30, 40]),
        None,
    )
    .unwrap();
    assert_eq!(
        find(&sheet(&db, &wife_id), &record).line.rect,
        Some([1, 2, 30, 40])
    );
    assert_eq!(find(&sheet(&db, "I0044"), &record).line.rect, Some(frame));
}

/// Two citations of one source for the same event are the pages of one record: one card, opened with its pages in the order of the views. The same file twice is one page, and another source is another record.
#[test]
fn the_pages_of_a_record_are_one_card() {
    use saga_model::citation::Citation;
    use saga_model::mediaref::MediaRef;

    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let before = sheet(&db, "I0044");
    let mut birth = db
        .get_event_from_handle(&before.vitals[0].event.handle)
        .unwrap();
    let sources: Vec<String> = db
        .iter_sources()
        .filter_map(|s| s.ok()?.handle)
        .take(2)
        .collect();
    let mut media: Vec<_> = (0..4)
        .map(|i| {
            let mut media = saga_model::media::Media::new();
            // The third is the file of the first.
            media.path = format!("view-{}.jpg", i % 3 % 2 + i / 3 * 2);
            media.mime = "image/jpeg".to_owned();
            media
        })
        .collect();
    assert_eq!(media[0].path, media[2].path);
    db.with_txn("test", |db, trans| {
        // The second page comes first in the event.
        for (i, (view, source)) in [("view 63", 0), ("view 9", 0), ("view 63", 0), ("view 1", 1)]
            .into_iter()
            .enumerate()
        {
            let handle = db.add_media(&mut media[i], trans, true)?;
            let mut reference = MediaRef::new();
            reference.r#ref = Some(handle);
            let mut citation = Citation::new();
            citation.source_handle = Some(sources[source].clone());
            citation.page = view.to_owned();
            citation.media_list.push(reference);
            let handle = db.add_citation(&mut citation, trans, true)?;
            birth.citation_list.push(handle);
        }
        db.commit_event(&mut birth, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    let after = sheet(&db, "I0044");
    let new = &after.records[..];
    let record = new.iter().position(|r| r.page == "view 9").unwrap();
    assert_eq!(new[record].line.path, media[1].path);
    let more: Vec<_> = new[record].more.iter().map(|(l, p)| (&l.path, p)).collect();
    assert_eq!(more, [(&media[0].path, &"view 63".to_owned())]);
    assert_eq!(new[record].note(), "Birth, 1855-06-21 · view 9 · view 63");
    // One citation with both images says its views once.
    let mut both = new[record].clone();
    both.more[0].1 = both.page.clone();
    assert_eq!(both.note(), "Birth, 1855-06-21 · view 9");
    let other = new.iter().find(|r| r.page == "view 1").unwrap();
    assert!(other.more.is_empty());
    assert_eq!(after.records.len(), before.records.len() + 2);
    let (pages, at) = after.viewer(after.media.len() + record);
    let paths: Vec<_> = pages.iter().map(|l| &l.path).collect();
    assert_eq!((paths, at), (vec![&media[1].path, &media[0].path], 0));
    // Their thumbnails are all made.
    assert!(pages.iter().all(|page| after.all_media().contains(page)));
}

/// What the edit form takes, the sheet shows: the title and the nickname of the name, the private mark, the tags with their colours, the attributes and whether a source backs each.
#[test]
fn title_nickname_privacy_tags_and_attributes() {
    use saga_model::attribute::{Attribute, AttributeRoot};
    use saga_model::tag::Tag;

    let mut db = example_db();
    assert!(!sheet(&db, "I0044").private);

    let tag = db
        .with_txn("tag", |db, trans| {
            let mut tag = Tag::new();
            tag.set_name("To check");
            tag.set_color("#ffff00000000");
            Ok::<_, saga_db::DbError>(db.add_tag(&mut tag, trans))
        })
        .unwrap();
    let citation = db
        .iter_citations()
        .filter_map(Result::ok)
        .find_map(|c| c.handle)
        .unwrap();
    let mut person = db.get_person_from_saga_id("I0044").unwrap().unwrap();
    person.primary_name.set_title("Dr");
    person.primary_name.set_nick_name("Lew");
    person.private = true;
    person.tag_list = vec![tag];
    let mut sourced = Attribute::new();
    sourced.set_value("Tall, blue eyes".to_owned());
    sourced.citation_list.push(citation);
    let mut bare = Attribute::new();
    bare.set_value("1432".to_owned());
    person.attribute_list = vec![sourced, bare];
    saga_usecases::edit::save_person(&mut db, &mut person).unwrap();

    let s = sheet(&db, "I0044");
    assert_eq!((s.title.as_str(), s.nick.as_str()), ("Dr", "Lew"));
    assert!(s.private);
    assert_eq!(s.tags, [("To check".to_owned(), Some(0xff0000))]);
    let lines: Vec<(&str, bool)> = s
        .attributes
        .iter()
        .map(|a| (a.value.as_str(), a.sourced))
        .collect();
    assert_eq!(lines, [("Tall, blue eyes", true), ("1432", false)]);
    assert!(!s.attributes[0].kind.is_empty());
}

/// A union recorded twice, the second time in the French Republican calendar: both spouses have the two marriages, and the year is that of our calendar.
#[test]
fn a_second_marriage_record_is_on_both_sheets() {
    use saga_model::sagatype::SagaType;

    saga_app::i18n::init_language("en_US");
    let mut db = example_db();
    let husband = sheet(&db, "I0044");
    let union = &husband.unions[0];
    let wife = union.spouse.clone().unwrap().handle;
    let mut family = db.get_family_from_handle(&union.handle).unwrap();
    let mut date = saga_date::Date::from_ymd(12, 4, 3);
    date.set_calendar(saga_date::Calendar::French);
    let mut event = saga_model::event::Event::new();
    event.r#type =
        saga_model::eventtype::EventType::from_value(saga_model::eventtype::EventType::MARRIAGE);
    event.date = date;
    db.with_txn("test", |db, trans| {
        let mut reference = saga_model::eventref::EventRef::new();
        reference.r#ref = Some(db.add_event(&mut event, trans, true)?);
        family.event_ref_list.push(reference);
        db.commit_family(&mut family, trans, None);
        Ok::<(), saga_db::DbError>(())
    })
    .unwrap();
    for person in [&husband.card.handle, &wife] {
        let sheet = PersonSheet::build(&db, person).unwrap();
        let marriages = sheet.events.iter().filter(|e| e.type_name == "Marriage");
        assert_eq!(marriages.count(), 2);
        let line = sheet.life.iter().find(|line| match &line.what {
            LifeWhat::Own { event: at, .. } => {
                Some(&sheet.events[*at].handle) == event.handle.as_ref()
            }
            LifeWhat::Relative { .. } => false,
        });
        assert_eq!(line.unwrap().year, "1803");
    }
}
