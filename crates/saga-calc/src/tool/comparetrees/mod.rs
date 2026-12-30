//! "Compare with another tree": what the tree of someone else says more than the user's own, a Saga addition (`port/notes.md`, M9).
//!
//! [`compare`] finds the people of both trees, then says for each what the other tree has more, line by line: a date, a place, an event, a note, a source, an image, a relative. It lists the people around them whom the user does not have, and those it is not sure of. It writes nothing; `saga_usecases::comparetrees` adds the lines and the people chosen.

mod near;
mod people;
mod places;
mod rows;

use saga_model::person::Gender;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;

use indexmap::IndexMap;
use saga_date::date::Date;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::family::Family;
use saga_model::name::Name;
use saga_model::person::Person;

use crate::dbread::ReadDb;

pub use near::{About, Near, Other};
pub use places::PlaceMatch;

/// The other tree, and what is known of its files.
pub struct Theirs<'a> {
    pub db: &'a dyn ReadDb,
    /// The files of its media that the user has received, with their MD5.
    pub files: &'a HashMap<Handle, (PathBuf, String)>,
    /// A date as the file of the other tree writes it, when its format has its own way.
    pub written: &'a dyn Fn(&Date) -> Option<String>,
}

/// What the user answered about the people Saga is not sure of. The first of a pair is theirs, the second mine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answers {
    pub same: Vec<(Handle, Handle)>,
    pub different: HashSet<(Handle, Handle)>,
    /// The people of theirs of whom the user does not know: nothing is taken from them.
    pub unknown: HashSet<Handle>,
    /// The people of theirs whom the user does not have, whoever they look like.
    pub new: HashSet<Handle>,
    /// The people of theirs the comparison is about: listed even when theirs says nothing more of them, or when nobody links them to the user's people, each with those of the user's they may be ([`Comparison::about`]).
    pub about: Vec<Handle>,
}

impl Answers {
    fn are_two(&self, theirs: &Handle, mine: &Handle) -> bool {
        self.different
            .iter()
            .any(|(one, other)| one == theirs && other == mine)
    }
}

/// What a person is for another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Link {
    Father,
    Mother,
    Sibling,
    Spouse,
    Child,
}

/// The kinds of lines the user takes or leaves for everyone at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Dates,
    Places,
    Events,
    Notes,
    Sources,
    Media,
    Parents,
    Siblings,
    Spouses,
    Children,
}

impl Category {
    pub const ALL: [Category; 10] = [
        Category::Dates,
        Category::Places,
        Category::Events,
        Category::Notes,
        Category::Sources,
        Category::Media,
        Category::Parents,
        Category::Siblings,
        Category::Spouses,
        Category::Children,
    ];

    /// Whether its lines are relatives, which add people.
    pub fn is_family(self) -> bool {
        matches!(
            self,
            Category::Parents | Category::Siblings | Category::Spouses | Category::Children
        )
    }
}

/// What a line is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    /// The date of an event: its type (`EventType`'s value) and its name in the user's language.
    Date(i32, String),
    Place(i32, String),
    /// An event with nothing but its description, or not even that.
    Event(String),
    Attribute(String),
    /// Another name of the person.
    OtherName,
    /// A note of the person, or of the event named.
    Note(Option<String>),
    /// The source of the event named.
    Source(String),
    /// A photo or a file, of the person or of the event named.
    Media(Option<String>),
    /// A relative, with their gender.
    Relative(Link, Gender),
}

/// Which part of an object of theirs a line is. With the object's handle it tells the line from every other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Part {
    Date,
    Place,
    /// The event itself, with its description.
    What,
    Attribute(usize),
    Name,
    Note(Handle),
    Source,
    Media(Handle),
    /// Two people of both trees whom only theirs links: the family of theirs that does.
    Tie(Handle),
}

/// A line, by the object of theirs it comes from.
pub type RowId = (Handle, Part);

