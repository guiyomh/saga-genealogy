//! "Tidy the transcriptions": those kept on the images, as Saga did before, moved to the records they are of. A Saga addition (`port/notes.md`): nothing moves unless the user says so, no text is written over another, and the whole is one transaction.

use saga_db::generic::{DbError, DbGeneric};
use saga_db::txn::DbTxn;
use saga_model::baseobj::Handle;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;

use crate::edit::Saved;
use crate::i18n::tr;
use crate::transcription::{self, Holder, joined, of_citation, put, records_on, translation_note};

/// The text of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageText {
    pub media: Handle,
    pub title: String,
    pub text: String,
}

/// What is known of the record a text is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Case {
    /// The image shows one record, and the text is all of it: nothing to check.
    One,
    /// The record is on several images: their texts come one after the other, in the order of the views.
    SeveralImages,
    /// The image shows several records: the user says which one the text is of.
    SeveralRecords,
    /// The record has a transcription already: the text of the image would come after it.
    Both,
}

/// Texts to move together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub case: Case,
    /// The texts of the images, in the order of the views.
    pub texts: Vec<ImageText>,
    /// The records they may be of, each with the transcription it has.
    pub records: Vec<(Handle, Option<String>)>,
}

/// What there is to tidy.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plan {
    pub found: Vec<Found>,
    /// The texts that stay on their image, which no citation refers to.
    pub staying: usize,
}

/// The texts of these images are of this record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    pub media: Vec<Handle>,
    pub citation: Handle,
}

/// The notes of type Transcript of a media object, with their texts.
pub(crate) fn notes_of(db: &DbGeneric, media: &str) -> Vec<(Handle, String)> {
    let Ok(media) = db.get_media_from_handle(media) else {
        return Vec::new();
    };
    media
        .get_note_list()
        .iter()
        .filter_map(|handle| {
            let note = db.get_note_from_handle(handle).ok()?;
            let transcript = note.get_type().value() == NoteType::TRANSCRIPT;
            transcript.then(|| (handle.clone(), note.get()))
        })
        .collect()
}

