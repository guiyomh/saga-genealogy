//! "Import a trace": the people the browser extension recorded from an online tree, a Saga addition (`port/notes.md`, M9): who each one is in the user's tree, and adding in one transaction the records created and the images kept.
//!
//! A trace is read twice: `saga_calc::tool::geneanet` says where its images go on the people the tree has, and [`crate::comparetrees`] compares its people with the tree and creates those it does not have. The user says who is who; [`Trace::plan`] shows what it changes, and [`add`] writes it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use saga_calc::tool::comparetrees::{
    Answers, Category, Comparison, Likeness, Link, Offer, Other, Part, Row, RowId,
};
use saga_calc::tool::geneanet::{
    self, Place, PlannedImage, PlannedPerson, Recording, SeenImage, SeenPerson, years,
};
use saga_db::generic::DbGeneric;
use saga_db::user::NoUser;
use saga_model::baseobj::Handle;
use saga_model::media::Media;
use saga_model::name::Name;
use saga_model::person::{Gender, Person};
use saga_model::tagbase::TagBase;

use crate::comparetrees::geneanet_tree::{of_recording, recording};
use crate::comparetrees::{Choice, OtherTree, Prepared};
use crate::edit::SaveError;
use crate::exchange::ImportFailure;
use crate::geneanet as images;
use crate::i18n::tr;
use crate::media::MediaPaths;
use crate::media_files::{with_files, write_aside};
use crate::received::{Does, Sent};
use crate::record_image::ensure_record_tag;

/// A trace read.
pub struct Trace {
    recording: Recording,
    /// Its people as a tree; `None` when an older extension saved it, with the images alone: nobody can be created from it.
    theirs: Option<OtherTree>,
    /// Whose online tree it is, as the site names it.
    pub owner: String,
    /// The files of its images, by checksum, for showing them.
    files: HashMap<String, PathBuf>,
}

/// Who someone of a trace is, by the user's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// This person of the user's tree.
    Mine(Handle),
    /// Nobody: a record to create.
    New,
    /// It does not matter: nothing is added.
    Aside,
}

/// The user's answers, by the rank of the person in the trace.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Said(HashMap<usize, Who>);

impl Said {
    pub fn get(&self, seen: usize) -> Option<&Who> {
        self.0.get(&seen)
    }

    /// The last answer counts: nobody is two people of a trace.
    pub fn set(&mut self, seen: usize, who: Who) {
        if matches!(who, Who::Mine(_)) {
            self.0.retain(|_, other| *other != who);
        }
        self.0.insert(seen, who);
    }

    /// As if the user had not answered.
    pub fn forget(&mut self, seen: usize) {
        self.0.remove(&seen);
    }
}

/// Someone of the user's tree whom a person of the trace is, or may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposed {
    pub person: Handle,
    pub saga_id: String,
    pub name: String,
    pub years: (i64, i64),
    pub alike: Vec<Likeness>,
    pub other: Vec<Other>,
}

/// What Saga does for a relative of someone to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kin {
    /// They are in the user's tree: the two are linked.
    Known,
    /// They are created at the same time, and linked.
    Created,
    /// The user has not said who this other person of the trace is.
    Ask(usize),
    /// The user leaves them aside.
    Aside,
    /// They are neither in the user's tree nor among the people of the trace: created if ticked.
    Offered(Handle),
    /// The user's tree has someone else there.
    Taken,
    /// They may be someone of the user's tree.
    Unsure,
}

/// A relative of someone to create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relative {
    pub row: Row,
    pub kin: Kin,
}

/// An image of someone, and what adding it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Image {
    /// For a person of the user's tree.
    Known(PlannedImage),
    /// For a person to create.
    New(Row),
}

/// What is done with someone of the trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fate {
    /// Nothing until the user says who they are.
    Ask,
    Aside,
    /// Their images go to this person of the user's tree.
    Enrich(Proposed),
    Create {
        facts: Vec<Row>,
        family: Vec<Relative>,
    },
}

/// Someone of the trace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    /// Their rank in the trace.
    pub seen: usize,
    pub name: String,
    pub years: (i64, i64),
    /// Whose relative they are.
    pub relation: Option<(Link, String)>,
    /// The number of images the trace has of them.
    pub count: usize,
    pub does: Fate,
    /// The people of the user's tree they may be, the closest first.
    pub proposed: Vec<Proposed>,
    pub images: Vec<Image>,
    /// Whether the trace says enough to create them.
    pub can_create: bool,
}

