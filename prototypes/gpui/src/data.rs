//! Read-only view data for the prototype, taken from a `.saga` tree through `saga-db`. No UI code here.

use std::collections::HashMap;
use std::path::Path;

use saga_db::DbGeneric;
use saga_model::datebase::DateBase;
use saga_model::eventbase::EventBase;
use saga_model::person::Person;
use saga_model::placebase::PlaceBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::refbase::RefBase;
use saga_model::surnamebase::SurnameBase;

/// One line of the person list.
#[derive(Clone)]
pub struct Row {
    pub handle: String,
    pub gramps_id: String,
    pub surname: String,
    pub given: String,
    pub gender: i64,
    pub lifespan: String,
    /// Lower-case "surname given id", for the search.
    pub key: String,
}

/// The whole list, sorted by surname then given name.
pub struct Index {
    pub rows: Vec<Row>,
    pub by_handle: HashMap<String, usize>,
}

pub fn open(path: &Path) -> Result<DbGeneric, String> {
    DbGeneric::load(path, true).map_err(|e| format!("{e:?}"))
}

fn year(
    db: &DbGeneric,
    years: &HashMap<String, i64>,
    eref: Option<&saga_model::eventref::EventRef>,
) -> String {
    let _ = db;
    eref.and_then(|r| r.get_reference_handle())
        .and_then(|h| years.get(h))
        .filter(|y| **y != 0)
        .map(|y| y.to_string())
        .unwrap_or_default()
}

/// Read every person once and build the sorted list. Event years come from one pass over the events.
pub fn build_index(db: &DbGeneric, lazy: bool) -> Index {
    let t = std::time::Instant::now();
    let mut years = HashMap::new();
    for event in db.iter_events().flatten().filter(|_| !lazy) {
        if let Some(h) = saga_model::tableobj::TableObject::get_handle(&event) {
            years.insert(h.clone(), event.get_date_object().get_year());
        }
    }
    let mut rows: Vec<Row> = db
        .iter_people()
        .flatten()
        .map(|p| {
            let name = p.get_primary_name();
            let surname = name.get_surname();
            let given = name.get_first_name().to_owned();
            let gramps_id = p.get_gramps_id().cloned().unwrap_or_default();
            let b = year(db, &years, p.get_birth_ref());
            let d = year(db, &years, p.get_death_ref());
            let lifespan = if b.is_empty() && d.is_empty() {
                String::new()
            } else {
                format!("{b} – {d}")
            };
            let key = format!("{surname} {given} {gramps_id}").to_lowercase();
            Row {
                handle: saga_model::tableobj::TableObject::get_handle(&p)
                    .cloned()
                    .unwrap_or_default(),
                gramps_id,
                surname,
                given,
                gender: p.get_gender(),
                lifespan,
                key,
            }
        })
        .collect();
    eprintln!(
        "[trace] events pass + people pass {:?} (lazy: {lazy})",
        t.elapsed()
    );
    rows.sort_by(|a, b| {
        a.surname
            .cmp(&b.surname)
            .then_with(|| a.given.cmp(&b.given))
    });
    let by_handle = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.handle.clone(), i))
        .collect();
    Index { rows, by_handle }
}

/// A person as the sheet shows them.
pub struct Sheet {
    pub handle: String,
    pub gramps_id: String,
    pub surname: String,
    pub given: String,
    pub gender: i64,
    pub events: Vec<EventLine>,
    pub father: Option<Link>,
    pub mother: Option<Link>,
    pub siblings: Vec<Link>,
    pub unions: Vec<Union>,
}

pub struct EventLine {
    pub kind: String,
    pub date: String,
    pub place: String,
    pub description: String,
}

#[derive(Clone)]
pub struct Link {
    pub handle: String,
    pub name: String,
    pub gender: i64,
    pub lifespan: String,
}

pub struct Union {
    pub spouse: Option<Link>,
    pub kind: String,
    pub children: Vec<Link>,
}

pub fn display_name(p: &Person) -> String {
    let name = p.get_primary_name();
    format!("{} {}", name.get_first_name(), name.get_surname())
        .trim()
        .to_owned()
}

/// "birth – death" years, read on demand.
pub fn lifespan(db: &DbGeneric, handle: &str) -> String {
    link(db, handle).map(|l| l.lifespan).unwrap_or_default()
}

