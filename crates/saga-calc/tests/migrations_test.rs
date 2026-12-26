//! The migrations of the branches of a person, a Saga addition (`saga_calc::migrations`), on an invented family.

use saga_calc::migrations::{Branch, Migrations, collect};
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::childref::ChildRef;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placeref::PlaceRef;
use saga_model::placetype::PlaceType;
use saga_model::sagatype::SagaType;
use saga_model::surname::Surname;

struct Tree(DbGeneric);

impl Tree {
    fn place(&mut self, name: &str, kind: i32, at: Option<(&str, &str)>, within: &str) -> Handle {
        let mut place = Place::new();
        place.name.set_value(name.to_owned());
        place.place_type = PlaceType::from_value(kind);
        if let Some((lat, long)) = at {
            place.lat = lat.to_owned();
            place.long = long.to_owned();
        }
        if !within.is_empty() {
            let mut reference = PlaceRef::new();
            reference.r#ref = Some(within.to_owned());
            place.placeref_list.push(reference);
        }
        self.0
            .with_txn("place", |db, trans| db.add_place(&mut place, trans, true))
            .unwrap()
    }

    fn events(&mut self, events: &[(i32, &str, &str)]) -> Vec<EventRef> {
        events
            .iter()
            .map(|(kind, date, place)| {
                let mut event = Event::new();
                event.r#type = EventType::from_value(*kind);
                event.set_date_object(saga_date::datehandler::parse(date));
                event.place = (*place).to_owned();
                let handle = self
                    .0
                    .with_txn("event", |db, trans| db.add_event(&mut event, trans, true))
                    .unwrap();
                let mut reference = EventRef::new();
                reference.r#ref = Some(handle);
                reference
            })
            .collect()
    }

    fn person(&mut self, surname: &str, events: &[(i32, &str, &str)]) -> Handle {
        let mut person = Person::new();
        let mut name = Name::new();
        let mut last = Surname::new();
        last.set_surname(surname);
        name.surname_list = vec![last];
        person.primary_name = name;
        person.event_ref_list = self.events(events);
        self.0
            .with_txn("person", |db, trans| {
                db.add_person(&mut person, trans, true)
            })
            .unwrap()
    }

    fn family(&mut self, parents: [&str; 2], children: &[&str], events: &[(i32, &str, &str)]) {
        let mut family = Family::new();
        let some = |h: &str| (!h.is_empty()).then(|| h.to_owned());
        family.set_father_handle(some(parents[0]));
        family.set_mother_handle(some(parents[1]));
        family.event_ref_list = self.events(events);
        for child in children {
            let mut reference = ChildRef::new();
            reference.r#ref = Some((*child).to_owned());
            family.add_child_ref(reference);
        }
        self.0
            .with_txn("family", |db, trans| {
                let handle = db.add_family(&mut family, trans, true)?;
                for (who, child) in parents
                    .iter()
                    .filter(|p| !p.is_empty())
                    .map(|p| (p, false))
                    .chain(children.iter().map(|c| (c, true)))
                {
                    let mut person = db.get_person_from_handle(who)?;
                    if child {
                        person.add_parent_family_handle(handle.clone());
                    } else {
                        person.add_family_handle(handle.clone());
                    }
                    db.commit_person(&mut person, trans, None);
                }
                Ok::<_, saga_db::DbError>(())
            })
            .unwrap();
    }
}

fn stops<'a>(all: &'a Migrations, branch: &Branch) -> Vec<(&'a str, i64)> {
    branch
        .stops
        .iter()
        .map(|s| (all.spots[s.spot].name.as_str(), s.from))
        .collect()
}

