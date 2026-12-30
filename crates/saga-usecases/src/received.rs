//! A person that the browser extension sends straight from a page of Geneanet, a Saga addition (`port/notes.md`, M9): who they are in the user's tree, what the page says more of them, and adding what the user keeps.
//!
//! The extension sends the file it would save for that one person (`saga_calc::tool::geneanet`), read as the tree of someone else: [`crate::comparetrees`] compares it and writes what is chosen. Here the comparison is about one person, whom the user may say is someone of their tree, or nobody.

use std::collections::{HashMap, HashSet};

use saga_calc::tool::comparetrees::{
    Answers, Category, Comparison, Likeness, Link, Offer, Part, Row, RowId, Side, family_of,
};
use saga_calc::tool::geneanet::years;
use saga_db::generic::DbGeneric;
use saga_db::user::NoUser;
use saga_model::baseobj::Handle;
use saga_model::family::Family;
use saga_model::person::Person;

use crate::comparetrees::geneanet_tree::{of_recording, recording};
use crate::comparetrees::{Added, Choice, OtherTree, add_and_tell};
use crate::edit::SaveError;
use crate::exchange::ImportFailure;

/// The person sent, who is the first of the recording (`tree_of`).
const FIRST: &str = "I0001";

/// A person sent by the extension, with the relatives and the images the page shows.
pub struct Received {
    pub theirs: OtherTree,
    /// The person, in `theirs`.
    pub person: Handle,
    /// The tree of Geneanet they come from.
    pub owner: String,
    /// The user asked for the relatives too.
    pub with_family: bool,
}

/// Who the person sent, or one of their relatives, is in the user's tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Whom {
    /// The one Saga finds, or nobody.
    #[default]
    Guess,
    /// This one, by the user's choice.
    Mine(Handle),
    /// Nobody: a person to create.
    New,
}

/// The person of the user's tree to enrich.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    pub person: Handle,
    pub name: String,
    pub years: (i64, i64),
    pub alike: Vec<Likeness>,
    /// Saga has no doubt, or the user chose them.
    pub sure: bool,
}

/// What Saga does for a relative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Does {
    /// Nothing: the user's tree has this link.
    Linked,
    /// Link two people of the user's tree, if ticked.
    Link(RowId),
    /// The relative is in the user's tree: the link comes with the person created.
    LinkNew,
    /// Create the relative and link them, if ticked.
    Create(Handle),
    /// Nothing: the user's tree has someone else there.
    Other,
    /// Nothing: Saga is not sure that they are someone of the user's tree.
    Unsure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relative {
    /// The relative, in the tree sent.
    pub theirs: Handle,
    /// Someone of the user's tree: who they are, who they may be, or who has their place.
    pub mine: Option<Handle>,
    pub row: Row,
    pub does: Does,
}

/// What the page says of the person, beside the user's tree.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    /// The person to enrich; `None` when they are to be created.
    pub known: Option<Known>,
    /// The name, as the user would write it.
    pub name: String,
    /// Whom in the user's tree a person to create is a relative of.
    pub relation: Option<(Link, String)>,
    pub facts: Vec<Row>,
    pub family: Vec<Relative>,
    person: Handle,
    comparison: Comparison,
}

/// What the user ticked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ticks {
    pub rows: HashSet<RowId>,
    /// The relatives to create.
    pub people: HashSet<Handle>,
}

/// How many images the page shows, by what the extension sent of them, does the user's person have already.
pub fn images_there(bytes: Vec<u8>, mine: &DbGeneric, person: &Handle) -> usize {
    recording(bytes).map_or(0, |r| {
        saga_calc::tool::geneanet::images_there(mine, &r, person)
    })
}

impl Received {
    /// Read what the extension sent.
    pub fn read(bytes: Vec<u8>) -> Result<Self, ImportFailure> {
        let recording = recording(bytes)?;
        let theirs = of_recording(&recording, Box::new(NoUser))?;
        let person = theirs.db.get_from_saga_id::<Person>(FIRST).ok().flatten();
        let person = person.and_then(|p| p.handle).ok_or_else(|| {
            ImportFailure::Failed(vec![crate::exchange::Message::error(
                crate::i18n::tr("The extension sent nobody"),
                String::new(),
            )])
        })?;
        Ok(Received {
            person,
            owner: theirs.author(),
            with_family: recording.with_family(),
            theirs,
        })
    }

