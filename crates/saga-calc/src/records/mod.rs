//! How far the records of a person have been found and kept: Saga's own (`port/notes.md`, "Records to find"; the user's design of 2026-12-28), Gramps has nothing like it.
//!
//! Three records are expected of a person: the birth or the baptism, each marriage, and the death or the burial unless they may be alive. Each reaches a [`Level`], and the tree keeps the one from which the user calls a record complete ([`wanted`]). The lights of the people ([`crate::sourcing`]), the score and the lists of what is left to do ([`score`], [`list`]) all follow it, and [`search`] reads where the user has looked.

pub mod list;
pub mod score;
pub mod search;

use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::event::Event;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::mediaref::MediaRef;
use saga_model::notetype::NoteType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::srcattribute::SrcAttribute;

use crate::ReadDb;
use crate::remotemedia::is_remote;
use crate::sourcing::{Vital, vital_events};
use crate::tool::comparetrees::cites_a_tree;
use crate::utils_db::get_marriage_or_fallback;
use crate::websearch::searchable;

/// The key of the wanted level among the settings of a tree.
pub const LEVEL_KEY: &str = saga_db::changes::RECORD_LEVEL_KEY;

/// How far a record has got; each level holds the ones before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Level {
    /// The event has a citation of its record ([`is_record`]).
    #[default]
    Sourced,
    /// And an image of it is kept on this computer, not only at a web address.
    Image,
    /// And it is transcribed.
    Transcribed,
    /// And the user says that everyone it names is identified: Saga cannot know it.
    People,
}

impl Level {
    pub const ALL: [Level; 4] = [
        Level::Sourced,
        Level::Image,
        Level::Transcribed,
        Level::People,
    ];

    /// The word the settings of a tree keep.
    pub fn key(self) -> &'static str {
        match self {
            Level::Sourced => "sourced",
            Level::Image => "image",
            Level::Transcribed => "transcribed",
            Level::People => "people",
        }
    }

    pub fn from_key(key: &str) -> Option<Level> {
        Level::ALL.into_iter().find(|level| level.key() == key)
    }

    /// The level after this one.
    pub fn next(self) -> Option<Level> {
        Level::ALL.into_iter().find(|level| *level > self)
    }
}

/// The level from which a record is complete in this tree.
pub fn wanted(db: &dyn ReadDb) -> Level {
    db.tree_setting(LEVEL_KEY)
        .as_str()
        .and_then(Level::from_key)
        .unwrap_or_default()
}

/// Which record of a life.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Act {
    /// The birth, or the baptism.
    Birth,
    Marriage,
    /// The death, or the burial.
    Death,
}

/// A text Saga writes in the tree and reads again: in English and in French, so that a tree is read whatever the language it was written in.
pub struct Word {
    pub en: &'static str,
    pub fr: &'static str,
}

impl Word {
    pub fn is(&self, text: &str) -> bool {
        let text = text.trim().to_lowercase();
        text == self.en.to_lowercase() || text == self.fr.to_lowercase()
    }
}

/// The attribute of a citation whose record names only people who are identified.
pub const PEOPLE_IDENTIFIED: Word = Word {
    en: "People identified",
    fr: "Personnes identifiées",
};

/// The attribute of a citation that does without a level; its value says which ([`level_word`]).
pub const NOT_NEEDED: Word = Word {
    en: "Not needed",
    fr: "Pas nécessaire",
};

/// The attribute of an event that cites the citations that are not its record, only a mention of it ([`says_of_citation`]); its value says which record ([`search::title_word`]). The marriage record that tells a birth is still the record of the marriage, and a death record that tells another death is still the record of its own. On a citation, where it was written until the 2nd of January 2027, it is about all its events of that kind.
pub const NOT_THE_RECORD: Word = Word {
    en: "Not the record",
    fr: "Pas l'acte",
};

/// The attribute that says the citation is the record, where Saga would think it is not; same places, same value.
pub const THE_RECORD: Word = Word {
    en: "Is the record",
    fr: "C'est l'acte",
};

fn mark<A: AttributeRoot>(attribute: &A) -> Option<bool> {
    let kind = attribute.get_type().xml_str();
    match () {
        () if NOT_THE_RECORD.is(&kind) => Some(false),
        () if THE_RECORD.is(&kind) => Some(true),
        () => None,
    }
}

/// Whether an attribute of a citation says that it is, or is not, the record of `act`.
fn says_record(attribute: &SrcAttribute, act: Act) -> Option<bool> {
    mark(attribute).filter(|_| search::title_word(act).is(attribute.get_value()))
}

