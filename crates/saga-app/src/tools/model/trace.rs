//! "Import a trace", as data: the people of the trace, the user's answers and ticks, and what the screen says of them. `saga_usecases::trace` says who is who and writes.

use std::collections::HashSet;
use std::rc::Rc;

use saga_calc::tool::comparetrees::{Field, Other, Row};
use saga_calc::tool::geneanet::{Action, Place};
use saga_usecases::comparetrees::source_title;
use saga_usecases::trace::{
    Card, Fate, Image, Imported, Kin, Plan, Proposed, Relative, Said, Tick, Ticks, Totals, Trace,
    Who, row_tick,
};

use crate::i18n::tr;
use crate::session::Tree;
use crate::tools::compare::{alike_words, field_label, number, years_label};

/// The trace read, with what the user said of its people.
pub struct TraceModel {
    pub trace: Rc<Trace>,
    pub said: Said,
    pub ticks: Ticks,
    pub plan: Plan,
    /// The people the user had something to say of: they stay on top once answered.
    asked: HashSet<usize>,
    /// Those whose question the user opened again with "Change…".
    changing: HashSet<usize>,
    /// Whom the user looks for in their tree.
    pub picking: Option<usize>,
    /// The answers or the tree changed: the plan is to be made again.
    pub stale: bool,
    /// The next change of the tree is what this trace added.
    pub just_added: bool,
}

/// What a person of the trace becomes, for the mark beside their name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// The user has to say who they are.
    Ask,
    /// Recognised, or to create.
    Settled,
    Aside,
}

/// One of the answers to "Who is this in your tree?".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub who: Who,
    pub text: String,
    /// Why Saga offers it.
    pub why: String,
    /// What differs, to look at.
    pub differs: String,
    pub on: bool,
}

/// What the online tree says of an event, or another line, of someone to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fact {
    pub text: String,
    /// The lines it stands for: the date and the place of one event go together.
    pub rows: Vec<Row>,
}

impl TraceModel {
    pub fn new(trace: Trace, tree: &Tree) -> Self {
        let mut model = TraceModel {
            trace: Rc::new(trace),
            said: Said::default(),
            ticks: Ticks::default(),
            plan: Plan::default(),
            asked: HashSet::new(),
            changing: HashSet::new(),
            picking: None,
            stale: false,
            just_added: false,
        };
        model.planned(tree);
        model
    }

    /// Say again who is who.
    pub fn planned(&mut self, tree: &Tree) {
        self.plan = self.trace.plan(&tree.db, &self.said);
        self.asked.extend(self.plan.waiting().map(|card| card.seen));
        self.stale = false;
    }

    /// The user says who someone is.
    pub fn answer(&mut self, seen: usize, who: Who) {
        self.said.set(seen, who);
        self.ticks.forget_images(seen);
        self.picking = None;
        self.stale = true;
    }

    /// "Create the N who look like nobody".
    pub fn create_all(&mut self) {
        let all: Vec<usize> = self.plan.like_nobody().map(|card| card.seen).collect();
        for seen in all {
            self.answer(seen, Who::New);
        }
    }

    /// "Change…": ask again who someone is.
    pub fn change(&mut self, seen: usize) {
        self.changing.insert(seen);
    }

    /// The trace was added: the people created are now people of the tree.
    pub fn added(&mut self, done: &Imported) {
        for (seen, person) in &done.created {
            self.said.set(*seen, Who::Mine(person.clone()));
        }
        self.asked.clear();
        self.changing.clear();
        self.picking = None;
        self.just_added = true;
        self.stale = true;
    }

    /// Those to answer for first, then those Saga recognised.
    pub fn cards(&self) -> Vec<&Card> {
        let mut cards: Vec<&Card> = self.plan.people.iter().collect();
        cards.sort_by_key(|card| !self.asked.contains(&card.seen));
        cards
    }

    /// Whether the question is shown.
    pub fn is_open(&self, card: &Card) -> bool {
        self.asked.contains(&card.seen) || self.changing.contains(&card.seen)
    }