    /// Compare the person with the user's tree.
    pub fn plan(&self, mine: &DbGeneric, whom: &Whom) -> Plan {
        self.plan_with(mine, whom, &HashMap::new())
    }

    /// The same, with whom the user says the relatives are.
    pub fn plan_with(
        &self,
        mine: &DbGeneric,
        whom: &Whom,
        relatives: &HashMap<Handle, Whom>,
    ) -> Plan {
        let answers = |same: Option<&Handle>, new: bool| Answers {
            same: same
                .map(|h| (self.person.clone(), h.clone()))
                .into_iter()
                .chain(relatives.iter().filter_map(|(theirs, whom)| match whom {
                    Whom::Mine(mine) => Some((theirs.clone(), mine.clone())),
                    _ => None,
                }))
                .collect(),
            new: new
                .then(|| self.person.clone())
                .into_iter()
                .chain(
                    relatives
                        .iter()
                        .filter(|(_, whom)| **whom == Whom::New)
                        .map(|(theirs, _)| theirs.clone()),
                )
                .collect(),
            about: vec![self.person.clone()],
            ..Answers::default()
        };
        let compare = |answers: &Answers| self.theirs.compare(mine, answers);
        let (comparison, sure) = match whom {
            Whom::New => (compare(&answers(None, true)), true),
            Whom::Mine(handle) => (compare(&answers(Some(handle), false)), true),
            Whom::Guess => {
                let found = compare(&answers(None, false));
                let doubt = found.doubts.iter().find(|d| d.theirs == self.person);
                match doubt.map(|d| d.mine.clone()) {
                    // As if they were the same, for the user to judge.
                    Some(mine) => (compare(&answers(Some(&mine), false)), false),
                    None => (found, true),
                }
            }
        };
        self.of_comparison(mine, comparison, sure)
    }

    fn of_comparison(&self, mine: &DbGeneric, comparison: Comparison, sure: bool) -> Plan {
        let sent = Sent {
            theirs: &self.theirs,
            person: &self.person,
        };
        let read = sent.read(mine, &comparison, sure);
        Plan {
            known: read.known,
            name: read.name,
            relation: read.relation,
            facts: read.facts,
            family: read.family,
            person: self.person.clone(),
            comparison,
        }
    }
}

/// A person of a tree sent, for reading what a comparison says of them.
pub(crate) struct Sent<'a> {
    pub theirs: &'a OtherTree,
    pub person: &'a Handle,
}

/// What a comparison says of one person.
pub(crate) struct Read {
    pub known: Option<Known>,
    pub name: String,
    pub relation: Option<(Link, String)>,
    pub facts: Vec<Row>,
    pub family: Vec<Relative>,
}