/// The line goes from Quimper to Lorient with its second generation, although the first dies later in Quimper; a marriage in the bride's village is a visit; a farm counts as its commune; the department and what has no date are left out.
#[test]
fn a_branch_follows_its_line_from_place_to_place() {
    let mut t = Tree(DbGeneric::new());
    let finistere = t.place(
        "Finistère",
        PlaceType::DEPARTMENT,
        Some(("48.2", "-4.0")),
        "",
    );
    let quimper = t.place(
        "Quimper",
        PlaceType::MUNICIPALITY,
        Some(("48.0", "-4.1")),
        &finistere,
    );
    let farm = t.place("Kerfeunteun", PlaceType::FARM, None, &quimper);
    let mill = t.place(
        "Le Moulin",
        PlaceType::HAMLET,
        Some(("48.06", "-4.12")),
        &quimper,
    );
    let vannes = t.place(
        "Vannes",
        PlaceType::MUNICIPALITY,
        Some(("47.66", "-2.76")),
        "",
    );
    let lorient = t.place(
        "Lorient",
        PlaceType::MUNICIPALITY,
        Some(("47.75", "-3.37")),
        "",
    );
    let nantes = t.place("Nantes", PlaceType::CITY, Some(("47.22", "-1.55")), "");

    let great = t.person(
        "Kerléo",
        &[
            (EventType::BIRTH, "1800", &farm),
            (EventType::DEATH, "1870", &quimper),
        ],
    );
    let bride = t.person("Le Goff", &[(EventType::BIRTH, "1805", &vannes)]);
    let elder = t.person("Kerléo", &[(EventType::BIRTH, "1827", &mill)]);
    let grandfather = t.person(
        "Kerléo",
        &[
            (EventType::BIRTH, "1830", &lorient),
            (EventType::OCCUPATION, "", &nantes),
            (EventType::DEATH, "1890", &finistere),
            (EventType::BURIAL, "1890", &nantes),
        ],
    );
    let father = t.person("Kerléo", &[(EventType::BIRTH, "1860", &lorient)]);
    let me = t.person("Kerléo", &[(EventType::BIRTH, "1900", &nantes)]);
    t.family(
        [&great, &bride],
        &[&elder, &grandfather],
        &[(EventType::MARRIAGE, "1825", &vannes)],
    );
    t.family([&grandfather, ""], &[&father], &[]);
    t.family([&father, ""], &[&me], &[]);

    let all = collect(&t.0, &me);
    assert_eq!(all.branches.len(), 1);
    let branch = &all.branches[0];
    assert_eq!(branch.root, grandfather);
    assert_eq!(branch.surname, "Kerléo");
    assert_eq!(
        stops(&all, branch),
        [("Quimper", 1800), ("Lorient", 1830), ("Nantes", 1900)]
    );
    assert_eq!(branch.at(1799), None);
    assert_eq!(branch.at(1829), Some(0));
    assert_eq!(branch.at(1830), Some(1));
    assert_eq!(branch.at(2000), Some(2));
    // Every ancestor's events, the father's and the person's, the bride's birth and the marriage once; not the elder's, a brother.
    assert_eq!(branch.events.len(), 8);
    assert_eq!(branch.left_out.len(), 2);
    assert_eq!(all.years(), Some((1800, 1900)));
}

/// One branch per grandparent, the father's first; a parent without known parents is a branch, and so is a person alone.
#[test]
fn one_branch_per_grandparent() {
    let mut t = Tree(DbGeneric::new());
    let [paternal, maternal] = ["Morel", "Vasseur"].map(|n| t.person(n, &[]));
    let father = t.person("Morel", &[]);
    let mother = t.person("Delattre", &[]);
    let me = t.person("Morel", &[]);
    t.family([&paternal, &maternal], &[&father], &[]);
    t.family([&father, &mother], &[&me], &[]);
    let roots = |db: &DbGeneric, who: &str| -> Vec<Handle> {
        collect(db, who)
            .branches
            .into_iter()
            .map(|b| b.root)
            .collect()
    };
    assert_eq!(
        roots(&t.0, &me),
        [paternal.clone(), maternal, mother.clone()]
    );
    assert_eq!(roots(&t.0, &paternal), [paternal]);
    assert_eq!(collect(&t.0, &me).years(), None);
    assert!(roots(&t.0, "nobody").is_empty());
}