    pub fn answers(&self, card: &Card) -> Vec<Answer> {
        let picking = self.picking == Some(card.seen);
        let is = |fate: bool| fate && !picking;
        let person = |one: &Proposed| Answer {
            who: Who::Mine(one.person.clone()),
            text: tr("It is %s").replace("%s", &short(one)),
            why: why(one, self.said.get(card.seen)),
            differs: differs(card, one),
            on: is(matches!(&card.does, Fate::Enrich(p) if p.person == one.person)),
        };
        let mut answers: Vec<Answer> = card.proposed.iter().map(person).collect();
        let plain = |who: Who, text: &str, on: bool| Answer {
            who,
            text: tr(text),
            why: String::new(),
            differs: String::new(),
            on: is(on),
        };
        if card.can_create {
            let on = matches!(card.does, Fate::Create { .. });
            answers.push(plain(Who::New, "Create their record", on));
        }
        let aside = card.does == Fate::Aside;
        answers.push(plain(Who::Aside, "Add nothing", aside));
        answers
    }

    pub fn totals(&self) -> Totals {
        self.plan.totals(&self.trace, &self.ticks)
    }

    /// Tick or untick all the lines of a fact.
    pub fn toggle_fact(&mut self, fact: &Fact) {
        let on = self.takes_fact(fact);
        for tick in fact.rows.iter().filter_map(row_tick) {
            self.ticks.set(tick, !on);
        }
    }

    pub fn takes_fact(&self, fact: &Fact) -> bool {
        let mut rows = fact.rows.iter();
        rows.any(|row| self.plan.takes_row(&self.ticks, row))
    }

    pub fn toggle_image(&mut self, seen: usize, image: &Image) {
        let on = self.plan.takes(&self.ticks, seen, image);
        if let Some(tick) = image.tick(seen) {
            self.ticks.set(tick, !on);
        }
    }

    pub fn toggle_person(&mut self, person: &str) {
        let person = person.to_owned();
        let on = self.plan.takes_person(&self.ticks, &person);
        self.ticks.set(Tick::Person(person), !on);
    }
}

/// "Louis Moreau · I0123".
pub fn short(one: &Proposed) -> String {
    format!("{} · {}", one.name, one.saga_id)
}

/// "Louis Moreau (1877–1930)".
pub fn with_years(name: &str, years: (i64, i64)) -> String {
    match years_label(years) {
        years if years.is_empty() => name.to_owned(),
        years => format!("{name} ({years})"),
    }
}

fn why(one: &Proposed, said: Option<&Who>) -> String {
    let words = alike_words(&one.alike);
    let chosen = matches!(said, Some(Who::Mine(person)) if *person == one.person);
    match (words.is_empty(), chosen) {
        (true, true) => tr("Your choice"),
        (true, false) => tr("Saga suggests it: a name close to it"),
        (false, _) => tr("Saga suggests it: %s").replace("%s", &words),
    }
}

/// "Another name: Marie Bertin in your tree, Marie Carpentier online".
fn differs(card: &Card, one: &Proposed) -> String {
    let texts = one.other.iter().map(|other| match other {
        Other::Surname => tr("Another name: %(mine)s in your tree, %(theirs)s online")
            .replace("%(mine)s", &one.name)
            .replace("%(theirs)s", &card.name),
        Other::Birth(year) => tr("Born in %(mine)s in your tree, in %(theirs)s online")
            .replace("%(mine)s", &year.to_string())
            .replace("%(theirs)s", &card.years.0.to_string()),
        Other::Death(year) => tr("Died in %(mine)s in your tree, in %(theirs)s online")
            .replace("%(mine)s", &year.to_string())
            .replace("%(theirs)s", &card.years.1.to_string()),
    });
    texts.collect::<Vec<_>>().join(". ")
}

/// The mark beside a name, and its text.
pub fn mark(card: &Card, picking: bool) -> (Mark, String) {
    match &card.does {
        _ if picking => (Mark::Ask, tr("For you to say")),
        Fate::Ask => (Mark::Ask, tr("For you to say")),
        Fate::Aside => (Mark::Aside, tr("Left aside")),
        Fate::Enrich(one) => (Mark::Settled, short(one)),
        Fate::Create { .. } => (Mark::Settled, tr("Record to create")),
    }
}

