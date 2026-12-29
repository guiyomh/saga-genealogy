//! What tells a person from someone of the same name: their ID, their Sosa number, their dates and places, their parents, spouses and children. As data, without GPUI; a Saga addition (`port/notes.md`, M9).

use std::collections::HashMap;
use std::rc::Rc;

use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_calc::{ReadDb, display_name};
use saga_model::baseobj::Handle;
use saga_model::datebase::get_date;
use saga_model::event::Event;
use saga_model::name::Name;
use saga_model::person::Person;
use saga_usecases::labels::{marriage_text, place_of, years};

use crate::i18n::{gramps, tr};
use crate::person::home_link::sosa_numbers;
use crate::person::sheet::model::occupations;

/// The children named; the others are counted.
const CHILDREN: usize = 12;

/// A person, as they are recognised.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    /// "Louis Moreau".
    pub name: String,
    pub saga_id: String,
    /// Their number among the ancestors of the home person.
    pub sosa: Option<u128>,
    /// "1765–1834"; empty when neither is known.
    pub years: String,
    /// The names of their parents; empty when none is known.
    pub parents: Vec<String>,
    /// What is known of them, each with its title: birth, death, occupation, parents, spouses, children.
    pub details: Vec<(String, Vec<String>)>,
}

fn name(person: &Person) -> String {
    let name = display_name::displayer()
        .display_format(person, Name::FNLN)
        .unwrap_or_default();
    if name.trim().is_empty() {
        tr("Unknown")
    } else {
        name
    }
}

/// "Louis Moreau (1765–1834)".
fn dated(db: &dyn ReadDb, person: &Person) -> String {
    match years(db, person) {
        years if years.is_empty() => name(person),
        years => format!("{} ({years})", name(person)),
    }
}

fn person_of(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<Person> {
    let handle = handle.filter(|h| !h.is_empty())?;
    db.get_person_from_handle(handle).ok()
}

/// An event with its kind, as a baptism may stand for a birth: "Birth", "1765-05-12, Rouans".
fn event_detail(db: &dyn ReadDb, event: &Event) -> (String, Vec<String>) {
    let texts = [get_date(event), place_of(db, event)];
    let text = texts
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let text = (!text.is_empty()).then_some(text);
    (event.get_type().to_string(), text.into_iter().collect())
}

impl Identity {
    /// The person `handle`, with their Sosa number, found by the caller for everyone at once.
    pub fn build(db: &dyn ReadDb, handle: &str, sosa: Option<u128>) -> Option<Self> {
        let person = db.get_person_from_handle(handle).ok()?;
        let birth = get_birth_or_fallback(db, &person, None).ok().flatten();
        let death = get_death_or_fallback(db, &person, None).ok().flatten();
        let mut details: Vec<_> = [birth, death]
            .into_iter()
            .flatten()
            .map(|found| event_detail(db, &found.event))
            .collect();
        details.push((tr("Occupation"), occupations(db, &person)));

        let parents: Vec<Person> = person
            .get_main_parents_family_handle()
            .and_then(|h| db.get_family_from_handle(h).ok())
            .map(|family| {
                [family.get_father_handle(), family.get_mother_handle()]
                    .into_iter()
                    .filter_map(|h| person_of(db, h))
                    .collect()
            })
            .unwrap_or_default();
        details.push((
            tr("Parents"),
            parents.iter().map(|p| dated(db, p)).collect(),
        ));

        let (mut spouses, mut children) = (Vec::new(), Vec::new());
        let families = person.get_family_handle_list().iter();
        for family in families.filter_map(|h| db.get_family_from_handle(h).ok()) {
            let spouse = if family.get_father_handle().map(String::as_str) == Some(handle) {
                family.get_mother_handle()
            } else {
                family.get_father_handle()
            };
            if let Some(spouse) = person_of(db, spouse) {
                let marriage = marriage_text(db, &family);
                spouses.push(match marriage.is_empty() {
                    true => dated(db, &spouse),
                    false => format!("{} · {marriage}", dated(db, &spouse)),
                });
            }
            let refs = family.get_child_ref_list().iter();
            children.extend(refs.filter_map(|child| person_of(db, child.r#ref.as_ref())));
        }
        details.push((tr("Spouses"), spouses));
        let more = children.len().saturating_sub(CHILDREN);
        let mut named: Vec<String> = children
            .iter()
            .take(CHILDREN)
            .map(|child| dated(db, child))
            .collect();
        if more > 0 {
            named.push(tr("and %d more").replace("%d", &more.to_string()));
        }
        details.push((gramps("Children"), named));
        details.retain(|(_, lines)| !lines.is_empty());

        Some(Identity {
            name: name(&person),
            saga_id: person.saga_id.clone().unwrap_or_default(),
            sosa,
            years: years(db, &person),
            parents: parents.iter().map(name).collect(),
            details,
        })
    }

    /// "I0044 · Sosa 84 · 1765–1834".
    pub fn summary(&self) -> String {
        let sosa = self.sosa.map(|number| format!("Sosa {number}"));
        [
            self.saga_id.clone(),
            sosa.unwrap_or_default(),
            self.years.clone(),
        ]
        .into_iter()
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
    }

    /// "Parents: Pierre Moreau, Marie Dupont", or that they are not known.
    pub fn parents_text(&self) -> String {
        if self.parents.is_empty() {
            tr("Parents unknown")
        } else {
            tr("Parents: %s").replace("%s", &self.parents.join(", "))
        }
    }
}

/// The people already looked at, so that a screen drawn again does not read them again.
#[derive(Default)]
pub struct Identities {
    /// The home person whose ancestors are in `sosa`.
    home: Option<Handle>,
    sosa: HashMap<Handle, u128>,
    people: HashMap<Handle, Rc<Identity>>,
}

impl Identities {
    /// The tree changed.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The person `handle`; `None` when the tree does not have them.
    pub fn get(&mut self, db: &dyn ReadDb, handle: &str) -> Option<Rc<Identity>> {
        let home = db.get_default_handle().filter(|h| !h.is_empty());
        if home != self.home {
            self.clear();
            let person = person_of(db, home.as_ref());
            self.sosa = person.map_or_else(HashMap::new, |home| sosa_numbers(db, &home));
            self.home = home;
        }
        if let Some(known) = self.people.get(handle) {
            return Some(Rc::clone(known));
        }
        let sosa = self.sosa.get(handle).copied();
        let read = Rc::new(Identity::build(db, handle, sosa)?);
        self.people.insert(handle.to_owned(), Rc::clone(&read));
        Some(read)
    }
}
