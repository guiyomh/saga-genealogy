//! The web links of a citation, which open its record: "Open the record ↗" on a person's sheet. A Saga addition.

use saga_calc::ReadDb;
use saga_model::SagaType;
use saga_model::citation::Citation;
use saga_model::note::Note;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};

/// The web links of the notes of a citation, each once.
pub fn of(db: &dyn ReadDb, citation: &Citation) -> Vec<String> {
    let mut links = Vec::new();
    for note in &citation.note_list {
        let Ok(note) = db.get_note_from_handle(note) else {
            continue;
        };
        for link in note_links(&note) {
            if !links.contains(&link) {
                links.push(link);
            }
        }
    }
    links
}

/// The web addresses a note's `LINK` tags point to: their value, or else the text they cover.
pub fn note_links(note: &Note) -> Vec<String> {
    let chars: Vec<char> = note.text.string.chars().collect();
    let mut links = Vec::new();
    for tag in &note.text.tags {
        if tag.name.value() != StyledTextTagType::LINK {
            continue;
        }
        for &(start, end) in &tag.ranges {
            let link = match &tag.value {
                Some(StyleValue::Str(value)) if !value.is_empty() => value.clone(),
                _ => chars
                    .get(start.max(0) as usize..(end.max(0) as usize).min(chars.len()))
                    .map(|c| c.iter().collect())
                    .unwrap_or_default(),
            };
            if (link.starts_with("http://") || link.starts_with("https://"))
                && !links.contains(&link)
            {
                links.push(link);
            }
        }
    }
    links
}