/// What a tick is on.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Tick {
    /// An image of a person of the user's tree: the person's rank in the trace, and the image's.
    Image(usize, usize),
    /// A line of someone to create, an image or a fact.
    Row(RowId),
    /// A relative to create too.
    Person(Handle),
}

/// The ticks the user changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ticks(HashMap<Tick, bool>);

impl Ticks {
    pub fn set(&mut self, tick: Tick, on: bool) {
        self.0.insert(tick, on);
    }

    /// The images of a person are ticked as at first: they go to someone else.
    pub fn forget_images(&mut self, seen: usize) {
        self.0
            .retain(|tick, _| !matches!(tick, Tick::Image(s, _) if *s == seen));
    }
}

/// What the answers change.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    /// Those the user has to say something of or can give something to: a person of both trees without images is left out.
    pub people: Vec<Card>,
    /// The number of people of the trace.
    pub total: usize,
    comparison: Comparison,
}

/// What is added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    pub people: usize,
    pub images: usize,
}

impl Image {
    /// What its box ticks; `None` when there is nothing to add.
    pub fn tick(&self, seen: usize) -> Option<Tick> {
        match self {
            Image::Known(image) => image.is_open().then_some(Tick::Image(seen, image.image)),
            Image::New(row) => row_tick(row),
        }
    }

    fn is_ticked_at_first(&self) -> bool {
        match self {
            Image::Known(image) => !image.is_doubtful(),
            Image::New(_) => true,
        }
    }
}

/// What the box of a line ticks.
pub fn row_tick(row: &Row) -> Option<Tick> {
    match &row.offer {
        Offer::Take(id) => Some(Tick::Row(id.clone())),
        _ => None,
    }
}

impl Trace {
    /// Read the file the extension saved.
    pub fn read(bytes: Vec<u8>) -> Result<Self, ImportFailure> {
        let recording = recording(bytes)?;
        let theirs = if recording.has_facts() {
            Some(of_recording(&recording, Box::new(NoUser))?)
        } else {
            None
        };
        let mut files = HashMap::new();
        for image in recording.people.iter().flat_map(|p| &p.images) {
            let (Some(checksum), Some((bytes, extension))) =
                (recording.checksum(image), recording.image(image))
            else {
                continue;
            };
            if files.contains_key(checksum) {
                continue;
            }
            // Without its file, an image is only not shown.
            if let Ok(file) = write_aside(&format!("image.{extension}"), bytes) {
                files.insert(checksum.to_owned(), file);
            }
        }
        Ok(Trace {
            owner: theirs.as_ref().map(OtherTree::author).unwrap_or_default(),
            recording,
            theirs,
            files,
        })
    }

    /// Whether the people the user's tree does not have can be created.
    pub fn can_create(&self) -> bool {
        self.theirs.is_some()
    }

    pub fn gender(&self, seen: usize) -> Gender {
        let person = self.handle(seen).zip(self.theirs.as_ref());
        let person = person.and_then(|(h, t)| t.db.get_person_from_handle(h).ok());
        person.map_or(Person::UNKNOWN, |person| person.gender)
    }

    /// The surname of someone, as the online tree writes it.
    pub fn surname(&self, seen: usize) -> &str {
        let person = self.recording.people.get(seen);
        person.map_or("", |person| person.surname.as_str())
    }

    /// An image of someone, as the online tree names it.
    pub fn image(&self, seen: usize, image: usize) -> Option<&SeenImage> {
        self.recording.people.get(seen)?.images.get(image)
    }

    /// The file of an image of someone; of the main one when `image` is `None`.
    pub fn file(&self, seen: usize, image: Option<usize>) -> Option<&Path> {
        let person = self.recording.people.get(seen)?;
        let image = match image {
            Some(image) => person.images.get(image)?,
            None => person.main_image()?,
        };
        self.of_checksum(self.recording.checksum(image)?)
    }

    /// The file of a line that is an image.
    pub fn file_of(&self, row: &Row) -> Option<&Path> {
        self.of_checksum(self.checksum_of(row)?)
    }