/// What the user can do with a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Offer {
    /// Take it, or not.
    Take(RowId),
    /// Take this person of theirs, or not.
    Person(Handle),
    /// Nothing: both trees say the same, or only the user's says something.
    Same,
    /// Nothing to do: this relative is in the user's tree, and is linked when the person is added.
    Linked,
    /// Nothing: the user's tree has someone else there.
    Taken,
    /// Nothing until the user has said who this relative is.
    ToConfirm,
    /// Nothing: the file of this image was not received.
    NoFile,
}

/// What a line adds to an event the user has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The user has nothing there.
    Fill,
    /// It says the same more exactly, and takes the place of what the user has.
    Refine,
    /// It says something else: it is added apart, in a second event.
    Differ,
}

/// A line of the comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub category: Category,
    pub field: Field,
    /// What the user's tree says; empty for nothing.
    pub mine: String,
    /// What theirs says, as the user's tree would write it.
    pub theirs: String,
    /// The same as their file writes it.
    pub written: String,
    /// What theirs cites for it.
    pub source: String,
    pub change: Change,
    /// The place is not in the user's tree: the place it would be created in, empty for none.
    pub new_place: Option<String>,
    /// A link to an image, not a file.
    pub is_link: bool,
    pub offer: Offer,
    /// For a relative, who they are.
    pub relative: Option<Relative>,
    /// Whether it is ticked at first.
    pub default: bool,
}

/// The person of theirs a line about a relative names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relative {
    pub theirs: Handle,
    /// Someone of the user's tree: who they are, who they may be, or who has their place.
    pub mine: Option<Handle>,
}

/// What tells that a person of theirs is one of the user's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Likeness {
    Name,
    /// The year of birth.
    Birth,
    /// The year of death.
    Death,
    /// The father or the mother.
    Parents,
    Spouse,
    /// A child.
    Children,
}

/// What the other tree says of a person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Side {
    /// The person of theirs.
    pub theirs: Handle,
    /// The person of the user's, for one of both trees.
    pub mine: Option<Handle>,
    pub name: String,
    pub years: (i64, i64),
    pub gender: Gender,
    /// For a person the user does not have: what they are for whom.
    pub relation: Option<(Link, String)>,
    /// For a person of both trees: what they have in common.
    pub alike: Vec<Likeness>,
    pub rows: Vec<Row>,
}

/// Two people who may be one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doubt {
    pub theirs: Handle,
    pub mine: Handle,
    pub names: (String, String),
    /// Birth, parents, siblings and spouses: what the user's tree says, then theirs.
    pub birth: (String, String),
    pub parents: (String, String),
    pub siblings: (String, String),
    pub spouses: (String, String),
}

/// Where the lines of an event of theirs go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventPlan {
    /// The event of the user's that is the same.
    pub mine: Option<Handle>,
    pub date: Option<Change>,
    pub place: Option<Change>,
}

/// How the user writes surnames, which the people taken from the other tree follow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Surnames {
    /// "MOREAU".
    Capitals,
    /// "Moreau".
    #[default]
    Plain,
}

impl Surnames {
    /// How most people of a tree are written.
    fn of(db: &dyn ReadDb) -> Self {
        let (mut capitals, mut plain) = (0, 0);
        for person in db.iter_people().filter_map(Result::ok) {
            let surname = crate::tool::finddupes::get_surnames(&person.primary_name);
            if places::is_capitals(&surname) {
                capitals += 1;
            } else if !surname.trim().is_empty() {
                plain += 1;
            }
        }
        if capitals > plain {
            Surnames::Capitals
        } else {
            Surnames::Plain
        }
    }

    /// A name with its surnames written so.
    pub fn apply(self, name: &Name) -> Name {
        let mut name = name.clone();
        for surname in &mut name.surname_list {
            surname.surname = match self {
                Surnames::Capitals => surname.surname.to_uppercase(),
                Surnames::Plain => places::tidy(&surname.surname),
            };
        }
        name
    }
}

