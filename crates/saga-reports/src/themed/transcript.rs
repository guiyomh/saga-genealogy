//! The text of a record shown in a themed book: the one of its citation, else the one kept with its image, then its translation.

use saga_calc::dbread::ReadDb;
use saga_calc::translation::{is_translation, split};
use saga_model::media::Media;
use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;

/// The text of a record, from the notes of its citation and its image, and its translation under `heading`. A transcription of the citation comes first: that of the image may be of another record it shows. The translation is that beside the text, or in it.
pub(crate) fn of_record(
    db: &dyn ReadDb,
    notes: &[String],
    image: Option<&Media>,
    heading: &str,
) -> String {
    let any = [
        NoteType::TRANSCRIPT,
        NoteType::SOURCE_TEXT,
        NoteType::CITATION,
    ];
    let image = image.map(|m| m.note_list.as_slice()).unwrap_or_default();
    let found = [(notes, &any[..1]), (image, &any[..]), (notes, &any[..])]
        .into_iter()
        .map(|(notes, kinds)| {
            (
                notes,
                first_text(db, notes, |n| kinds.contains(&n.r#type.value())),
            )
        })
        .find(|(_, text)| !text.is_empty());
    let Some((beside, text)) = found else {
        return String::new();
    };
    let (original, within) = split(&text);
    let apart = first_text(db, beside, is_translation);
    match within.unwrap_or(&apart) {
        "" => text,
        translation => format!("{original}\n\n{heading}\n\n{translation}"),
    }
}

/// The text of the first note of a kind.
fn first_text(db: &dyn ReadDb, notes: &[String], is: impl Fn(&Note) -> bool) -> String {
    notes
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .find(is)
        .map(|n| n.text.string.trim().to_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use saga_db::generic::{DbError, DbGeneric};

    use super::*;

    /// The handle of a new note of a type.
    fn note(db: &mut DbGeneric, text: &str, kind: NoteType) -> String {
        let mut note = Note::new(text);
        note.set_type(kind);
        db.with_txn::<_, DbError>("note", |db, trans| {
            db.add_note(&mut note, trans, true)?;
            Ok(())
        })
        .unwrap();
        note.handle.unwrap()
    }

    #[test]
    fn a_book_prints_the_translation_after_the_text() {
        let mut db = DbGeneric::new();
        let text = note(&mut db, "Op heden", NoteType::Transcript);
        let translation = saga_calc::translation::note_type();
        let translation = note(&mut db, "Ce jour", translation);
        let whole = "Op heden\n\n--- Traduction ---\n\nCe jour";
        let whole = note(&mut db, whole, NoteType::Transcript);
        let said = |notes: &[String]| of_record(&db, notes, None, "Translation");
        let both = "Op heden\n\nTranslation\n\nCe jour";
        assert_eq!(said(&[text.clone(), translation.clone()]), both);
        assert_eq!(said(&[whole]), both);
        assert_eq!(said(&[text]), "Op heden");
        assert_eq!(said(&[translation]), "");
    }
}
