//! "Link the browser", a Saga addition (`port/notes.md`, M9): the people that the browser extension sends, over `saga_net::browser` and `saga_usecases::received`. `crate::tools::view::browser_screen` draws the screen.
//!
//! The door is open from the start only when a browser has a key, and otherwise once the user opens the screen. It answers the extension on threads of its own, from a copy of the tree in memory: the window does not wait. The people sent wait in a queue, and are shown one at a time.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use saga_calc::tool::comparetrees::{Category, Field, Link, Offer, Row, RowId};
use saga_model::baseobj::Handle;
use saga_model::person::{Gender, Person};
use saga_net::browser::{Browser, Call};
use saga_net::secret_file;
use saga_usecases::comparetrees::{Added, of_name};
use saga_usecases::received::{
    Does, Known, Plan, Received, Relative, Ticks, Whom, cannot_be, images_there,
};
use serde_json::{Value, json};

use crate::failure::Failure;
use crate::i18n::tr;
use crate::session::Tree;
use crate::tools::compare::{field_label, relation_of, years_label};

/// The tree open in the window, for the threads of the door: its file and its title.
pub(crate) type OpenTree = Arc<Mutex<Option<(PathBuf, String)>>>;

pub(crate) enum Event {
    Person(Vec<u8>),
    /// The browsers or the code changed.
    Browsers,
}

/// The person shown, and what is ticked of them.
pub struct ReceivedModel {
    pub received: Received,
    pub plan: Plan,
    pub ticks: Ticks,
    /// The person of the tree the user may enrich, kept while "Create" is chosen.
    pub offered: Option<Known>,
    pub(crate) whom: Whom,
    /// Whom the user says the relatives are.
    relatives: HashMap<Handle, Whom>,
    pub(crate) stale: bool,
}

/// What was added last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub added: Added,
    pub person: Handle,
    pub name: String,
    pub created: bool,
}

// ---- What is kept ------------------------------------------------------

/// The browsers that have a key, in the user's data; only the user may read the file.
pub(crate) fn store() -> PathBuf {
    Path::new(&saga_calc::config::user_dirs().user_data).join("browsers.json")
}

pub(crate) fn load(path: &Path) -> Vec<Browser> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                log::error!("{}: {error}", path.display());
            }
            return Vec::new();
        }
    };
    // A browser forgotten by a damaged file is linked again with a code.
    serde_json::from_str(&text).unwrap_or_else(|error| {
        log::error!("{}: {error}", path.display());
        Vec::new()
    })
}

pub(crate) fn save(path: &Path, browsers: &[Browser]) {
    let written = serde_json::to_string(browsers)
        .map_err(std::io::Error::other)
        .and_then(|text| secret_file::write(path, &text));
    if let Err(error) = written {
        log::error!("{}: {error}", path.display());
    }
}

// ---- The answers to the extension --------------------------------------

/// What a person sent would bring, for the extension's window.
fn look(path: &Path, bytes: Vec<u8>) -> Result<Value, Failure> {
    let received =
        Received::read(bytes.clone()).map_err(|e| Failure(crate::tools::compare::failure(&e)))?;
    let db = saga_usecases::tree::snapshot(path).map_err(|e| Failure(e.message()))?;
    let plan = received.plan(&db, &Whom::Guess);
    let ticks = plan.ticks(true);
    let mut more: Vec<String> = Vec::new();
    let facts = plan.facts.iter().filter(|r| is_ticked(&ticks, r));
    let relatives = plan
        .family
        .iter()
        .filter(|r| matches!(r.does, Does::Create(_) | Does::Link(_)));
    // The files of the images did not come: only their number is told.
    for row in facts.chain(relatives.map(|r| &r.row)) {
        let label = field_label(&row.field);
        if row.category != Category::Media && !more.contains(&label) {
            more.push(label);
        }
    }
    Ok(match &plan.known {
        Some(known) => json!({
            "known": if known.sure { "yes" } else { "maybe" },
            "name": known.name,
            "years": years_label(known.years),
            "more": more,
            "images": images_there(bytes, &db, &known.person),
        }),
        None => json!({
            "known": "no",
            "relation": plan.relation.as_ref().map(|(link, name)| {
                let person = received.theirs.db.get_from_handle::<Person>(&received.person);
                let gender = person.map_or(Person::UNKNOWN, |p| p.gender);
                relation_of(*link, gender, name)
            }),
        }),
    })
}

pub(crate) fn answer(tree: &OpenTree, events: &Mutex<Sender<Event>>, call: Call) -> Option<Value> {
    let (path, title) = tree.lock().unwrap_or_else(|e| e.into_inner()).clone()?;
    let mut answer = match call {
        Call::State => json!({}),
        Call::Look(bytes) => look(&path, bytes).unwrap_or_else(|Failure(error)| {
            log::error!("the browser's person: {error}");
            json!({ "known": "unknown" })
        }),
        Call::Receive(bytes) => {
            let events = events.lock().unwrap_or_else(|e| e.into_inner());
            // The window that listened is closing.
            events.send(Event::Person(bytes)).ok()?;
            json!({ "received": true })
        }
    };
    answer["tree"] = title.into();
    Some(answer)
}

// ---- The person shown --------------------------------------------------

pub(crate) fn is_ticked(ticks: &Ticks, row: &Row) -> bool {
    matches!(&row.offer, Offer::Take(id) if ticks.rows.contains(id))
}

fn flip<T: std::hash::Hash + Eq>(set: &mut std::collections::HashSet<T>, one: T) {
    if !set.remove(&one) {
        set.insert(one);
    }
}