    fn of_checksum(&self, checksum: &str) -> Option<&Path> {
        self.files.get(checksum).map(PathBuf::as_path)
    }

    fn checksum_of(&self, row: &Row) -> Option<&str> {
        match &row.offer {
            Offer::Take((_, Part::Media(media))) => self.theirs.as_ref()?.checksum(media),
            _ => None,
        }
    }

    /// The person in `theirs`.
    fn handle(&self, seen: usize) -> Option<&Handle> {
        self.theirs.as_ref()?.seen().get(seen)?.as_ref()
    }

    /// Who is who, by the user's answers and else by what Saga is sure of, and what would be added.
    pub fn plan(&self, mine: &DbGeneric, said: &Said) -> Plan {
        let by_name = geneanet::plan(mine, &self.recording);
        let mut known = self.known(mine, said, &by_name);
        let comparison = match &self.theirs {
            Some(theirs) => theirs.compare(mine, &self.answers(said, &known)),
            None => Comparison::default(),
        };
        for seen in 0..self.recording.people.len() {
            if let Some(person) = self.handle(seen).and_then(|h| comparison.pairs.get(h)) {
                known.insert(seen, person.clone());
            }
        }
        let people: Vec<(usize, Handle)> = known.iter().map(|(s, h)| (*s, h.clone())).collect();
        let images = geneanet::images_of(mine, &self.recording, &people);
        let mut images: HashMap<usize, Vec<PlannedImage>> = people
            .into_iter()
            .map(|(seen, _)| seen)
            .zip(images)
            .collect();
        let cards = self.recording.people.iter().enumerate();
        let mut cards: Vec<Card> = cards
            .filter_map(|(seen, person)| {
                let at_name = by_name.iter().find(|p| p.seen == seen);
                let images = images.remove(&seen).unwrap_or_default();
                let is = Is {
                    known: known.get(&seen),
                    said: said.get(seen),
                };
                self.card(mine, seen, person, is, at_name, images, &comparison)
            })
            .collect();
        self.settle_kin(&mut cards, said, &known);
        self.drop_records_of_new_couples(&mut cards);
        Plan {
            people: cards,
            total: self.recording.people.len(),
            comparison,
        }
    }

    /// The people of the trace who are surely someone of the user's tree: those the user said, then those whose name, dates and family leave no doubt.
    fn known(
        &self,
        mine: &DbGeneric,
        said: &Said,
        by_name: &[PlannedPerson],
    ) -> HashMap<usize, Handle> {
        let mut known: HashMap<usize, Handle> = HashMap::new();
        for (seen, who) in &said.0 {
            // An answer may name someone since deleted, or created by a change since undone.
            if let Who::Mine(person) = who
                && mine.has_person_handle(person)
            {
                known.insert(*seen, person.clone());
            }
        }
        let is_answered = |seen: usize| known.contains_key(&seen) || is_decided(said.get(seen));
        let sure: Vec<(usize, &Handle)> = by_name
            .iter()
            .filter(|p| p.sure && !is_answered(p.seen))
            .filter_map(|p| Some((p.seen, &p.candidates.first()?.person)))
            .collect();
        let mut found = Vec::new();
        for (seen, person) in &sure {
            // Two people of one name in the trace, for one of the tree: the user says which.
            let alone = sure.iter().filter(|(_, other)| other == person).count() == 1;
            if alone && !known.values().any(|other| other == *person) {
                found.push((*seen, (*person).clone()));
            }
        }
        known.extend(found);
        known
    }