/// What [`compare`] finds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Comparison {
    /// The people of both trees: theirs, and the user's.
    pub pairs: IndexMap<Handle, Handle>,
    /// Those of whom theirs says more.
    pub common: Vec<Side>,
    /// The number of those of whom it says nothing more.
    pub same: usize,
    /// The people the user does not have, those closest to the user's first.
    pub absent: Vec<Side>,
    pub doubts: Vec<Doubt>,
    /// For each person of [`Answers::about`], whose relative they are and whom they may be.
    pub about: HashMap<Handle, About>,
    pub events: HashMap<Handle, EventPlan>,
    pub places: HashMap<Handle, PlaceMatch>,
    pub surnames: Surnames,
}

/// The family of the user's that is a family of theirs: `people` gives the person of the user's for one of theirs. A family with another father or mother is the same only when it has one of the children.
pub fn family_of(
    mine: &dyn ReadDb,
    theirs: &Family,
    people: &dyn Fn(&Handle) -> Option<Handle>,
) -> Option<Handle> {
    let known = |handle: &Option<Handle>| handle.as_ref().and_then(people);
    let parents = (known(&theirs.father_handle), known(&theirs.mother_handle));
    let children: Vec<Handle> = theirs
        .child_ref_list
        .iter()
        .filter_map(|r| people(r.r#ref.as_ref()?))
        .collect();
    let person = |handle: &Handle| mine.get_person_from_handle(handle).ok();
    let of_parents = [&parents.0, &parents.1]
        .into_iter()
        .flatten()
        .filter_map(person)
        .flat_map(|p| p.family_list);
    let of_children = children
        .iter()
        .filter_map(person)
        .filter_map(|p| p.get_main_parents_family_handle().cloned());
    let mut best: Option<(usize, Handle)> = None;
    let mut seen: HashSet<Handle> = HashSet::new();
    for handle in of_parents.chain(of_children) {
        if !seen.insert(handle.clone()) {
            continue;
        }
        let Ok(family) = mine.get_family_from_handle(&handle) else {
            continue;
        };
        let shared = family
            .child_ref_list
            .iter()
            .filter(|r| r.r#ref.as_ref().is_some_and(|h| children.contains(h)))
            .count();
        let mut score = shared;
        let mut other = false;
        for (slot, parent, of_theirs) in [
            (&family.father_handle, &parents.0, &theirs.father_handle),
            (&family.mother_handle, &parents.1, &theirs.mother_handle),
        ] {
            let slot = slot.as_ref().filter(|h| !h.is_empty());
            match (slot, parent) {
                (Some(one), Some(two)) if one == two => score += 2,
                (Some(_), Some(_)) => other = true,
                // Someone else, perhaps: another marriage, unless they have a child in common.
                (Some(_), None) if of_theirs.is_some() && shared == 0 => other = true,
                _ => {}
            }
        }
        if !other && score > 0 && best.as_ref().is_none_or(|(most, _)| score > *most) {
            best = Some((score, handle));
        }
    }
    best.map(|(_, handle)| handle)
}

/// The name of a person as the tools write it, "Jean Moreau".
/// How the source of what comes from someone else's tree is named, in each language of Saga: "Family tree of Paul Girard" (`saga_usecases::comparetrees::source_title`). A tree keeps the title it was given in, whatever the language now.
const TREE_TITLES: [&str; 3] = ["Family tree of ", "Arbre de ", "Arbre d’"];

/// Whether a citation is of someone else's tree, not of a record: an image does not go with it, and it has no page or number.
pub fn cites_a_tree(db: &dyn ReadDb, citation: &Citation) -> bool {
    let source = citation.source_handle.as_ref();
    let Some(source) = source.and_then(|h| db.get_source_from_handle(h).ok()) else {
        return false;
    };
    let mut titles = TREE_TITLES.iter();
    !source.author.is_empty()
        && titles.any(|t| source.title.strip_prefix(t) == Some(source.author.as_str()))
}

/// The first of these citations that is of a record.
pub fn first_record(db: &dyn ReadDb, citations: &[Handle]) -> Option<Handle> {
    let mut citations = citations.iter();
    let record = citations.find(|h| {
        let citation = db.get_citation_from_handle(h);
        citation.is_ok_and(|c| !cites_a_tree(db, &c))
    });
    record.cloned()
}

pub(crate) fn name_of(person: &Person) -> String {
    crate::display_name::displayer()
        .display_format(person, Name::FNLN)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

/// Compare the user's tree with another one.
pub fn compare(mine: &dyn ReadDb, theirs: &Theirs, answers: &Answers) -> Comparison {
    let my_people = people::read(mine);
    let their_people = people::read(theirs.db);
    let mut found = people::Matcher {
        mine: &my_people,
        theirs: &their_people,
    }
    .run(answers);
    // In the order of their tree, whatever told who is who.
    found
        .pairs
        .sort_by_cached_key(|theirs, _| their_people.get_index_of(theirs));
    // The people to ask about, with the one of the user's tree they may be.
    let waiting: HashMap<Handle, Option<Handle>> = answers
        .unknown
        .iter()
        .map(|theirs| (theirs.clone(), None))
        .chain(
            found
                .doubts
                .iter()
                .map(|(theirs, mine)| (theirs.clone(), Some(mine.clone()))),
        )
        .collect();
    // The people around those of both trees, step by step.
    let mut order: IndexMap<Handle, Option<(Link, Handle)>> = IndexMap::new();
    let about = &answers.about;
    let mut alone = about
        .iter()
        .filter(|h| !found.pairs.contains_key(*h) && !waiting.contains_key(*h));
    let mut queue: VecDeque<Handle> = found.pairs.keys().cloned().collect();
    loop {
        // Once nobody else is linked to the user's people, those whom nothing links to them.
        let Some(base) = queue.pop_front().or_else(|| {
            let next = alone.find(|h| !order.contains_key(*h))?;
            order.insert(next.clone(), None);
            Some(next.clone())
        }) else {
            break;
        };
        let Some(facts) = their_people.get(&base) else {
            continue;
        };
        let mine = found.pairs.get(&base).and_then(|h| my_people.get(h));
        for (link, handle) in facts.around() {
            let taken = mine.is_some_and(|mine| match link {
                Link::Father => mine.father.is_some(),
                Link::Mother => mine.mother.is_some(),
                _ => false,
            });
            if taken
                || found.pairs.contains_key(handle)
                || waiting.contains_key(handle)
                || order.contains_key(handle)
                || !their_people.contains_key(handle)
            {
                continue;
            }
            order.insert(handle.clone(), Some((link, base.clone())));
            queue.push_back(handle.clone());
        }
    }
    let surnames = Surnames::of(mine);
    let mut rows = rows::Rows::new(
        mine,
        theirs,
        surnames,
        &my_people,
        &their_people,
        &found.pairs,
        &waiting,
        &order,
        &answers.new,
    );
    let mut comparison = Comparison::default();
    for (one, other) in &found.pairs {
        match rows.side(one, Some(other), None) {
            Some(side) if about.contains(one) || side.rows.iter().any(rows::is_more) => {
                comparison.common.push(side)
            }
            _ => comparison.same += 1,
        }
    }
    comparison
        .common
        .sort_by_cached_key(|side| rows.sort_key(&side.theirs));
    for (handle, relation) in &order {
        let relation = relation.as_ref().map(|(link, base)| {
            let base = match found.pairs.get(base) {
                Some(mine_too) => mine.get_person_from_handle(mine_too).map(|p| name_of(&p)),
                None => theirs.db.get_person_from_handle(base).map(|p| rows.name(p)),
            };
            (*link, base.unwrap_or_default())
        });
        comparison.absent.extend(rows.side(handle, None, relation));
    }
    comparison.doubts = found
        .doubts
        .iter()
        .filter_map(|(one, other)| rows.doubt(one, other))
        .collect();
    comparison.about = near::Search {
        mine,
        theirs: theirs.db,
        surnames,
        my_people: &my_people,
        their_people: &their_people,
        pairs: &found.pairs,
    }
    .run(about);
    (comparison.events, comparison.places) = rows.plans();
    comparison.pairs = found.pairs;
    comparison.surnames = surnames;
    comparison
}