/// The place of an image among those of a record.
fn place(db: &DbGeneric, citation: &str, media: &str) -> usize {
    db.get_citation_from_handle(citation)
        .ok()
        .and_then(|citation| {
            let mut images = citation.media_list.iter();
            images.position(|r| r.r#ref.as_deref() == Some(media))
        })
        .unwrap_or(usize::MAX)
}

/// The transcriptions still on the images, and the records they may be of.
pub fn plan(db: &DbGeneric) -> Plan {
    let mut plan = Plan::default();
    for media in db.iter_media().filter_map(Result::ok) {
        let Some(handle) = media.handle else {
            continue;
        };
        let texts: Vec<String> = notes_of(db, &handle).into_iter().map(|(_, t)| t).collect();
        if texts.is_empty() {
            continue;
        }
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let text = ImageText {
            media: handle.clone(),
            title: media.desc,
            text: joined(&texts),
        };
        let records = records_on(db, &handle);
        if records.is_empty() {
            plan.staying += 1;
            continue;
        }
        // The other images of a record that is alone on them.
        if let [record] = records.as_slice()
            && let Some(found) = plan.found.iter_mut().find(|found| {
                found.case != Case::SeveralRecords && found.records.iter().any(|(r, _)| r == record)
            })
        {
            found.texts.push(text);
            continue;
        }
        let records: Vec<_> = records
            .into_iter()
            .map(|record| {
                let own = of_citation(db, &record).map(|note| note.get());
                (record, own)
            })
            .collect();
        let case = match records.as_slice() {
            [(_, None)] => Case::One,
            [_] => Case::Both,
            _ => Case::SeveralRecords,
        };
        plan.found.push(Found {
            case,
            texts: vec![text],
            records,
        });
    }
    for found in &mut plan.found {
        if let [(record, _)] = found.records.as_slice() {
            found.texts.sort_by_key(|t| place(db, record, &t.media));
        }
        if found.case == Case::One && found.texts.len() > 1 {
            found.case = Case::SeveralImages;
        }
    }
    // What needs an answer first, then what is ready.
    plan.found.sort_by_key(|found| match found.case {
        Case::SeveralRecords => 0,
        Case::Both => 1,
        Case::SeveralImages => 2,
        Case::One => 3,
    });
    plan
}

/// The transcription a record would have: the one it has, then the texts that are not in it yet.
pub fn result(before: Option<&str>, texts: &[&str]) -> String {
    let mut all: Vec<&str> = before.into_iter().collect();
    for text in texts {
        if !all.iter().any(|there| there.contains(text.trim())) {
            all.push(text);
        }
    }
    joined(&all)
}

/// Move the texts to their records, in one transaction. A move whose record or image has changed since is made with what the tree has now, or left out when the image no longer shows the record.
pub fn apply(db: &mut DbGeneric, moves: &[Move]) -> Saved {
    // The images of a record may come from several moves: one text for all of them.
    let mut records: Vec<(Handle, Vec<Handle>)> = Vec::new();
    for one in moves {
        let at = records.iter().position(|(c, _)| *c == one.citation);
        let at = at.unwrap_or_else(|| {
            records.push((one.citation.clone(), Vec::new()));
            records.len() - 1
        });
        for media in &one.media {
            if records_on(db, media).contains(&one.citation) && !records[at].1.contains(media) {
                records[at].1.push(media.clone());
            }
        }
    }
    for (citation, media) in &mut records {
        media.retain(|media| !notes_of(db, media).is_empty());
        media.sort_by_key(|media| place(db, citation, media));
    }
    records.retain(|(_, media)| !media.is_empty());
    if records.is_empty() {
        return Ok(None);
    }
    let msg = tr("Tidy the transcriptions");
    db.with_txn(&msg, |db, trans| {
        for (citation, media) in &records {
            move_texts(db, trans, citation, media)?;
        }
        Ok(Some(msg.clone()))
    })
}

/// Put the texts of these images on this record, in the caller's transaction.
pub(crate) fn move_texts(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    citation: &str,
    media: &[Handle],
) -> Result<(), DbError> {
    let mut notes = Vec::new();
    for handle in media {
        let own = notes_of(db, handle);
        let mut owner = db.get_media_from_handle(handle)?;
        let mut record = db.get_citation_from_handle(citation)?;
        // The translation goes with its text, unless the record has one.
        let translated = translation_note(db, &owner.note_list).and_then(|note| note.handle);
        let translated = translated.filter(|_| translation_note(db, &record.note_list).is_none());
        if let Some(note) = &translated {
            record.add_note(note.clone());
            db.commit_citation(&mut record, trans, None);
        }
        let moved = |note: &Handle| {
            own.iter().any(|(handle, _)| handle == note) || translated.as_ref() == Some(note)
        };
        owner.note_list.retain(|note| !moved(note));
        db.commit_media(&mut owner, trans, None);
        notes.extend(own);
    }
    let before = of_citation(db, citation);
    // The only text of the record: its note itself, with its styles.
    if let ([(note, _)], None) = (notes.as_slice(), &before) {
        let mut owner = db.get_citation_from_handle(citation)?;
        owner.add_note(note.clone());
        db.commit_citation(&mut owner, trans, None);
        return Ok(());
    }
    let texts: Vec<&str> = notes.iter().map(|(_, text)| text.as_str()).collect();
    // The texts of the images come after that of the record, not after its translation.
    let holder = Holder::Citation(citation.to_owned());
    let own = transcription::text(db, &holder);
    let text = result(own.as_ref().map(|own| own.original.as_str()), &texts);
    let translation = own.and_then(|own| own.translation);
    let translation = match translation {
        Some(translation) => translation,
        // One that a text of an image brought.
        None => {
            let notes = db.get_citation_from_handle(citation)?.note_list;
            translation_note(db, &notes).map_or_else(String::new, |note| note.get())
        }
    };
    put(db, trans, &holder, before, &text, &translation)?;
    for (note, _) in notes {
        // Its text is with the record now; one that something else uses stays.
        if db.has_note_handle(&note) && db.find_backlink_handles(&note, None).is_empty() {
            db.remove_note(&note, trans);
        }
    }
    Ok(())
}
