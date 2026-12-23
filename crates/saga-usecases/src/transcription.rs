//! The transcription of a record's image, kept as a note of type Transcript of the media object, and what the tree knows of the record before it is read: a Saga addition (`port/plans/transcribe.md`, `port/notes.md`, M9). Gramps has the type of note, not the reading.

use saga_calc::ReadDb;
use saga_calc::display_name;
use saga_calc::display_place;
use saga_calc::tool::duplicaterecords::{Subject, subjects};
use saga_db::generic::DbGeneric;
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
    let year = event.date().get_year();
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

/// The transcription of a media object: its first note of type Transcript.
pub fn transcript(db: &dyn ReadDb, media: &str) -> Option<Note> {
    let media = db.get_media_from_handle(media).ok()?;
    media
        .get_note_list()
        .iter()
        .filter_map(|handle| db.get_note_from_handle(handle).ok())
        .find(|note| note.get_type().value() == NoteType::TRANSCRIPT)
}

/// Keep `text` as the transcription of a media object: in the note [`transcript`] gives when there is one, else in a new note of type Transcript; one transaction. Nothing changes for the same text; an empty one is refused, as `EditNote` does.
pub fn keep(db: &mut DbGeneric, media: &str, text: &str) -> Saved {
    keep_all(db, &[(media.to_owned(), text.to_owned())])
}

/// Keep the text of each image of a record as [`keep`] does, all in one transaction. An image whose text is empty keeps the note it has; no text at all is refused.
pub fn keep_all(db: &mut DbGeneric, texts: &[(Handle, String)]) -> Saved {
    let texts: Vec<(&str, &str)> = texts
        .iter()
        .map(|(media, text)| (media.as_str(), text.trim()))
        .filter(|(_, text)| !text.is_empty())
        .collect();
    if texts.is_empty() {
        return Err(SaveError::Dialog {
            title: tr("Cannot save note"),
            text: tr("No data exists for this note. Please enter data or cancel the edit."),
        });
    }
    let mut changed = Vec::new();
    let mut added = Vec::new();
    for (media, text) in texts {
        if let Some(mut note) = transcript(db, media) {
            if note.get() != text {
                note.set(text);
                changed.push(note);
            }
        } else if let Ok(owner) = db.get_media_from_handle(media) {
            let mut note = Note::new(text);
            note.set_type(NoteType::Transcript);
            added.push((owner, note));
        }
    }
    let msg = match (changed.is_empty(), added.is_empty()) {
        (true, true) => return Ok(None),
        (false, _) => tr("Edit Note"),
        (true, false) => tr("Add Note"),
    };
    db.with_txn(&msg, |db, trans| {
        for note in &mut changed {
            db.commit_note(note, trans, None);
        }
        for (owner, note) in &mut added {
            db.add_note(note, trans, true)?;
            if let Some(handle) = note.handle.clone() {
                owner.add_note(handle);
            }
            db.commit_media(owner, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}
