//! The web links of a citation, which open its record: "Open the record ↗" on a person's sheet. A Saga addition.

use saga_calc::ReadDb;
use saga_calc::tool::normalizesources::{find_urls, link_note};
use saga_db::DbTxn;
use saga_db::generic::{DbError, DbGeneric};
use saga_model::SagaType;
use saga_model::citation::Citation;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::styledtexttag::StyledTextTag;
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

/// Whether a text is one web address and nothing else, which the browser can open.
pub fn is_address(text: &str) -> bool {
    let host = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    host.is_some_and(|host| host.starts_with(char::is_alphanumeric))
        && find_urls(text) == [(0, text.len())]
}

/// Whether a citation has this link already.
pub fn has(db: &dyn ReadDb, citation: &Citation, address: &str) -> bool {
    of(db, citation).iter().any(|link| link == address)
}

/// Give a citation the address of its record, beside the links it has: a new note, as for a link the user pastes. An address already written in one of its notes becomes a link there, and one that is a link already is left. The caller saves the citation, in the same transaction.
pub fn add(
    db: &mut DbGeneric,
    citation: &mut Citation,
    address: &str,
    trans: &mut DbTxn,
) -> Result<(), DbError> {
    if has(db, citation, address) {
        return Ok(());
    }
    for handle in &citation.note_list {
        let Ok(mut note) = db.get_note_from_handle(handle) else {
            continue;
        };
        let text = note.get();
        let written = find_urls(&text)
            .into_iter()
            .find(|(start, end)| &text[*start..*end] == address);
        if let Some((start, _)) = written {
            // A tag counts in characters.
            let start = text[..start].chars().count();
            let end = start + address.chars().count();
            note.text.tags.push(StyledTextTag::new(
                StyledTextTagType::from_value(StyledTextTagType::LINK),
                Some(StyleValue::Str(address.to_owned())),
                vec![(start as i64, end as i64)],
            ));
            db.commit(&mut note, trans, None);
            return Ok(());
        }
    }
    let note = db.add_note(&mut link_note(address, address), trans, true)?;
    citation.add_note(note);
    Ok(())
}
