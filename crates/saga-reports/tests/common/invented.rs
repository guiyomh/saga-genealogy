//! Small invented trees, where each person's first name is also their handle and their id.

use std::rc::Rc;

use saga_date::datehandler::parse;
use saga_db::DbGeneric;
use saga_db::generic::DbError;
use saga_model::childref::ChildRef;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

/// A family: the father, the mother ("" for nobody) and the children.
pub(crate) type Couple<'a> = (&'a str, &'a str, &'a [&'a str]);

/// A tree of these families; `dates` gives the birth and the death of some.
pub(crate) fn tree(families: &[Couple], dates: &[(&str, &str, &str)]) -> Rc<DbGeneric> {
    let mut db = DbGeneric::new();
    let mut names: Vec<&str> = Vec::new();
    for (father, mother, children) in families {
        names.extend([father, mother]);
        names.extend(*children);
    }
    names.sort_unstable();
    names.dedup();
    names.retain(|name| !name.is_empty());
    let some = |name: &str| (!name.is_empty()).then(|| name.to_owned());
    let id_of = |place: usize| format!("F{place}");
    db.with_txn("", |db, trans| -> Result<(), DbError> {
        for name in names {
            let of = |is: &dyn Fn(&Couple) -> bool| {
                let all = families.iter().enumerate();
                all.filter(|(_, family)| is(family))
                    .map(|(place, _)| id_of(place))
                    .collect::<Vec<_>>()
            };
            let mut person = Person {
                handle: some(name),
                saga_id: some(name),
                gender: if families.iter().any(|family| family.1 == name) {
                    Person::FEMALE
                } else {
                    Person::MALE
                },
                primary_name: Name {
                    first_name: name.to_owned(),
                    ..Name::default()
                },
                family_list: of(&|family| family.0 == name || family.1 == name),
                parent_family_list: of(&|family| family.2.contains(&name)),
                ..Person::new()
            };
            for (_, birth, death) in dates.iter().filter(|(of, ..)| *of == name) {
                for (kind, date) in [(EventType::BIRTH, birth), (EventType::DEATH, death)] {
                    let id = format!("{name} {kind}");
                    let mut event = Event {
                        handle: some(&id),
                        saga_id: some(&id),
                        r#type: EventType::from_value(kind),
                        date: parse(date),
                        ..Event::default()
                    };
                    db.commit(&mut event, trans, None);
                    let link = EventRef {
                        r#ref: Some(id),
                        ..EventRef::default()
                    };
                    match kind {
                        EventType::BIRTH => person.set_birth_ref(Some(link)),
                        _ => person.set_death_ref(Some(link)),
                    }
                }
            }
            db.commit(&mut person, trans, None);
        }
        for (place, (father, mother, children)) in families.iter().enumerate() {
            let child = |name: &&str| ChildRef {
                r#ref: some(name),
                ..ChildRef::default()
            };
            let mut family = Family {
                handle: Some(id_of(place)),
                saga_id: Some(id_of(place)),
                father_handle: some(father),
                mother_handle: some(mother),
                child_ref_list: children.iter().map(child).collect(),
                ..Family::new()
            };
            db.commit(&mut family, trans, None);
        }
        Ok(())
    })
    .unwrap();
    Rc::new(db)
}