/// Whether an attribute of an event is a mark of Saga about its citations, which the pages show as a box and not as an attribute.
pub fn is_record_mark(attribute: &Attribute) -> bool {
    let acts = [Act::Birth, Act::Marriage, Act::Death];
    let is_act = |act| search::title_word(act).is(attribute.get_value());
    mark(attribute).is_some() && acts.into_iter().any(is_act)
}

/// The attributes of an event, without the marks of Saga.
pub fn event_attributes(event: &Event) -> impl Iterator<Item = &Attribute> {
    event.attribute_list.iter().filter(|a| !is_record_mark(a))
}

/// What an event says of one of its citations. Two marks that disagree, here or on the citation, come from a merge: the record is then still to be found, never found by mistake. The act of the mark is not looked at: the type of the event may have been corrected since.
fn says_of_citation(event: &Event, citation: &Citation) -> Option<bool> {
    let handle = citation.handle.as_ref()?;
    let marks = event.attribute_list.iter().filter(|a| is_record_mark(a));
    marks
        .filter(|a| a.citation_list.contains(handle))
        .filter_map(mark)
        .min()
}

/// Whether a citation of `event` is its record, and not another source about it: as the event says, else as the citation says of all its events of that kind, else unless it is of someone else's tree.
pub fn is_record(db: &dyn ReadDb, event: &Event, citation: &Citation, act: Act) -> bool {
    let of_all = || {
        let attributes = citation.attribute_list.iter();
        attributes.filter_map(|a| says_record(a, act)).min()
    };
    says_of_citation(event, citation)
        .or_else(of_all)
        .unwrap_or_else(|| !cites_a_tree(db, citation))
}

/// The first citation of an event that is its record: where its images go.
pub fn first_record(db: &dyn ReadDb, event: &Event) -> Option<Handle> {
    let act = act_of(&event.r#type);
    let mut citations = event.citation_list.iter();
    let record = citations.find(|h| {
        db.get_citation_from_handle(h).is_ok_and(|c| match act {
            Some(act) => is_record(db, event, &c, act),
            None => !cites_a_tree(db, &c),
        })
    });
    record.cloned()
}

/// Take out of the marks of an event the citations it does not have any more, and the marks left without any.
pub fn tidy_record_marks(event: &mut Event) {
    let kept = &event.citation_list;
    event.attribute_list.retain_mut(|attribute| {
        if !is_record_mark(attribute) || attribute.citation_list.is_empty() {
            return true;
        }
        attribute.citation_list.retain(|h| kept.contains(h));
        !attribute.citation_list.is_empty()
    });
}

/// The record an event of this type is about.
pub fn act_of(kind: &EventType) -> Option<Act> {
    match kind.value() {
        EventType::BIRTH => Some(Act::Birth),
        EventType::MARRIAGE => Some(Act::Marriage),
        EventType::DEATH => Some(Act::Death),
        _ if kind.is_birth_fallback() => Some(Act::Birth),
        _ if kind.is_death_fallback() => Some(Act::Death),
        _ if kind.is_marriage_fallback() => Some(Act::Marriage),
        _ => None,
    }
}

/// The value of [`NOT_NEEDED`] for a level.
pub fn level_word(level: Level) -> Word {
    match level {
        Level::Sourced => Word {
            en: "Source",
            fr: "Source",
        },
        Level::Image => Word {
            en: "Image",
            fr: "Image",
        },
        Level::Transcribed => Word {
            en: "Transcription",
            fr: "Transcription",
        },
        Level::People => Word {
            en: "People named",
            fr: "Personnes citées",
        },
    }
}

/// Whether an attribute says that a citation does without `level`, or has it.
pub fn grants(attribute: &SrcAttribute, level: Level) -> bool {
    let kind = attribute.get_type().xml_str();
    (NOT_NEEDED.is(&kind) && level_word(level).is(attribute.get_value()))
        || (level == Level::People && PEOPLE_IDENTIFIED.is(&kind))
}

/// A record expected of a person, and the events of the tree it is about.
#[derive(Debug, Clone)]
pub struct Expected {
    pub act: Act,
    /// The family of a marriage.
    pub family: Option<Handle>,
    /// The birth then the baptism, the death then the burial; none when the tree has nothing yet.
    pub events: Vec<Event>,
}

/// How far a record has got, and by which citation.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reached {
    /// `None` without its record.
    pub level: Option<Level>,
    /// It has a source that is not the record.
    pub other: bool,
    /// The event and the citation that got the furthest.
    pub event: Option<Handle>,
    pub citation: Option<Handle>,
}

