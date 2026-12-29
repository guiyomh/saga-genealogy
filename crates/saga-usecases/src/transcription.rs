//! The transcription of a record, kept as a note of type Transcript of its citation: an image may show several records, and a record may spread over several images. Only an image no citation refers to has its transcription on the media object ([`crate::tidy_transcriptions`] moves those of before). And what the tree knows of the record before it is read: a Saga addition (`port/plans/transcribe.md`, `port/notes.md`, M9). Gramps has the type of note, not the reading.

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_calc::display_place;
use saga_calc::recordnumber;
use saga_calc::tool::comparetrees::cites_a_tree;
use saga_calc::tool::duplicaterecords::{Subject, subjects};
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbError, DbGeneric};
use saga_db::txn::DbTxn;
use saga_model::SagaType;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::name::Name;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;

use crate::edit::{SaveError, Saved};
use crate::i18n::tr;

/// The most people named to the model: a view cited by many records would give it names that are not on the one it reads.
const MOST_PEOPLE: usize = 4;

/// What the tree knows of a record, in words for the model. The user sees it and may change it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Known {
    /// The kind of the record, its place and its year: "Birth, Villeneuve, Yonne, 1850".
    pub record: String,
    /// The people and their parents, apart: the model may copy them instead of reading.
    pub people: String,
}

/// What the tree knows of the record a media object shows: from the events, the people and the families that have the media object, or a citation that has it.
pub fn known(db: &DbGeneric, media: &str) -> Known {
    // `subjects` reads what uses an object, whatever its class: here the media object, then its citations.
    let direct = subjects(db, media);
    let cited: Vec<_> = direct
        .iter()
        .filter(|s| s.class == "Citation")
        .flat_map(|s| subjects(db, &s.handle))
        .collect();
    of_subjects(db, cited.into_iter().chain(direct))
}

/// What the tree knows of the record of one citation: another record on the same image is left out.
pub fn known_of_citation(db: &DbGeneric, citation: &str) -> Known {
    of_subjects(db, subjects(db, citation).into_iter())
}

fn of_subjects(db: &DbGeneric, subjects: impl Iterator<Item = Subject>) -> Known {
    let mut events: Vec<Handle> = Vec::new();
    let mut people: Vec<Handle> = Vec::new();
    let add = |list: &mut Vec<Handle>, handle: Handle| {
        if !list.contains(&handle) {
            list.push(handle);
        }
    };
    for subject in subjects {
        for (person, _) in subject.people {
            add(&mut people, person);
        }
        if subject.class == "Event" {
            add(&mut events, subject.handle);
        }
    }
    Known {
        // Several events are several records, or several facts of one: which one is framed is not known.
        record: match events.as_slice() {
            [event] => record(db, event),
            _ => String::new(),
        },
        people: if people.len() <= MOST_PEOPLE {
            people
                .iter()
                .filter_map(|handle| with_parents(db, handle))
                .collect::<Vec<_>>()
                .join("; ")
        } else {
            String::new()
        },
    }
}

fn record(db: &DbGeneric, event: &str) -> String {
    let Ok(event) = db.get_event_from_handle(event) else {
        return String::new();
    };
    let place = display_place::displayer()
        .display_event(db, Some(&event), 0)
        .unwrap_or_default();
    let year = saga_calc::civil_year(event.date());
    let year = if year == 0 {
        String::new()
    } else {
        year.to_string()
    };
    [event.r#type.to_string(), place, year]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

/// A person's name, given name first.
fn name(db: &DbGeneric, person: &str) -> Option<String> {
    let person = db.get_person_from_handle(person).ok()?;
    display_name::displayer()
        .display_format(&person, Name::FNLN)
        .ok()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
}

/// "Jean Martin, child of Pierre Martin and Anne Durand".
fn with_parents(db: &DbGeneric, handle: &str) -> Option<String> {
    let own = name(db, handle)?;
    let person = db.get_person_from_handle(handle).ok()?;
    let parents: Vec<String> = person
        .get_main_parents_family_handle()
        .and_then(|family| db.get_family_from_handle(family).ok())
        .map(|family| [family.father_handle, family.mother_handle])
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|parent| name(db, &parent))
        .collect();
    Some(match parents.as_slice() {
        [] => own,
        [one] => tr("%(person)s, child of %(parent)s")
            .replace("%(person)s", &own)
            .replace("%(parent)s", one),
        [father, mother, ..] => tr("%(person)s, child of %(father)s and %(mother)s")
            .replace("%(person)s", &own)
            .replace("%(father)s", father)
            .replace("%(mother)s", mother),
    })
}

/// Where a transcription is kept.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Holder {
    /// The record: its text over all its images.
    Citation(Handle),
    /// An image no citation refers to.
    Media(Handle),
}

/// The first note of type Transcript of a list.
fn first(db: &dyn ReadDb, notes: &[Handle]) -> Option<Note> {
    notes
        .iter()
        .filter_map(|handle| db.get_note_from_handle(handle).ok())
        .find(|note| note.get_type().value() == NoteType::TRANSCRIPT)
}

/// The transcription kept on a media object: its first note of type Transcript. That of a record is on its citation ([`of_citation`]).
pub fn transcript(db: &dyn ReadDb, media: &str) -> Option<Note> {
    first(db, db.get_media_from_handle(media).ok()?.get_note_list())
}

/// The transcription of the record of a citation: its first note of type Transcript.
pub fn of_citation(db: &dyn ReadDb, citation: &str) -> Option<Note> {
    let citation = db.get_citation_from_handle(citation).ok()?;
    first(db, citation.get_note_list())
}