impl Sent<'_> {
    /// `sure`: nobody has to check that the person is the one of the user's tree.
    pub(crate) fn read(&self, mine: &DbGeneric, comparison: &Comparison, sure: bool) -> Read {
        let all = || comparison.common.iter().chain(&comparison.absent);
        let side = all().find(|s| s.theirs == *self.person);
        let (relatives, mut facts): (Vec<Row>, Vec<Row>) = side
            .iter()
            .flat_map(|s| s.rows.iter().cloned())
            .partition(|row| row.category.is_family());
        // A marriage is said once in a comparison, perhaps with the spouse.
        let events = self.couple_events();
        let others = comparison
            .common
            .iter()
            .filter(|s| s.theirs != *self.person);
        facts.extend(
            others
                .flat_map(|s| &s.rows)
                .filter(|row| matches!(&row.offer, Offer::Take((h, _)) if events.contains(h)))
                .cloned(),
        );
        let created = !comparison.pairs.contains_key(self.person);
        let family = relatives
            .into_iter()
            .map(|row| Relative {
                theirs: row
                    .relative
                    .as_ref()
                    .map(|r| r.theirs.clone())
                    .unwrap_or_default(),
                mine: row.relative.as_ref().and_then(|r| r.mine.clone()),
                does: match &row.offer {
                    Offer::Take(id) => Does::Link(id.clone()),
                    Offer::Person(handle) => Does::Create(handle.clone()),
                    Offer::Linked if created && self.has_other_parent(mine, comparison, &row) => {
                        Does::Other
                    }
                    Offer::Linked => Does::LinkNew,
                    Offer::Same | Offer::NoFile => Does::Linked,
                    Offer::Taken => Does::Other,
                    Offer::ToConfirm => Does::Unsure,
                },
                row,
            })
            .collect();
        let of_side = |side: &Side| {
            let person = side.mine.clone().unwrap_or_default();
            let record = mine.get_from_handle::<Person>(&person).ok();
            Known {
                // Those of the user's record alone, to recognise it.
                years: record.map_or(side.years, |record| years(mine, &record)),
                person,
                name: side.name.clone(),
                alike: side.alike.clone(),
                sure,
            }
        };
        Read {
            known: side.filter(|s| s.mine.is_some()).map(of_side),
            name: side.map(|s| s.name.clone()).unwrap_or_default(),
            relation: side.and_then(|s| s.relation.clone()),
            facts,
            family,
        }
    }

    /// The families in which the person is a parent.
    fn families(&self) -> Vec<Family> {
        let person: Option<Person> = self.theirs.db.get_from_handle(self.person).ok();
        let handles = person.map(|p| p.family_list).unwrap_or_default();
        let read = |h: &Handle| self.theirs.db.get_from_handle(h).ok();
        handles.iter().filter_map(read).collect()
    }

    fn couple_events(&self) -> HashSet<Handle> {
        let families = self.families().into_iter();
        let refs = families.flat_map(|f| f.event_ref_list);
        refs.filter_map(|r| r.r#ref).collect()
    }

    /// Whether a child of the person to create has, in the user's tree, someone else in their place.
    fn has_other_parent(&self, mine: &DbGeneric, found: &Comparison, row: &Row) -> bool {
        use saga_calc::tool::comparetrees::Field;
        let Field::Relative(Link::Child, _) = row.field else {
            return false;
        };
        let known = |h: &Handle| found.pairs.get(h).cloned();
        self.families().iter().any(|theirs| {
            let is_father = theirs.father_handle.as_ref() == Some(self.person);
            let children = theirs
                .child_ref_list
                .iter()
                .filter_map(|r| r.r#ref.as_ref());
            children.filter_map(known).any(|child| {
                let Ok(child) = mine.get_from_handle::<Person>(&child) else {
                    return false;
                };
                if child.parent_family_list.is_empty() {
                    return false;
                }
                let family = family_of(mine, theirs, &known);
                let family = family.and_then(|h| mine.get_from_handle::<Family>(&h).ok());
                family.is_none_or(|family| {
                    let slot = if is_father {
                        family.father_handle
                    } else {
                        family.mother_handle
                    };
                    slot.is_some_and(|h| !h.is_empty())
                })
            })
        })
    }
}

impl Plan {
    /// What is ticked at first: what fills or refines the user's tree, and the relatives when the user asked for them.
    pub fn ticks(&self, with_family: bool) -> Ticks {
        let mut ticks = Ticks::default();
        for row in self.facts.iter().filter(|r| r.default) {
            if let Offer::Take(id) = &row.offer {
                ticks.rows.insert(id.clone());
            }
        }
        if with_family {
            for relative in &self.family {
                match &relative.does {
                    Does::Link(id) => {
                        ticks.rows.insert(id.clone());
                    }
                    Does::Create(handle) => {
                        ticks.people.insert(handle.clone());
                    }
                    _ => {}
                }
            }
        }
        ticks
    }

    /// What to add: a relative created comes with what the page says of them.
    fn choice(&self, ticks: &Ticks) -> Choice {
        let mut choice = Choice {
            people: ticks.people.clone(),
            rows: ticks.rows.clone(),
        };
        let absent = &self.comparison.absent;
        for side in absent.iter().filter(|s| ticks.people.contains(&s.theirs)) {
            for row in side.rows.iter().filter(|r| !r.category.is_family()) {
                if let Offer::Take(id) = &row.offer {
                    choice.rows.insert(id.clone());
                }
            }
        }
        if self.known.is_none() {
            choice.people.insert(self.person.clone());
        }
        choice
    }

    /// What the ticks add: the relatives created, with what the page says of them, the lines and the images.
    pub fn totals(&self, ticks: &Ticks) -> Added {
        let ticked = |r: &&Row| matches!(&r.offer, Offer::Take(id) if ticks.rows.contains(id));
        let absent = self.comparison.absent.iter();
        let created = absent
            .filter(|side| ticks.people.contains(&side.theirs))
            .flat_map(|side| &side.rows)
            .filter(|r| !r.category.is_family() && matches!(r.offer, Offer::Take(_)));
        let mut added = Added {
            people: ticks.people.len(),
            ..Added::default()
        };
        for row in self.facts.iter().filter(ticked).chain(created) {
            match row.category {
                Category::Media => added.images += 1,
                _ => added.facts += 1,
            }
        }
        added
    }

    /// Whether the ticks add anything: a person to create always does.
    pub fn adds(&self, ticks: &Ticks) -> bool {
        self.known.is_none() || !ticks.rows.is_empty() || !ticks.people.is_empty()
    }
}

/// The people of the user's tree who cannot be a relative of `person`: themselves, and those with whom the tree would go round in a circle, as a brother taken for the father.
pub fn cannot_be(db: &DbGeneric, person: &Handle, link: Link) -> HashSet<Handle> {
    let read = |h: &Handle| db.get_from_handle::<Person>(h).ok();
    let family = |h: &Handle| db.get_from_handle::<Family>(h).ok();
    let children = |families: Vec<Handle>| -> Vec<Handle> {
        let families = families.iter().filter_map(family);
        families
            .flat_map(|f| f.child_ref_list)
            .filter_map(|r| r.r#ref)
            .collect()
    };
    let mut out = HashSet::from([person.clone()]);
    let mut queue = vec![person.clone()];
    match link {
        Link::Spouse => return out,
        // The children of the family the parent would join, and all who descend from them.
        Link::Father | Link::Mother => {
            let main = read(person).and_then(|p| p.get_main_parents_family_handle().cloned());
            for child in children(main.into_iter().collect()) {
                if out.insert(child.clone()) {
                    queue.push(child);
                }
            }
            while let Some(one) = queue.pop() {
                let families = read(&one).map(|p| p.family_list).unwrap_or_default();
                for child in children(families) {
                    if out.insert(child.clone()) {
                        queue.push(child);
                    }
                }
            }
        }
        Link::Child | Link::Sibling => {
            while let Some(one) = queue.pop() {
                let families = read(&one).map(|p| p.parent_family_list).unwrap_or_default();
                for family in families.iter().filter_map(family) {
                    let parents = [family.father_handle, family.mother_handle];
                    for parent in parents.into_iter().flatten().filter(|h| !h.is_empty()) {
                        if out.insert(parent.clone()) {
                            queue.push(parent);
                        }
                    }
                }
            }
        }
    }
    out
}

/// What [`keep`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub added: Added,
    /// The name of the transaction.
    pub name: String,
    /// The person, in the user's tree.
    pub person: Handle,
}

/// Add what is ticked, in one transaction; `None` when nothing is.
pub fn keep(
    db: &mut DbGeneric,
    received: &Received,
    plan: &Plan,
    ticks: &Ticks,
) -> Result<Option<Kept>, SaveError> {
    if !plan.adds(ticks) {
        return Ok(None);
    }
    let choice = plan.choice(ticks);
    let done = add_and_tell(
        db,
        &received.theirs,
        &plan.comparison,
        &choice,
        &received.owner,
    )?;
    Ok(
        done.map(|(added, name, people): (_, _, HashMap<_, _>)| Kept {
            added,
            name,
            person: people.get(&plan.person).cloned().unwrap_or_default(),
        }),
    )
}

/// The image of a line, when it came with the person.
pub fn image<'a>(received: &'a Received, row: &Row) -> Option<&'a std::path::Path> {
    match &row.offer {
        Offer::Take((_, Part::Media(media))) => received.theirs.image(media),
        _ => None,
    }
}
