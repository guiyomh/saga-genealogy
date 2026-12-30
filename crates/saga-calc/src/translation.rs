//! The translation of a record's text: a Saga addition (`port/notes.md`, M9), Gramps has a type of note for a transcription and none for its translation.
//!
//! It is a note of its own beside the transcription, of the custom type [`TYPE`], which a `.gramps` file keeps as it is. A text written before, by an assistant or by hand, may hold both, the translation under a line such as "--- Traduction ---": [`split`] reads it so, and nothing is written for that.

use saga_model::note::Note;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;

/// The custom type of the note, the same in every language.
pub const TYPE: &str = "Translation";

/// The words of a line that starts the translation, in the languages Saga speaks.
const WORDS: [&str; 2] = ["translation", "traduction"];

/// The type of the note of a translation.
pub fn note_type() -> NoteType {
    NoteType::from_xml_str(TYPE)
}

/// Whether a note is a translation: one whose type was typed in French counts too.
pub fn is_translation(note: &Note) -> bool {
    let r#type = &note.r#type;
    r#type.value() == NoteType::CUSTOM
        && WORDS.contains(&r#type.custom_string().trim().to_lowercase().as_str())
}

/// Whether a line only says that the translation follows: the word between dashes, equal signs, stars or number signs. The word alone may be of the record.
fn is_heading(line: &str) -> bool {
    const MARKS: [char; 6] = ['-', '–', '—', '=', '*', '#'];
    let line = line.trim();
    let word = line.trim_start_matches(MARKS);
    let marked = word.len() < line.len();
    let word = word.trim_end_matches(MARKS).trim();
    let word = word.trim_end_matches(':').trim().to_lowercase();
    marked && WORDS.contains(&word.as_str())
}

/// The text of the record and its translation, from a text that may hold both. One without anything above the heading is left whole.
pub fn split(text: &str) -> (&str, Option<&str>) {
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let after = at + line.len();
        if is_heading(line) {
            let (original, translation) = (text[..at].trim(), text[after..].trim());
            if !original.is_empty() && !translation.is_empty() {
                return (original, Some(translation));
            }
        }
        at = after;
    }
    (text.trim(), None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_that_holds_its_translation_is_read_as_two() {
        let text = "In het jaar\n\n[Geteekend]\n\n--- Traduction ---\n\nL'an mil\n\nSigné\n";
        let both = ("In het jaar\n\n[Geteekend]", Some("L'an mil\n\nSigné"));
        assert_eq!(split(text), both);
        for heading in ["— Translation —", "## Traduction :", "**Traduction**"] {
            let text = format!("Anno\r\n{heading}\r\nL'an");
            assert_eq!(split(&text), ("Anno", Some("L'an")), "{heading}");
        }
    }

    #[test]
    fn other_texts_stay_whole() {
        for text in [
            "L'an mil huit cent",
            "Pièces remises :\nTraduction\nActe de naissance",
            "--- Traduction ---\nL'an mil",
            "Anno\n--- Traduction ---",
            "Vu la --- traduction --- jointe\nfin",
            "",
        ] {
            assert_eq!(split(text), (text, None));
        }
    }

    #[test]
    fn the_type_is_the_same_in_every_language() {
        let mut note = Note::new("L'an");
        assert!(!is_translation(&note));
        note.set_type(note_type());
        assert!(is_translation(&note));
        assert_eq!(note.r#type.serialize(), (0, "Translation".to_owned()));
        note.set_type(NoteType::from_xml_str("Traduction"));
        assert!(is_translation(&note));
    }
}