    fn answers(&self, said: &Said, known: &HashMap<usize, Handle>) -> Answers {
        let of = |wanted: &Who| -> HashSet<Handle> {
            let people = said.0.iter().filter(|(_, who)| *who == wanted);
            people
                .filter_map(|(seen, _)| self.handle(*seen).cloned())
                .collect()
        };
        let mut same: Vec<(usize, (Handle, Handle))> = known
            .iter()
            .filter_map(|(seen, mine)| Some((*seen, (self.handle(*seen)?.clone(), mine.clone()))))
            .collect();
        same.sort();
        let people = 0..self.recording.people.len();
        Answers {
            same: same.into_iter().map(|(_, pair)| pair).collect(),
            unknown: of(&Who::Aside),
            new: of(&Who::New),
            about: people
                .filter_map(|seen| self.handle(seen).cloned())
                .collect(),
            ..Answers::default()
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn card(
        &self,
        mine: &DbGeneric,
        seen: usize,
        person: &SeenPerson,
        is: Is,
        by_name: Option<&PlannedPerson>,
        images: Vec<PlannedImage>,
        comparison: &Comparison,
    ) -> Option<Card> {
        let handle = self.handle(seen);
        let about = handle.and_then(|h| comparison.about.get(h));
        let mut proposed: Vec<Proposed> = match about {
            Some(about) => {
                let near = about.near.iter();
                near.filter_map(|near| {
                    proposed(mine, &near.mine, near.alike.clone(), near.other.clone())
                })
                .collect()
            }
            None => {
                let people = by_name.iter().flat_map(|p| &p.candidates);
                people
                    .filter_map(|c| proposed_plain(mine, &c.person))
                    .collect()
            }
        };
        let can_create = handle.is_some();
        let (does, images) = match (is.known, is.said) {
            (Some(known), _) => {
                // Nothing to ask, nothing to add.
                if images.is_empty() && is.said.is_none() {
                    return None;
                }
                let one = match proposed.iter().find(|p| p.person == *known) {
                    Some(one) => one.clone(),
                    None => {
                        let one = proposed_plain(mine, known)?;
                        proposed.insert(0, one.clone());
                        one
                    }
                };
                let images = images.into_iter().map(Image::Known).collect();
                (Fate::Enrich(one), images)
            }
            (None, Some(Who::Aside)) => (Fate::Aside, Vec::new()),
            (None, Some(Who::New)) if can_create => {
                let sent = Sent {
                    theirs: self.theirs.as_ref()?,
                    person: handle?,
                };
                let read = sent.read(mine, comparison, true);
                let family = read.family.into_iter().map(|relative| Relative {
                    kin: match relative.does {
                        Does::Linked | Does::Link(_) | Does::LinkNew => Kin::Known,
                        Does::Create(person) => Kin::Offered(person),
                        Does::Other => Kin::Taken,
                        Does::Unsure => Kin::Unsure,
                    },
                    row: relative.row,
                });
                let (images, facts): (Vec<Row>, Vec<Row>) = read
                    .facts
                    .into_iter()
                    .partition(|row| row.category == Category::Media);
                let facts = facts
                    .into_iter()
                    .filter(|row| matches!(row.offer, Offer::Take(_)));
                let does = Fate::Create {
                    facts: facts.collect(),
                    family: family.collect(),
                };
                (does, images.into_iter().map(Image::New).collect())
            }
            _ => (Fate::Ask, Vec::new()),
        };
        let year = |day: Option<(i64, i64, i64)>| day.map_or(0, |(year, ..)| year);
        let name = about.map(|a| a.name.clone()).filter(|n| !n.is_empty());
        Some(Card {
            seen,
            name: name.unwrap_or_else(|| person.name()),
            years: (year(person.birth), year(person.death)),
            relation: about.and_then(|a| a.relation.clone()),
            count: person.images.len(),
            does,
            proposed,
            images,
            can_create,
        })
    }

    /// The relatives who are people of the trace too: what is done for them is said on their own card.
    fn settle_kin(&self, cards: &mut [Card], said: &Said, known: &HashMap<usize, Handle>) {
        let ranks: HashMap<&Handle, usize> = (0..self.recording.people.len())
            .filter_map(|seen| Some((self.handle(seen)?, seen)))
            .collect();
        for card in cards {
            let Fate::Create { family, .. } = &mut card.does else {
                continue;
            };
            for relative in family {
                if !matches!(relative.kin, Kin::Offered(_) | Kin::Unsure) {
                    continue;
                }
                let theirs = relative.row.relative.as_ref().map(|r| &r.theirs);
                let Some(seen) = theirs.and_then(|h| ranks.get(h)) else {
                    continue;
                };
                relative.kin = match said.get(*seen) {
                    Some(Who::New) => Kin::Created,
                    Some(Who::Aside) => Kin::Aside,
                    _ if known.contains_key(seen) => Kin::Known,
                    _ => Kin::Ask(*seen),
                };
            }
        }
    }

    /// The record of a marriage comes with the marriage, on the card of the spouse to create: not a second time, out of its place, on the other spouse.
    fn drop_records_of_new_couples(&self, cards: &mut [Card]) {
        let with_new: HashSet<String> = cards
            .iter()
            .flat_map(|card| &card.images)
            .filter_map(|image| match image {
                Image::New(row) => self.checksum_of(row).map(str::to_owned),
                Image::Known(_) => None,
            })
            .collect();
        for card in cards {
            let seen = card.seen;
            card.images.retain(|image| {
                let Image::Known(planned) = image else {
                    return true;
                };
                let out_of_place = planned.place == Place::Person;
                let image = self.image(seen, planned.image).filter(|i| i.record);
                let checksum = image.and_then(|i| self.recording.checksum(i));
                !(out_of_place && checksum.is_some_and(|c| with_new.contains(c)))
            });
        }
    }
}

/// Who a person of the trace is, for Saga and for the user.
struct Is<'a> {
    known: Option<&'a Handle>,
    said: Option<&'a Who>,
}

/// Whether the user said that someone is nobody of the tree.
fn is_decided(who: Option<&Who>) -> bool {
    matches!(who, Some(Who::New | Who::Aside))
}

fn proposed_plain(mine: &DbGeneric, person: &Handle) -> Option<Proposed> {
    proposed(mine, person, Vec::new(), Vec::new())
}

fn proposed(
    mine: &DbGeneric,
    handle: &Handle,
    alike: Vec<Likeness>,
    other: Vec<Other>,
) -> Option<Proposed> {
    let person: Person = mine.get_from_handle(handle).ok()?;
    let name = saga_calc::display_name::displayer().display_format(&person, Name::FNLN);
    Some(Proposed {
        person: handle.clone(),
        name: name.unwrap_or_default().trim().to_owned(),
        years: years(mine, &person),
        saga_id: person.saga_id.unwrap_or_default(),
        alike,
        other,
    })
}

impl Plan {
    pub fn card(&self, seen: usize) -> Option<&Card> {
        self.people.iter().find(|card| card.seen == seen)
    }

