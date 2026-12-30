//! What "Compare with another tree" shows and what the user ticked in it, a Saga addition (`port/notes.md`, M9): [`CompareModel`] over `saga_usecases::comparetrees`. `crate::tools::view::compare_screen` draws it.
//!
//! The people of both trees are ticked at first, and what is known of them with their lines; the people absent from the user's tree are not. A relative ticked beside a person of both trees is the same tick as theirs among the absent.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;

use saga_calc::tool::comparetrees::{
    Answers, Category, Change, Comparison, Doubt, Field, Likeness, Link, Offer, Row, RowId, Side,
};
use saga_model::baseobj::Handle;
use saga_model::eventtype::EventType;
use saga_model::person::{Gender, Person};
use saga_usecases::comparetrees::{Added, Choice, OtherTree, of_name};
use saga_usecases::exchange::ImportFailure;

use crate::i18n::tr;

/// The tabs of the comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CompareTab {
    /// The people of both trees.
    Common,
    /// The people the user does not have.
    Absent,
    /// The people Saga is not sure of.
    Confirm,
}

/// What the user says of two people who may be one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    Same,
    Different,
    Unknown,
}

/// What is ticked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    /// The people of both trees who receive something, what they receive, and its images.
    pub common: (usize, usize, usize),
    /// The people added, and the same.
    pub absent: (usize, usize, usize),
}

/// The comparison shown.
pub struct CompareModel {
    pub theirs: Rc<OtherTree>,
    /// Whose tree it is: what is taken cites it so.
    pub owner: String,
    pub answers: Answers,
    /// The replies not compared again yet, for the first doubts of `found`.
    pub replies: Vec<Reply>,
    /// The answers given in all: same, different, unknown.
    pub given: [usize; 3],
    pub found: Comparison,
    pub tab: CompareTab,
    /// The tree changed since the comparison was made.
    pub stale: bool,
    shown: HashMap<CompareTab, Handle>,
    people: HashMap<Handle, bool>,
    categories: HashMap<(CompareTab, Category), bool>,
    rows: HashMap<RowId, bool>,
}

impl CompareModel {
    pub fn new(theirs: Rc<OtherTree>, owner: String, found: Comparison) -> Self {
        CompareModel {
            theirs,
            owner,
            answers: Answers::default(),
            replies: Vec::new(),
            given: [0; 3],
            tab: if found.common.is_empty() && !found.doubts.is_empty() {
                CompareTab::Confirm
            } else {
                CompareTab::Common
            },
            found,
            stale: false,
            shown: HashMap::new(),
            people: HashMap::new(),
            categories: HashMap::new(),
            rows: HashMap::new(),
        }
    }

    /// The comparison made again, after an answer or a change of the tree: the ticks stay.
    pub fn compared(&mut self, found: Comparison) {
        self.found = found;
        self.replies.clear();
        self.stale = false;
    }

    /// The people of a tab.
    pub fn sides(&self, tab: CompareTab) -> &[Side] {
        match tab {
            CompareTab::Common => &self.found.common,
            CompareTab::Absent => &self.found.absent,
            CompareTab::Confirm => &[],
        }
    }

    pub fn count(&self, tab: CompareTab) -> usize {
        match tab {
            CompareTab::Confirm => self.found.doubts.len() - self.replies.len(),
            _ => self.sides(tab).len(),
        }
    }

    /// The person shown on the right of a tab.
    pub fn shown(&self, tab: CompareTab) -> Option<usize> {
        let sides = self.sides(tab);
        let wanted = self.shown.get(&tab);
        let index = sides.iter().position(|s| Some(&s.theirs) == wanted);
        index.or((!sides.is_empty()).then_some(0))
    }

    pub fn show(&mut self, tab: CompareTab, index: usize) {
        if let Some(side) = self.sides(tab).get(index) {
            let handle = side.theirs.clone();
            self.shown.insert(tab, handle);
        }
    }

    // ---- What is ticked ----------------------------------------------------

    fn is_common(&self, theirs: &Handle) -> bool {
        self.found.pairs.contains_key(theirs)
    }

