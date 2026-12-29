//! The text of a record shown in a themed book: the one of its citation, else the one kept with its image.

use saga_calc::dbread::ReadDb;
use saga_model::media::Media;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;

/// The text of a record, from the notes of its citation and its image. A transcription of the citation comes first: that of the image may be of another record it shows.
pub(crate) fn of_record(db: &dyn ReadDb, notes: &[String], image: Option<&Media>) -> String {
    let any = [
        NoteType::TRANSCRIPT,
        NoteType::SOURCE_TEXT,
        NoteType::CITATION,
    ];
    let image = image.map(|m| m.note_list.as_slice()).unwrap_or_default();
    [(notes, &any[..1]), (image, &any[..]), (notes, &any[..])]
        .into_iter()
        .map(|(notes, kinds)| first_text(db, notes, kinds))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
}

/// The text of the first note of one of these types.
fn first_text(db: &dyn ReadDb, notes: &[String], kinds: &[i32]) -> String {
    notes
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .find(|n| kinds.contains(&n.r#type.value()))
        .map(|n| n.text.string.trim().to_owned())
        .unwrap_or_default()
}