/// The facts of someone to create, the date and the place of an event on one line: "Birth: 3 March 1869, Vervins".
pub fn facts(rows: &[Row]) -> Vec<Fact> {
    let owner = |row: &Row| match row_tick(row) {
        Some(Tick::Row((owner, _))) => Some(owner),
        _ => None,
    };
    let of_event = |row: &Row| match &row.field {
        Field::Date(_, name) | Field::Place(_, name) | Field::Event(name) => Some(name.clone()),
        _ => None,
    };
    let mut found: Vec<(Option<String>, String, Fact)> = Vec::new();
    for row in rows {
        let event = of_event(row).and_then(|name| Some((owner(row)?, name)));
        let (event, label) = match event {
            Some((event, name)) => (Some(event), name),
            None => (None, field_label(&row.field)),
        };
        let same = event.as_ref().and_then(|event| {
            let mut found = found.iter_mut();
            found.find(|(of, ..)| of.as_ref() == Some(event))
        });
        match same {
            Some((_, _, fact)) => {
                if !row.theirs.is_empty() {
                    fact.text = [&*fact.text, &*row.theirs]
                        .into_iter()
                        .filter(|text| !text.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                }
                fact.rows.push(row.clone());
            }
            None => {
                let fact = Fact {
                    text: row.theirs.clone(),
                    rows: vec![row.clone()],
                };
                found.push((event, label, fact));
            }
        }
    }
    let labelled = found.into_iter().map(|(_, label, fact)| Fact {
        text: match fact.text.as_str() {
            "" => label,
            text => labelled(&label, text),
        },
        ..fact
    });
    labelled.collect()
}

/// "Father: Louis Moreau".
fn labelled(label: &str, text: &str) -> String {
    tr("%(label)s: %(text)s")
        .replace("%(label)s", label)
        .replace("%(text)s", text)
}

pub fn relative_text(relative: &Relative) -> String {
    labelled(&field_label(&relative.row.field), &relative.row.theirs)
}

pub fn kin_text(kin: &Kin) -> String {
    tr(match kin {
        Kin::Known => "already in your tree: the two are linked",
        Kin::Created => "their record is created at the same time",
        Kin::Ask(_) => "say first who they are, on their own card",
        Kin::Aside => "left aside",
        Kin::Offered(_) => "not in your tree: tick to create their record too",
        Kin::Taken => "your tree has someone else there",
        Kin::Unsure => "perhaps someone of your tree: not linked",
    })
}

/// The title of an image, where it goes, and what to know of it.
pub fn image_text(trace: &Trace, seen: usize, image: &Image) -> (String, String) {
    let (title, place, note) = match image {
        Image::New(row) => {
            let place = match &row.field {
                Field::Media(Some(event)) => tr("On the event: %s").replace("%s", event),
                _ => tr("On the person"),
            };
            let note = match image.tick(seen) {
                Some(_) => String::new(),
                None => tr("not downloaded by the extension"),
            };
            (row.theirs.clone(), place, note)
        }
        Image::Known(planned) => {
            let place = match &planned.place {
                Place::Person => tr("On the person"),
                Place::Event { kind, .. } => tr("On the event: %s").replace("%s", kind),
            };
            let seen = trace.image(seen, planned.image);
            let year = seen.and_then(|i| i.date).map_or(0, |(year, ..)| year);
            let note = match planned.action {
                Action::Nothing => tr("already there"),
                Action::NoFile => tr("not downloaded by the extension"),
                _ if planned.other_date => {
                    tr("another year in the online tree: %s").replace("%s", &year.to_string())
                }
                _ if planned.other_image => tr("has another image already"),
                Action::Replace(_) => tr("replaces the image of the web"),
                Action::Link(_) => tr("already in the tree, linked here"),
                Action::Add => String::new(),
            };
            let title = seen.map(|i| i.title.clone()).unwrap_or_default();
            (title, place, note)
        }
    };
    let title = if title.trim().is_empty() {
        tr("Image")
    } else {
        title
    };
    let about = [place, note].into_iter().filter(|text| !text.is_empty());
    (title, about.collect::<Vec<_>>().join(" · "))
}

/// "2 people and 6 images"; empty for nothing.
pub fn totals_text(totals: Totals) -> String {
    let people = number("%d new person", "%d new people", totals.people);
    let images = number("%d picture", "%d pictures", totals.images);
    match (totals.people, totals.images) {
        (0, 0) => String::new(),
        (_, 0) => people,
        (0, _) => images,
        _ => tr("%(people)s and %(images)s")
            .replace("%(people)s", &people)
            .replace("%(images)s", &images),
    }
}

/// What the line under the total says.
pub fn footnote(model: &TraceModel) -> String {
    let mut texts = Vec::new();
    if model.plan.waiting().next().is_some() {
        texts.push(tr("The people without an answer are left aside."));
    }
    if model.trace.can_create() {
        texts.push(
            tr("Each record created cites “%s”, with a low confidence.")
                .replace("%s", &source_title(&model.trace.owner)),
        );
    }
    texts.push(tr("Undo takes it all back at once."));
    texts.join(" ")
}