    /// Whether a person of theirs is ticked.
    pub fn person_ticked(&self, theirs: &Handle) -> bool {
        let own = self.people.get(theirs).copied();
        own.unwrap_or_else(|| self.is_common(theirs))
    }

    pub fn category_ticked(&self, tab: CompareTab, category: Category) -> bool {
        let own = self.categories.get(&(tab, category)).copied();
        own.unwrap_or(!category.is_family())
    }

    /// The kinds of lines a tab has something to take of.
    pub fn categories(&self, tab: CompareTab) -> Vec<Category> {
        let open = |row: &&Row| matches!(row.offer, Offer::Take(_) | Offer::Person(_));
        let rows = self.sides(tab).iter().flat_map(|s| &s.rows).filter(open);
        let there: HashSet<Category> = rows.map(|r| r.category).collect();
        let all = Category::ALL.into_iter();
        all.filter(|c| there.contains(c)).collect()
    }

    pub fn row_ticked(&self, tab: CompareTab, side: &Side, row: &Row) -> bool {
        match &row.offer {
            Offer::Person(handle) => self.person_ticked(handle),
            Offer::Take(id) => {
                self.person_ticked(&side.theirs)
                    && self.rows.get(id).copied().unwrap_or_else(|| {
                        self.category_ticked(tab, row.category)
                            && (row.default || row.category.is_family())
                    })
            }
            _ => false,
        }
    }

    pub fn toggle_person(&mut self, tab: CompareTab, index: usize) {
        let Some(side) = self.sides(tab).get(index) else {
            return;
        };
        let handle = side.theirs.clone();
        let on = !self.person_ticked(&handle);
        self.people.insert(handle, on);
        self.show(tab, index);
    }

    /// The people of a tab ticked, and all of them.
    pub fn picked(&self, tab: CompareTab) -> (usize, usize) {
        let sides = self.sides(tab);
        let ticked = sides.iter().filter(|s| self.person_ticked(&s.theirs));
        (ticked.count(), sides.len())
    }

    /// "Everyone": tick all the people of a tab, or none when all are.
    pub fn toggle_everyone(&mut self, tab: CompareTab) {
        let (ticked, all) = self.picked(tab);
        let sides = self.sides(tab).iter();
        let handles: Vec<Handle> = sides.map(|s| s.theirs.clone()).collect();
        let on = ticked < all;
        self.people.extend(handles.into_iter().map(|h| (h, on)));
    }

    /// Take or leave a kind of lines for everyone. The relatives are those of the people ticked.
    pub fn toggle_category(&mut self, tab: CompareTab, category: Category) {
        let on = !self.category_ticked(tab, category);
        let mut relatives = Vec::new();
        let mut lines = Vec::new();
        for side in self.sides(tab) {
            let ticked = self.person_ticked(&side.theirs);
            for row in side.rows.iter().filter(|r| r.category == category) {
                match &row.offer {
                    Offer::Take(id) => lines.push(id.clone()),
                    Offer::Person(handle) if ticked || !on => relatives.push(handle.clone()),
                    _ => {}
                }
            }
        }
        for id in lines {
            self.rows.remove(&id);
        }
        self.people.extend(relatives.into_iter().map(|h| (h, on)));
        self.categories.insert((tab, category), on);
    }

    /// Tick a line of a person, and the person with it.
    pub fn toggle_row(&mut self, tab: CompareTab, index: usize, row: usize) {
        let Some(side) = self.sides(tab).get(index) else {
            return;
        };
        let Some(line) = side.rows.get(row) else {
            return;
        };
        let on = !self.row_ticked(tab, side, line);
        match line.offer.clone() {
            Offer::Person(handle) => {
                self.people.insert(handle, on);
            }
            Offer::Take(id) => {
                let person = side.theirs.clone();
                self.rows.insert(id, on);
                self.people.insert(person, true);
            }
            _ => {}
        }
    }