impl Expected {
    /// How far it has got, looking no further than `most`: the lights of a long list only read what they need.
    pub fn reached(&self, db: &dyn ReadDb, most: Level) -> Reached {
        let mut best = Reached {
            event: self.events.first().and_then(|event| event.handle.clone()),
            ..Reached::default()
        };
        for event in &self.events {
            for handle in &event.citation_list {
                if best.level.is_some_and(|known| known >= most) {
                    return best;
                }
                // What cannot be read counts as a source, as before.
                let citation = db.get_citation_from_handle(handle).ok();
                if let Some(citation) = &citation
                    && !is_record(db, event, citation, self.act)
                {
                    best.other = true;
                    continue;
                }
                let level = citation.map_or(Level::Sourced, |citation| {
                    citation_level(db, event, &citation, most)
                });
                if best.level.is_none_or(|known| level > known) {
                    best.level = Some(level);
                    best.event = event.handle.clone();
                    best.citation = Some(handle.clone());
                }
            }
        }
        best
    }
}

fn citation_level(db: &dyn ReadDb, event: &Event, citation: &Citation, most: Level) -> Level {
    let mut level = Level::Sourced;
    while let Some(next) = level.next().filter(|next| *next <= most) {
        let has = citation.attribute_list.iter().any(|a| grants(a, next))
            || match next {
                Level::Image => has_image(db, event, citation),
                Level::Transcribed => has_transcription(db, event, citation),
                Level::Sourced | Level::People => false,
            };
        if !has {
            break;
        }
        level = next;
    }
    level
}

/// The media of a record: those of its citation, and those the user put on the event itself.
fn media<'a>(event: &'a Event, citation: &'a Citation) -> impl Iterator<Item = &'a str> {
    citation
        .media_list
        .iter()
        .chain(&event.media_list)
        .filter_map(|r: &MediaRef| r.r#ref.as_deref())
}

fn has_image(db: &dyn ReadDb, event: &Event, citation: &Citation) -> bool {
    media(event, citation)
        .filter_map(|handle| db.get_media_from_handle(handle).ok())
        .any(|media| !media.path.is_empty() && !is_remote(&media.path))
}

/// A note of type Transcript on the citation, or on an image that shows no other record: the text of an image with several records may be another's.
fn has_transcription(db: &dyn ReadDb, event: &Event, citation: &Citation) -> bool {
    let transcript = |notes: &[Handle]| {
        notes
            .iter()
            .filter_map(|handle| db.get_note_from_handle(handle).ok())
            .any(|note| note.get_type().value() == NoteType::TRANSCRIPT)
    };
    transcript(&citation.note_list)
        || media(event, citation)
            .filter(|handle| {
                db.get_media_from_handle(handle)
                    .is_ok_and(|media| transcript(&media.note_list))
            })
            .any(|handle| {
                let mut records = db.find_backlink_handles(handle, Some(&["Citation"]));
                records.sort();
                records.dedup();
                records.len() <= 1
            })
}

/// Whether a record of marriage is expected of a couple: not of one the tree says unmarried, unless it has a marriage all the same.
fn marriage(db: &dyn ReadDb, handle: &str, family: &Family) -> Option<Expected> {
    let event = get_marriage_or_fallback(db, family, None)
        .ok()
        .flatten()
        .map(|found| found.event);
    let couple = family.father_handle.is_some() && family.mother_handle.is_some();
    let expected = couple && family.r#type.value() != FamilyRelType::UNMARRIED;
    (event.is_some() || expected).then(|| Expected {
        act: Act::Marriage,
        family: Some(handle.to_owned()),
        events: event.into_iter().collect(),
    })
}

/// The records expected of a person: the birth, the marriages, the death.
pub fn expected(db: &dyn ReadDb, person: &Person) -> Vec<Expected> {
    let (mut birth, mut death) = (Vec::new(), Vec::new());
    for (vital, event) in vital_events(db, person) {
        match vital {
            Vital::Birth | Vital::Baptism => birth.push(event),
            Vital::Death | Vital::Burial => death.push(event),
            Vital::Marriage => {}
        }
    }
    let mut records = vec![Expected {
        act: Act::Birth,
        family: None,
        events: birth,
    }];
    for handle in &person.family_list {
        if let Ok(family) = db.get_family_from_handle(handle) {
            records.extend(marriage(db, handle, &family));
        }
    }
    if !death.is_empty() || searchable(db, person) {
        records.push(Expected {
            act: Act::Death,
            family: None,
            events: death,
        });
    }
    records
}