fn event_year(db: &DbGeneric, eref: Option<&saga_model::eventref::EventRef>) -> String {
    eref.and_then(|r| r.get_reference_handle())
        .and_then(|h| db.get_event_from_handle(h).ok())
        .map(|e| e.get_date_object().get_year())
        .filter(|y| *y != 0)
        .map(|y| y.to_string())
        .unwrap_or_default()
}

pub fn link(db: &DbGeneric, handle: &str) -> Option<Link> {
    let p = db.get_person_from_handle(handle).ok()?;
    let b = event_year(db, p.get_birth_ref());
    let d = event_year(db, p.get_death_ref());
    Some(Link {
        handle: handle.to_owned(),
        name: display_name(&p),
        gender: p.get_gender(),
        lifespan: if b.is_empty() && d.is_empty() {
            String::new()
        } else {
            format!("{b} – {d}")
        },
    })
}

fn place_name(db: &DbGeneric, handle: &str) -> String {
    if handle.is_empty() {
        return String::new();
    }
    db.get_place_from_handle(handle)
        .map(|p| p.get_name().get_value().to_owned())
        .unwrap_or_default()
}

pub fn sheet(db: &DbGeneric, handle: &str) -> Option<Sheet> {
    let p = db.get_person_from_handle(handle).ok()?;
    let name = p.get_primary_name();
    let events = p
        .get_event_ref_list()
        .iter()
        .filter_map(|r| r.get_reference_handle())
        .filter_map(|h| db.get_event_from_handle(h).ok())
        .map(|e| EventLine {
            kind: e.get_type().to_string(),
            date: saga_date::datehandler::display(e.get_date_object()),
            place: place_name(db, e.get_place_handle()),
            description: e.get_description().to_owned(),
        })
        .collect();
    let (mut father, mut mother, mut siblings) = (None, None, Vec::new());
    if let Some(fh) = p.get_main_parents_family_handle() {
        if let Ok(f) = db.get_family_from_handle(&fh) {
            father = f.get_father_handle().and_then(|h| link(db, h));
            mother = f.get_mother_handle().and_then(|h| link(db, h));
            siblings = f
                .get_child_ref_list()
                .iter()
                .filter_map(|c| c.get_reference_handle())
                .filter(|h| h.as_str() != handle)
                .filter_map(|h| link(db, h))
                .collect();
        }
    }
    let unions = p
        .get_family_handle_list()
        .iter()
        .filter_map(|fh| db.get_family_from_handle(fh).ok())
        .map(|f| {
            let spouse = [f.get_father_handle(), f.get_mother_handle()]
                .into_iter()
                .flatten()
                .find(|h| h.as_str() != handle)
                .and_then(|h| link(db, h));
            Union {
                spouse,
                kind: f.get_relationship().to_string(),
                children: f
                    .get_child_ref_list()
                    .iter()
                    .filter_map(|c| c.get_reference_handle())
                    .filter_map(|h| link(db, h))
                    .collect(),
            }
        })
        .collect();
    Some(Sheet {
        handle: handle.to_owned(),
        gramps_id: p.get_gramps_id().cloned().unwrap_or_default(),
        surname: name.get_surname(),
        given: name.get_first_name().to_owned(),
        gender: p.get_gender(),
        events,
        father,
        mother,
        siblings,
        unions,
    })
}

/// Ancestors in Sosa order: slot 1 is the person, 2n the father of n, 2n + 1 the mother. `generations` counts the person.
pub fn pedigree(db: &DbGeneric, handle: &str, generations: u32) -> Vec<Option<Link>> {
    let size = 1usize << generations;
    let mut slots: Vec<Option<Link>> = vec![None; size];
    slots[1] = link(db, handle);
    for n in 1..size / 2 {
        let Some(child) = slots[n].as_ref().map(|l| l.handle.clone()) else {
            continue;
        };
        let Ok(p) = db.get_person_from_handle(&child) else {
            continue;
        };
        let Some(fh) = p.get_main_parents_family_handle() else {
            continue;
        };
        let Ok(f) = db.get_family_from_handle(&fh) else {
            continue;
        };
        slots[2 * n] = f.get_father_handle().and_then(|h| link(db, h));
        slots[2 * n + 1] = f.get_mother_handle().and_then(|h| link(db, h));
    }
    slots
}