    /// The lines and the people ticked, and how many they are.
    pub fn choice(&self) -> (Choice, Totals) {
        let mut choice = Choice::default();
        let mut totals = Totals::default();
        for tab in [CompareTab::Common, CompareTab::Absent] {
            let (mut people, mut facts, mut images) = (0, 0, 0);
            for side in self.sides(tab) {
                if !self.person_ticked(&side.theirs) {
                    continue;
                }
                let mut taken = 0;
                for row in &side.rows {
                    if let Offer::Take(id) = &row.offer
                        && self.row_ticked(tab, side, row)
                        && choice.rows.insert(id.clone())
                    {
                        taken += 1;
                        match row.category {
                            Category::Media => images += 1,
                            _ => facts += 1,
                        }
                    }
                }
                if tab == CompareTab::Absent {
                    choice.people.insert(side.theirs.clone());
                    people += 1;
                } else if taken > 0 {
                    people += 1;
                }
            }
            match tab {
                CompareTab::Absent => totals.absent = (people, facts, images),
                _ => totals.common = (people, facts, images),
            }
        }
        (choice, totals)
    }

    /// What was taken is in the tree: its lines are unticked, so that one that stays, such as another date, is not taken twice; and so are the lines left out of the people added, who are now in both trees.
    pub fn taken(&mut self, choice: &Choice) {
        let added = self.found.absent.iter();
        let added = added.filter(|s| choice.people.contains(&s.theirs));
        let left = added
            .flat_map(|s| &s.rows)
            .filter_map(|row| match &row.offer {
                Offer::Take(id) => Some(id),
                _ => None,
            });
        let lines: Vec<RowId> = left.chain(&choice.rows).cloned().collect();
        self.rows.extend(lines.into_iter().map(|id| (id, false)));
        for person in &choice.people {
            self.people.remove(person);
        }
    }

    // ---- The people to confirm ---------------------------------------------

    /// The question asked now, its rank and the number of questions.
    pub fn question(&self) -> Option<(&Doubt, usize, usize)> {
        let rank = self.replies.len();
        let doubts = &self.found.doubts;
        Some((doubts.get(rank)?, rank + 1, doubts.len()))
    }

    /// Answer the question asked. Whether it was the last one: the trees are then to compare again.
    pub fn reply(&mut self, reply: Reply) -> bool {
        let Some((doubt, ..)) = self.question() else {
            return false;
        };
        let pair = (doubt.theirs.clone(), doubt.mine.clone());
        match reply {
            Reply::Same => self.answers.same.push(pair),
            Reply::Different => {
                self.answers.different.insert(pair);
            }
            Reply::Unknown => {
                self.answers.unknown.insert(pair.0);
            }
        }
        self.given[reply as usize] += 1;
        self.replies.push(reply);
        self.question().is_none()
    }

    /// "Go over my answers": forget them all.
    pub fn forget_answers(&mut self) {
        self.answers = Answers::default();
        self.given = [0; 3];
    }
}

// ---- The texts ---------------------------------------------------------

/// The name of a tab.
pub fn tab_label(tab: CompareTab) -> String {
    tr(match tab {
        CompareTab::Common => "People in both trees",
        CompareTab::Absent => "People you do not have",
        CompareTab::Confirm => "People to confirm",
    })
}

pub fn category_label(category: Category) -> String {
    tr(match category {
        Category::Dates => "Dates",
        Category::Places => "Places",
        Category::Events => "Events and occupations",
        Category::Notes => "Notes",
        Category::Sources => "Sources",
        Category::Media => "Media files",
        Category::Parents => "Parents",
        Category::Siblings => "Siblings",
        Category::Spouses => "Spouses",
        Category::Children => "Children",
    })
}

fn pick(gender: Gender, male: &'static str, female: &'static str, other: &'static str) -> String {
    tr(match gender {
        Person::MALE => male,
        Person::FEMALE => female,
        _ => other,
    })
}

/// What a relative is: "Father", "Sister".
fn link_label(link: Link, gender: Gender) -> String {
    match link {
        Link::Father => tr("Father"),
        Link::Mother => tr("Mother"),
        Link::Sibling => pick(gender, "Brother", "Sister", "Brother or sister"),
        Link::Spouse => pick(gender, "Husband", "Wife", "Spouse"),
        Link::Child => pick(gender, "Son", "Daughter", "Child"),
    }
}

/// What a person the user does not have is for whom: "Mother of Jean Moreau".
pub fn relation_label(side: &Side) -> Option<String> {
    let (link, name) = side.relation.as_ref()?;
    Some(relation_of(*link, side.gender, name))
}