impl ReceivedModel {
    pub fn new(received: Received, tree: &Tree) -> Self {
        let plan = received.plan(&tree.db, &Whom::Guess);
        ReceivedModel {
            ticks: plan.ticks(received.with_family),
            offered: plan.known.clone(),
            whom: Whom::Guess,
            relatives: HashMap::new(),
            stale: false,
            received,
            plan,
        }
    }

    /// The user says who the person is.
    pub(crate) fn compared(&mut self, tree: &Tree, whom: Whom) {
        let known = self.plan.known.as_ref();
        let same = match &whom {
            Whom::Mine(person) => known.is_some_and(|k| k.person == *person),
            Whom::New => known.is_none(),
            Whom::Guess => self.whom == Whom::Guess,
        };
        if !same {
            self.relatives.clear();
        }
        // Someone chosen may have been deleted since.
        self.relatives.retain(|_, whom| match whom {
            Whom::Mine(person) => tree.db.get_person_from_handle(person).is_ok(),
            _ => true,
        });
        let plan = self.received.plan_with(&tree.db, &whom, &self.relatives);
        let mut ticks = plan.ticks(self.received.with_family);
        if same {
            // The tree changed: what the user ticked and unticked stays so, if it is still offered.
            let before = self.plan.ticks(true);
            ticks
                .rows
                .retain(|id| self.ticks.rows.contains(id) || !before.rows.contains(id));
            ticks
                .people
                .retain(|h| self.ticks.people.contains(h) || !before.people.contains(h));
        }
        if plan.known.is_some() {
            self.offered = plan.known.clone();
        }
        (self.plan, self.ticks, self.whom, self.stale) = (plan, ticks, whom, false);
    }

    /// The user says who a relative is; what Saga then offers for them is ticked.
    pub(crate) fn relative_is(&mut self, tree: &Tree, theirs: Handle, whom: Whom) {
        self.relatives.insert(theirs.clone(), whom);
        // Who the relatives are must not change who the person is.
        let person = match &self.plan.known {
            Some(known) => Whom::Mine(known.person.clone()),
            None => Whom::New,
        };
        self.compared(tree, person);
        let relative = self.plan.family.iter().find(|r| r.theirs == theirs);
        match relative.map(|r| &r.does) {
            Some(Does::Link(id)) => {
                self.ticks.rows.insert(id.clone());
            }
            Some(Does::Create(person)) => {
                self.ticks.people.insert(person.clone());
            }
            _ => {}
        }
    }

    /// The people of the tree who cannot be this relative: those with whom the tree would go round in a circle, and those who have another place in the family.
    pub(crate) fn excluded(&self, tree: &Tree, relative: &Relative) -> HashSet<Handle> {
        let mut out = match (&self.plan.known, &relative.row.field) {
            (Some(known), Field::Relative(link, _)) => cannot_be(&tree.db, &known.person, *link),
            _ => HashSet::new(),
        };
        let others = self
            .plan
            .family
            .iter()
            .filter(|r| r.theirs != relative.theirs);
        out.extend(
            others
                .filter(|r| matches!(r.does, Does::Linked | Does::Link(_) | Does::LinkNew))
                .filter_map(|r| r.mine.clone()),
        );
        out
    }

    pub fn toggle_row(&mut self, id: RowId) {
        flip(&mut self.ticks.rows, id);
    }

    pub fn toggle_person(&mut self, person: Handle) {
        flip(&mut self.ticks.people, person);
    }
}

/// What the user may say of a relative, beside the tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Say {
    /// They are the person shown.
    Same,
    /// They are to be created.
    New,
    /// They are someone else of the tree, to choose.
    Choose,
}

pub(crate) fn sayings(does: &Does) -> &'static [Say] {
    match does {
        Does::Unsure => &[Say::Same, Say::New, Say::Choose],
        Does::Create(_) => &[Say::Choose],
        Does::Link(_) | Does::LinkNew => &[Say::New, Say::Choose],
        // Their place is taken: it is changed on the sheet.
        Does::Linked | Does::Other => &[],
    }
}

/// Whether someone of this gender may be the relative.
pub(crate) fn gender_fits(relative: &Relative, gender: Gender) -> bool {
    let known = |gender| gender == Person::MALE || gender == Person::FEMALE;
    match relative.row.field {
        Field::Relative(Link::Father, _) => gender != Person::FEMALE,
        Field::Relative(Link::Mother, _) => gender != Person::MALE,
        Field::Relative(_, theirs) => !known(theirs) || !known(gender) || theirs == gender,
        _ => true,
    }
}

/// What Saga does for a relative, in words.
pub(crate) fn does_text(does: &Does, ticked: bool) -> String {
    tr(match does {
        Does::Linked => "Already linked in your tree",
        Does::Link(_) if ticked => "Link them: they are in your tree already",
        Does::LinkNew => "Link them: they are in your tree already",
        Does::Create(_) if ticked => "Create their record and link it",
        Does::Link(_) | Does::Create(_) => "Nothing: not ticked",
        Does::Other => "Nothing: someone else is there in your tree",
        Does::Unsure => "Nothing yet: someone like them is in your tree. Say who they are.",
    })
}

/// "Received from the browser, family tree of …".
pub(crate) fn origin_text(owner: &str) -> String {
    of_name(&tr("Received from the browser, family tree of %s"), owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_done_for_a_relative_follows_its_tick() {
        let create = Does::Create("h".to_owned());
        assert_ne!(does_text(&create, true), does_text(&create, false));
        assert_eq!(
            does_text(&Does::Linked, false),
            does_text(&Does::Linked, true)
        );
    }
}