    /// The people the user has to say something of.
    pub fn waiting(&self) -> impl Iterator<Item = &Card> {
        let people = self.people.iter();
        people.filter(|card| card.does == Fate::Ask)
    }

    /// Of them, those who look like nobody of the user's tree.
    pub fn like_nobody(&self) -> impl Iterator<Item = &Card> {
        self.waiting()
            .filter(|card| card.proposed.is_empty() && card.can_create)
    }

    /// Whether an image is to be added.
    pub fn takes(&self, ticks: &Ticks, seen: usize, image: &Image) -> bool {
        let tick = image.tick(seen);
        tick.is_some_and(|tick| {
            let changed = ticks.0.get(&tick);
            changed.copied().unwrap_or(image.is_ticked_at_first())
        })
    }

    /// Whether a fact of someone to create is kept: it is, unless the user said no.
    pub fn takes_row(&self, ticks: &Ticks, row: &Row) -> bool {
        row_tick(row).is_some_and(|tick| ticks.0.get(&tick).copied().unwrap_or(true))
    }

    /// Whether a relative who is not in the trace is created: only when the user says so.
    pub fn takes_person(&self, ticks: &Ticks, person: &Handle) -> bool {
        let tick = Tick::Person(person.clone());
        ticks.0.get(&tick).copied().unwrap_or(false)
    }

    /// What to create, from the trace read as a tree.
    fn created(&self, trace: &Trace, ticks: &Ticks) -> Choice {
        let mut choice = Choice::default();
        let mut offered: HashSet<&Handle> = HashSet::new();
        for card in &self.people {
            let Fate::Create { facts, family } = &card.does else {
                continue;
            };
            choice.people.extend(trace.handle(card.seen).cloned());
            let facts = facts.iter().filter(|row| self.takes_row(ticks, row));
            let images = card.images.iter().filter_map(|image| match image {
                Image::New(row) if self.takes(ticks, card.seen, image) => Some(row),
                _ => None,
            });
            let ids = facts.chain(images).filter_map(|row| match &row.offer {
                Offer::Take(id) => Some(id.clone()),
                _ => None,
            });
            choice.rows.extend(ids);
            offered.extend(family.iter().filter_map(|relative| match &relative.kin {
                Kin::Offered(person) if self.takes_person(ticks, person) => Some(person),
                _ => None,
            }));
        }
        let absent = self.comparison.absent.iter();
        for side in absent.filter(|side| offered.contains(&side.theirs)) {
            choice.people.insert(side.theirs.clone());
            let rows = side.rows.iter().filter(|row| !row.category.is_family());
            choice.rows.extend(rows.filter_map(|row| match &row.offer {
                Offer::Take(id) => Some(id.clone()),
                _ => None,
            }));
        }
        choice
    }