pub(crate) fn relation_of(link: Link, gender: Gender, name: &str) -> String {
    let text = match link {
        Link::Father => tr("Father of %s"),
        Link::Mother => tr("Mother of %s"),
        Link::Sibling => pick(
            gender,
            "Brother of %s",
            "Sister of %s",
            "Brother or sister of %s",
        ),
        Link::Spouse => pick(gender, "Husband of %s", "Wife of %s", "Spouse of %s"),
        Link::Child => pick(gender, "Son of %s", "Daughter of %s", "Child of %s"),
    };
    of_name(&text, name)
}

/// Why two people are one: "Same name, same parents".
pub fn alike_label(side: &Side) -> String {
    alike_text(&side.alike)
}

/// "same name, same parents".
pub(crate) fn alike_words(alike: &[Likeness]) -> String {
    let texts = alike.iter().map(|likeness| {
        tr(match likeness {
            Likeness::Name => "same name",
            Likeness::Birth => "same year of birth",
            Likeness::Death => "same year of death",
            Likeness::Parents => "same parents",
            Likeness::Spouse => "same spouse",
            Likeness::Children => "same children",
        })
    });
    texts.collect::<Vec<_>>().join(", ")
}

pub(crate) fn alike_text(alike: &[Likeness]) -> String {
    let text = alike_words(alike);
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => text,
    }
}

/// "1842–1911", with what is known.
pub fn years_label((birth, death): (i64, i64)) -> String {
    match (birth, death) {
        (0, 0) => String::new(),
        (birth, 0) => format!("{birth}–?"),
        (0, death) => format!("?–{death}"),
        (birth, death) => format!("{birth}–{death}"),
    }
}

/// What a line is about.
pub fn field_label(field: &Field) -> String {
    let of = |text: &str, name: &str| tr(text).replace("%s", &name.to_lowercase());
    match field {
        Field::Date(EventType::BIRTH, _) => tr("Birth date"),
        Field::Date(EventType::DEATH, _) => tr("Death date"),
        Field::Date(EventType::MARRIAGE, _) => tr("Marriage date"),
        Field::Date(_, name) => of("Date (%s)", name),
        Field::Place(EventType::BIRTH, _) => tr("Birth place"),
        Field::Place(EventType::DEATH, _) => tr("Death place"),
        Field::Place(EventType::MARRIAGE, _) => tr("Marriage place"),
        Field::Place(_, name) => of("Place (%s)", name),
        Field::Event(name) | Field::Attribute(name) => name.clone(),
        Field::OtherName => tr("Other name"),
        Field::Note(None) => tr("Note"),
        Field::Note(Some(name)) => of("Note (%s)", name),
        Field::Source(name) => of("Source (%s)", name),
        Field::Media(None) => tr("Image"),
        Field::Media(Some(name)) => of("Image (%s)", name),
        Field::Relative(link, gender) => link_label(*link, *gender),
    }
}

pub(crate) fn number(one: &str, many: &str, count: usize) -> String {
    tr(if count == 1 { one } else { many }).replace("%d", &count.to_string())
}

/// What a line shows in its last column, under what theirs says: notes, then what the user should look at first.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hints {
    pub note: String,
    pub warning: String,
}

/// What was added, or is to be: "1 new person, 3 facts".
pub(crate) fn added_label(added: &Added) -> String {
    let mut parts = Vec::new();
    for (count, one, many) in [
        (added.people, "%d new person", "%d new people"),
        (added.facts, "%d fact", "%d facts"),
        (added.images, "%d media file", "%d media files"),
    ] {
        if count > 0 {
            parts.push(number(one, many, count));
        }
    }
    parts.join(", ")
}

