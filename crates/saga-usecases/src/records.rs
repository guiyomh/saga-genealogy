//! What the user says of the records to find (`saga_calc::records`): from which level one is complete, where they have looked, what cannot be found, what a record does without. A Saga addition (`port/notes.md`, "Records to find").

use saga_calc::records::search::{self, Look, NOT_FOUND, Owner, Search};
use saga_calc::records::{Act, Level, NOT_NEEDED, PEOPLE_IDENTIFIED, Word, grants, level_word};
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbError;
use saga_db::txn::DbTxn;
use saga_model::attribute::AttributeRoot;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::notetype::NoteType;
use saga_model::sagatype::SagaType;
use saga_model::srcattribute::SrcAttribute;
use saga_model::srcattrtype::SrcAttributeType;
use saga_model::tagbase::TagBase;
use serde_json::Value;

use crate::edit::{self, Saved};
use crate::i18n::tr;

/// Choose the level from which a record is complete. As the other settings of a tree, it is outside the undo history.
pub fn set_level(db: &mut DbGeneric, level: Level) {
    db.set_metadata(
        saga_calc::records::LEVEL_KEY,
        Value::from(level.key().to_owned()),
    );
}

/// The name of a record, as the user reads it.
pub fn act_name(act: Act) -> String {
    tr(search::title_word(act).en)
}

/// What the user writes about something to find.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub owner: Owner,
    /// The record it is about; `None` for something else, that `title` names.
    pub act: Option<Act>,
    pub title: String,
    pub looks: Vec<Look>,
    pub not_found: bool,
}

/// The tag of what cannot be found: the one of the tree, or a new one.
fn not_found_tag(db: &mut DbGeneric, trans: &mut DbTxn) -> Result<Handle, DbError> {
    let known = db
        .iter_tags()
        .filter_map(Result::ok)
        .find(|tag| NOT_FOUND.is(tag.get_name()))
        .and_then(|tag| tag.handle);
    match known {
        Some(handle) => Ok(handle),
        None => {
            let mut tag = edit::new_tag(db, &tr(NOT_FOUND.en));
            db.add(&mut tag, trans, true)
        }
    }
}

/// Keep `entry` in a note of type To Do of its person or family: `known` when there is one, else a new one, in one transaction. A search about a record that says nothing leaves no note; one about something else needs a title.
pub fn save_search(db: &mut DbGeneric, known: Option<&Search>, entry: &Entry) -> Saved {
    let looks: Vec<Look> = entry
        .looks
        .iter()
        .filter(|look| !look.text.trim().is_empty())
        .cloned()
        .collect();
    let title = match (entry.act, known) {
        // The words it was written with, in whichever language.
        (Some(act), Some(known)) if known.act == Some(act) => known.title.clone(),
        (Some(act), _) => act_name(act),
        // On one line: the lines after it are the searches.
        (None, _) => entry.title.split_whitespace().collect::<Vec<_>>().join(" "),
    };
    if title.is_empty() {
        return Err(edit::dialog(
            tr("Cannot save the search"),
            tr("Say what is to be found."),
        ));
    }
    if entry.act.is_some() && looks.is_empty() && !entry.not_found {
        return known.map_or(Ok(None), |known| delete_search(db, &known.note));
    }
    let text = search::write(&title, &looks);
    let mut note = match known {
        Some(known) => db.get_note_from_handle(&known.note)?,
        None => {
            let mut note = Note::default();
            note.set_type(NoteType::from_value(NoteType::TODO));
            note
        }
    };
    let was_lost = known.is_some_and(|known| known.not_found);
    let same_text = search::parse(&note.get()) == search::parse(&text);
    if known.is_some() && same_text && was_lost == entry.not_found {
        return Ok(None);
    }
    if !same_text {
        note.set(&text);
    }
    let msg = tr("Note a search (%s)").replace("%s", &title);
    db.with_txn(&msg, |db, trans| {
        if entry.not_found && !was_lost {
            let tag = not_found_tag(db, trans)?;
            note.add_tag(tag);
        } else if !entry.not_found && was_lost {
            let tags: Vec<Handle> = note
                .tag_list
                .iter()
                .filter(|tag| {
                    db.get_tag_from_handle(tag)
                        .is_ok_and(|tag| NOT_FOUND.is(tag.get_name()))
                })
                .cloned()
                .collect();
            for tag in &tags {
                note.remove_tag(tag);
            }
        }
        if known.is_some() {
            db.commit_note(&mut note, trans, None);
            return Ok(Some(msg.clone()));
        }
        let handle = db.add_note(&mut note, trans, true)?;
        match &entry.owner {
            Owner::Person(owner) => {
                let mut person = db.get_person_from_handle(owner)?;
                person.add_note(handle);
                db.commit(&mut person, trans, None);
            }
            Owner::Family(owner) => {
                let mut family = db.get_family_from_handle(owner)?;
                family.add_note(handle);
                db.commit(&mut family, trans, None);
            }
        }
        Ok(Some(msg.clone()))
    })
}

/// Delete a search with what it says; undoing brings it back.
pub fn delete_search(db: &mut DbGeneric, note: &str) -> Saved {
    crate::delete::delete_object(db, ObjKey::Note, note)
}

fn attribute(kind: &Word, value: String) -> SrcAttribute {
    let mut attribute = SrcAttribute::default();
    attribute.set_type(SrcAttributeType::from_string(&tr(kind.en)));
    attribute.set_value(value);
    attribute
}

/// Say that everyone the record of a citation names is identified, or take it back.
pub fn set_people_identified(db: &mut DbGeneric, citation: &str, identified: bool) -> Saved {
    let new = attribute(&PEOPLE_IDENTIFIED, tr("Yes"));
    set_attribute(db, citation, Level::People, identified, new)
}

/// Say that the record of a citation does without a level, or take it back: a record copied by hand has no image to download.
pub fn set_not_needed(db: &mut DbGeneric, citation: &str, level: Level, not_needed: bool) -> Saved {
    let new = attribute(&NOT_NEEDED, tr(level_word(level).en));
    set_attribute(db, citation, level, not_needed, new)
}

fn set_attribute(
    db: &mut DbGeneric,
    citation: &str,
    level: Level,
    on: bool,
    new: SrcAttribute,
) -> Saved {
    let mut citation: Citation = db.get_citation_from_handle(citation)?;
    if citation.attribute_list.iter().any(|a| grants(a, level)) == on {
        return Ok(None);
    }
    if on {
        citation.attribute_list.push(new);
    } else {
        citation.attribute_list.retain(|a| !grants(a, level));
    }
    edit::save_citation(db, &mut citation)
}