/// The transcription kept in a place.
pub fn kept(db: &dyn ReadDb, holder: &Holder) -> Option<Note> {
    match holder {
        Holder::Citation(citation) => of_citation(db, citation),
        Holder::Media(media) => transcript(db, media),
    }
}

/// The records an image shows: the citations that have it among their media, in the order of their pages. The citation of someone else's tree is not of a record.
pub fn records_on(db: &dyn ReadDb, media: &str) -> Vec<Handle> {
    let mut records: Vec<_> = db
        .find_backlink_handles(media, Some(&["Citation"]))
        .into_iter()
        .filter_map(|(_, handle)| {
            let citation = db.get_citation_from_handle(&handle).ok()?;
            let mut own = citation.media_list.iter();
            let has = own.any(|r| r.r#ref.as_deref() == Some(media));
            // "acte n° 10" comes after "acte n° 9".
            let number = recordnumber::split(&citation.page).number;
            let digits: String = number
                .iter()
                .flat_map(|n| n.chars())
                .take_while(char::is_ascii_digit)
                .collect();
            let order = digits.parse::<u64>().unwrap_or(u64::MAX);
            (has && !cites_a_tree(db, &citation)).then_some((order, citation.page, handle))
        })
        .collect();
    records.sort();
    records.dedup();
    records.into_iter().map(|(_, _, handle)| handle).collect()
}

/// Where the transcription of an image is kept: on its record, on itself when it has none, and `None` when it shows several records and one must be chosen.
pub fn holder_of(db: &DbGeneric, media: &str) -> Option<Holder> {
    match records_on(db, media).as_slice() {
        [] => Some(Holder::Media(media.to_owned())),
        [citation] => Some(Holder::Citation(citation.clone())),
        _ => None,
    }
}

/// Whether an image has a text still to write: that of one of its records, or its own when it has none. The text on the image counts for its only record, not for one of several.
pub fn is_missing(db: &dyn ReadDb, media: &str) -> bool {
    let own = || transcript(db, media).is_none();
    match records_on(db, media).as_slice() {
        [] => own(),
        [citation] => of_citation(db, citation).is_none() && own(),
        records => records.iter().any(|c| of_citation(db, c).is_none()),
    }
}

fn no_text() -> SaveError {
    SaveError::Dialog {
        title: tr("Cannot save note"),
        text: tr("No data exists for this note. Please enter data or cancel the edit."),
    }
}

/// Keep `text` as the transcription of `holder`: in the note [`kept`] gives when there is one, else in a new note of type Transcript; one transaction. Nothing changes for the same text; an empty one is refused, as `EditNote` does.
pub fn keep(db: &mut DbGeneric, holder: &Holder, text: &str) -> Saved {
    let text = text.trim();
    if text.is_empty() {
        return Err(no_text());
    }
    if let Some(mut note) = kept(db, holder) {
        if note.get() == text {
            return Ok(None);
        }
        note.set(text);
        let msg = tr("Edit Note");
        return db.with_txn(&msg, |db, trans| {
            db.commit_note(&mut note, trans, None);
            Ok(Some(msg.clone()))
        });
    }
    let there = match holder {
        Holder::Citation(handle) => db.has_handle(ObjKey::Citation, handle),
        Holder::Media(handle) => db.has_handle(ObjKey::Media, handle),
    };
    if !there {
        return Ok(None);
    }
    let msg = tr("Add Note");
    db.with_txn(&msg, |db, trans| {
        write(db, trans, holder, text)?;
        Ok(Some(msg.clone()))
    })
}

/// Add a new transcription to `holder`.
pub(crate) fn write(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    holder: &Holder,
    text: &str,
) -> Result<(), DbError> {
    let mut note = Note::new(text);
    note.set_type(NoteType::Transcript);
    let note = db.add_note(&mut note, trans, true)?;
    match holder {
        Holder::Citation(handle) => {
            let mut citation = db.get_citation_from_handle(handle)?;
            citation.add_note(note);
            db.commit_citation(&mut citation, trans, None);
        }
        Holder::Media(handle) => {
            let mut media = db.get_media_from_handle(handle)?;
            media.add_note(note);
            db.commit_media(&mut media, trans, None);
        }
    }
    Ok(())
}

/// Texts one after the other, those of the images of a record.
pub(crate) fn joined(texts: &[&str]) -> String {
    let texts = texts.iter().map(|text| text.trim());
    let texts: Vec<&str> = texts.filter(|text| !text.is_empty()).collect();
    texts.join("\n\n")
}

/// Keep what was read on the images of a record as its transcription, one text for all of them. The text of every image takes the place of the one before; that of some of them only is added after it, so that nothing is lost.
pub fn keep_read(db: &mut DbGeneric, citation: &str, texts: &[String]) -> Saved {
    let holder = Holder::Citation(citation.to_owned());
    let texts: Vec<&str> = texts.iter().map(|text| text.trim()).collect();
    let read = texts.iter().filter(|text| !text.is_empty()).count();
    let images = db
        .get_citation_from_handle(citation)
        .map_or(0, |citation| citation.media_list.len());
    let new = joined(&texts);
    let text = match of_citation(db, citation) {
        Some(before) if read < images && !new.is_empty() => {
            let before = before.get();
            if before.contains(&new) {
                return Ok(None);
            }
            joined(&[&before, &new])
        }
        _ => new,
    };
    keep(db, &holder, &text)
}