/// What is said under a line of the tree of `owner`; `absent` when it is of a person the user does not have, and `ticked` says whether a relative is.
pub(crate) fn hints(
    row: &Row,
    owner: &str,
    absent: bool,
    ticked: &dyn Fn(&Handle) -> bool,
) -> Hints {
    let mut notes: Vec<String> = Vec::new();
    let mut warning = String::new();
    match &row.field {
        Field::Date(..) => notes.push(match row.source.as_str() {
            "" => tr("No source"),
            source => source.to_owned(),
        }),
        Field::Place(..) => {
            notes.push(match &row.new_place {
                None => tr("A place you have"),
                Some(around) if around.is_empty() => tr("New place"),
                Some(around) => tr("New place, put in your %s").replace("%s", around),
            });
            if !absent && row.written != row.theirs {
                let text = tr("Written “%(text)s” by %(name)s");
                notes.push(
                    text.replace("%(text)s", &row.written)
                        .replace("%(name)s", owner),
                );
            }
        }
        Field::Media(_) if row.is_link => notes.push(tr("A link, without the image")),
        Field::Media(_) if row.offer == Offer::NoFile => {
            notes.push(tr("The file was not received: nothing to add"))
        }
        Field::Media(_) => notes.push(tr("File received with the tree")),
        Field::Relative(..) => notes.push(match &row.offer {
            Offer::Person(h) if absent && ticked(h) => tr("Will be added to your tree"),
            Offer::Person(_) if absent => tr("To tick too, for the link to be made"),
            Offer::Person(_) => tr("Not in your tree"),
            Offer::Take(_) => tr("In your tree, without this link"),
            Offer::Linked if absent => tr("Already in your tree: the link will be made"),
            Offer::Linked => tr("Already in your tree"),
            Offer::Taken if row.mine.is_empty() => tr("Not offered"),
            Offer::Taken => tr("Someone else in your tree: nothing is changed"),
            Offer::ToConfirm => tr("Among the people to confirm"),
            Offer::Same | Offer::NoFile => tr("The same"),
        }),
        _ if !row.source.is_empty() => notes.push(row.source.clone()),
        _ => {}
    }
    if matches!(row.offer, Offer::Take(_)) && !matches!(row.field, Field::Relative(..)) {
        let place = matches!(row.field, Field::Place(..));
        match row.change {
            Change::Fill => {}
            Change::Refine if place => notes.push(tr(
                "More exact than your place, whose place it takes if ticked",
            )),
            Change::Refine => notes.push(tr(
                "More exact than your date, whose place it takes if ticked",
            )),
            Change::Differ => {
                warning = tr("Not the same as yours. Ticked, it is added without replacing.");
            }
        }
    }
    Hints {
        note: notes.join(". "),
        warning,
    }
}

impl CompareModel {
    /// What is said under a line.
    pub fn hints(&self, tab: CompareTab, row: &Row) -> Hints {
        let absent = tab == CompareTab::Absent;
        hints(row, &self.owner, absent, &|h| self.person_ticked(h))
    }

    /// What was added.
    pub fn added_label(&self, added: &Added) -> String {
        added_label(added)
    }

    /// What Add adds: "To add: 9 facts, 2 media files, for 4 people · 1 new person, 4 facts".
    pub fn total_label(&self, totals: &Totals) -> String {
        let what = |facts: usize, images: usize| {
            let mut parts = Vec::new();
            if facts > 0 {
                parts.push(number("%d fact", "%d facts", facts));
            }
            if images > 0 {
                parts.push(number("%d media file", "%d media files", images));
            }
            parts.join(", ")
        };
        let mut parts = Vec::new();
        let (people, facts, images) = totals.common;
        if people > 0 {
            let whom = number("for %d person", "for %d people", people);
            parts.push(format!("{}, {whom}", what(facts, images)));
        }
        let (people, facts, images) = totals.absent;
        if people > 0 {
            let mut text = number("%d new person", "%d new people", people);
            if facts + images > 0 {
                text = format!("{text}, {}", what(facts, images));
            }
            parts.push(text);
        }
        if parts.is_empty() {
            tr("nothing")
        } else {
            parts.join(" · ")
        }
    }
}

/// Where the file and the photos of the other tree are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareSource {
    pub file: PathBuf,
    pub folder: Option<PathBuf>,
    /// Whose tree it is, as the user typed it.
    pub owner: String,
}

/// Why the file could not be read.
pub fn failure(failure: &ImportFailure) -> String {
    let messages = failure.messages().into_iter();
    let texts = messages.map(|m| match m.detail.as_str() {
        "" => m.title,
        detail => format!("{}: {detail}", m.title),
    });
    texts.collect::<Vec<_>>().join("\n")
}