    /// The images for people of the user's tree.
    fn images(&self, ticks: &Ticks) -> Vec<images::Choice> {
        let mut choices = Vec::new();
        for card in &self.people {
            let Fate::Enrich(person) = &card.does else {
                continue;
            };
            for image in &card.images {
                if let Image::Known(planned) = image
                    && self.takes(ticks, card.seen, image)
                {
                    choices.push(images::Choice {
                        seen: card.seen,
                        person: person.person.clone(),
                        image: planned.clone(),
                    });
                }
            }
        }
        choices
    }

    /// What [`add`] would add.
    pub fn totals(&self, trace: &Trace, ticks: &Ticks) -> Totals {
        let created = self.created(trace, ticks);
        let of_new = created.rows.iter();
        let of_new = of_new.filter(|(_, part)| matches!(part, Part::Media(_)));
        Totals {
            people: created.people.len(),
            images: of_new.count() + self.images(ticks).len(),
        }
    }
}

/// What [`add`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    pub totals: Totals,
    /// The people of the trace created, by their rank, with their handle in the user's tree.
    pub created: Vec<(usize, Handle)>,
    /// The name of the transaction.
    pub name: String,
}

/// Create the people the user said to create, linked to their family, and add the images ticked, in one transaction; `None` when there is nothing to add.
pub fn add(
    db: &mut DbGeneric,
    trace: &Trace,
    plan: &Plan,
    ticks: &Ticks,
) -> Result<Option<Imported>, SaveError> {
    let paths = MediaPaths::of(db);
    let choices = plan.images(ticks);
    let written = images::prepare(&paths, &trace.recording, &choices)?;
    let choice = plan.created(trace, ticks);
    let created = match &trace.theirs {
        Some(theirs) => Prepared::new(db, theirs, &plan.comparison, &choice, &trace.owner)?,
        None => None,
    };
    if created.is_none() && written.count() == 0 {
        return Ok(None);
    }
    let mut totals = Totals {
        people: 0,
        images: written.count(),
    };
    let name = tr("Import a trace");
    let people = with_files(db, &name, |db, trans| {
        // An image on someone known and on someone new is one media object.
        let by_file = written.add(db, trans)?;
        let Some(created) = created else {
            return Ok(HashMap::new());
        };
        let taken = created.add(db, trans, by_file)?;
        totals.people = taken.added.people;
        totals.images += taken.added.images;
        for (theirs, media) in &taken.media {
            if trace.is_record(theirs) {
                let mut media: Media = db.get_from_handle(media)?;
                if let Some(tag) = ensure_record_tag(db, trans)?
                    && !media.get_tag_list().contains(&tag)
                {
                    media.add_tag(tag);
                    db.commit(&mut media, trans, None);
                }
            }
        }
        Ok(taken.people)
    })?;
    let new = plan
        .people
        .iter()
        .filter(|c| matches!(c.does, Fate::Create { .. }));
    let new =
        new.filter_map(|card| Some((card.seen, people.get(trace.handle(card.seen)?)?.clone())));
    Ok(Some(Imported {
        totals,
        created: new.collect(),
        name,
    }))
}

impl Trace {
    /// Whether a media object of `theirs` is the image of a record.
    fn is_record(&self, media: &Handle) -> bool {
        let checksum = self.theirs.as_ref().and_then(|t| t.checksum(media));
        let mut images = self.recording.people.iter().flat_map(|p| &p.images);
        checksum.is_some() && images.any(|i| i.record && self.recording.checksum(i) == checksum)
    }
}