/// The moves of the ancestors who are not on the line of the fathers are kept: the mother's mother comes from Bruges, although the father's line never left Laon.
#[test]
fn the_other_lines_keep_their_moves() {
    let mut t = Tree(DbGeneric::new());
    let city = PlaceType::CITY;
    let laon = t.place("Laon", city, Some(("49.56", "3.62")), "");
    let lille = t.place("Lille", city, Some(("50.63", "3.06")), "");
    let bruges = t.place("Bruges", city, Some(("51.21", "3.22")), "");

    let grandfather = t.person("Vasseur", &[(EventType::BIRTH, "1840", &laon)]);
    let from_bruges = t.person("Claes", &[(EventType::BIRTH, "1842", &bruges)]);
    let father = t.person("Vasseur", &[(EventType::BIRTH, "1868", &laon)]);
    // Nothing is known of when and where the mother lived: her own mother joins the next descendant.
    let mother = t.person("Petit", &[]);
    let root = t.person("Vasseur", &[(EventType::BIRTH, "1895", &laon)]);
    let child = t.person("Vasseur", &[(EventType::BIRTH, "1925", &laon)]);
    let me = t.person("Vasseur", &[]);
    t.family([&grandfather, ""], &[&father], &[]);
    t.family(
        ["", &from_bruges],
        &[&mother],
        &[(EventType::RESIDENCE, "1870", &lille)],
    );
    t.family([&father, &mother], &[&root], &[]);
    t.family([&root, ""], &[&child], &[]);
    t.family([&child, ""], &[&me], &[]);

    let all = collect(&t.0, &me);
    let branch = &all.branches[0];
    assert_eq!(stops(&all, branch), [("Laon", 1840)]);
    let moves: Vec<_> = branch
        .moves
        .iter()
        .map(|m| {
            let name = |s: usize| all.spots[s].name.as_str();
            (name(m.from.spot), m.from.from, name(m.to.spot), m.to.from)
        })
        .collect();
    assert_eq!(
        moves,
        [
            ("Bruges", 1842, "Lille", 1870),
            ("Lille", 1870, "Laon", 1895)
        ]
    );
}

/// The branches of the father and of the mother come down to the person: they meet where the parents lived together.
#[test]
fn the_branches_meet_at_the_person() {
    let mut t = Tree(DbGeneric::new());
    let city = PlaceType::CITY;
    let amiens = t.place("Amiens", city, Some(("49.89", "2.30")), "");
    let rennes = t.place("Rennes", city, Some(("48.11", "-1.68")), "");
    let tours = t.place("Tours", city, Some(("47.39", "0.69")), "");
    let dijon = t.place("Dijon", city, Some(("47.32", "5.04")), "");

    let paternal = t.person("Morel", &[(EventType::BIRTH, "1900", &amiens)]);
    let maternal = t.person("Kerléo", &[(EventType::BIRTH, "1902", &rennes)]);
    let father = t.person("Morel", &[(EventType::BIRTH, "1930", &amiens)]);
    let mother = t.person("Kerléo", &[(EventType::BIRTH, "1932", &rennes)]);
    let elder = t.person("Morel", &[(EventType::BIRTH, "1955", &tours)]);
    let me = t.person("Morel", &[(EventType::BIRTH, "1960", &dijon)]);
    t.family([&paternal, ""], &[&father], &[]);
    t.family(["", &maternal], &[&mother], &[]);
    // The marriage alone does not take the father's branch through Rennes.
    t.family(
        [&father, &mother],
        &[&elder, &me],
        &[(EventType::MARRIAGE, "1954", &rennes)],
    );

    let all = collect(&t.0, &me);
    let journeys: Vec<_> = all.branches.iter().map(|b| stops(&all, b)).collect();
    assert_eq!(
        journeys,
        [
            [("Amiens", 1900), ("Tours", 1955), ("Dijon", 1960)],
            [("Rennes", 1902), ("Tours", 1955), ("Dijon", 1960)],
        ]
    );
    assert_eq!(all.years(), Some((1900, 1960)));
}
