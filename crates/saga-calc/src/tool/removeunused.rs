//! Port of gramps/plugins/tool/removeunused.py
//!
//! "Remove Unused Objects": list the events, sources, citations, places, media, repositories and notes that nothing references, then remove the ones the user marks. `RemoveUnused.collect_unused` and `add_results` give the rows of Gramps' list, `do_remove` removes the marked ones; the window, its marks and the editors a row opens are left to the interface.

use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::sagatype::SagaType;
use serde_json::Value;

use super::{ToolError, tr};
use crate::dbread::ReadDb;
use crate::filters::genericfilter::{GenericFilter, Namespace};
use crate::filters::rules::note::hastype;

/// The tables of the tool, in its order, with the option that selects each: `events`, `sources`, `citations`, `places`, `media`, `repos`, `notes`.
pub const TABLES: [(&str, ObjKey); 7] = [
    ("events", ObjKey::Event),
    ("sources", ObjKey::Source),
    ("citations", ObjKey::Citation),
    ("places", ObjKey::Place),
    ("media", ObjKey::Media),
    ("repos", ObjKey::Repository),
    ("notes", ObjKey::Note),
];

/// `name_ix`: the field shown for a table without its own summary.
fn name_ix(the_type: &str) -> &'static str {
    match the_type {
        "events" => "description",
        "sources" | "places" => "title",
        "citations" => "page",
        "media" => "desc",
        "repos" => "name",
        _ => "text",
    }
}

/// A row of Gramps' list: the table, the object's Gramps ID, its summary and its handle (the mark column starts unset).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnusedRow {
    pub the_type: &'static str,
    pub saga_id: String,
    pub text: String,
    pub handle: Handle,
}

/// The notes of a type among `all_notes`, as `GenericFilterFactory("Note")` with `rules.note.HasType` gives them.
fn notes_of_type(
    db: &dyn ReadDb,
    all_notes: &[Handle],
    note_type: &str,
) -> Result<Vec<Handle>, ToolError> {
    let mut filter = GenericFilter::new(Namespace::Note);
    filter.add_rule(hastype::make(
        &hastype::CLASS,
        vec![note_type.to_owned()],
        false,
        false,
    ));
    Ok(filter.apply(db, Some(all_notes), false)?)
}

/// `collect_unused`: the rows for the tables whose option is on (`options` in the order of `TABLES`), in each table's order. Kept from Gramps: notes of type "To Do" or "Link" are never listed (bug 7619).
pub fn collect_unused(db: &DbGeneric, options: [bool; 7]) -> Result<Vec<UnusedRow>, ToolError> {
    let all_notes = ReadDb::get_note_handles(db);
    let todo_list = notes_of_type(db, &all_notes, "To Do")?;
    let link_list = notes_of_type(db, &all_notes, "Link")?;
    let mut rows = Vec::new();
    for ((the_type, key), wanted) in TABLES.iter().zip(options) {
        if !wanted {
            continue;
        }
        for row in db.iter_raw_data(*key) {
            let (handle, data) = row?;
            if db.find_backlink_handles(&handle, None).is_empty()
                && !todo_list.contains(&handle)
                && !link_list.contains(&handle)
            {
                rows.push(add_results(db, the_type, handle, &data)?);
            }
        }
    }
    Ok(rows)
}

/// `add_results`: the row of an unused object.
fn add_results(
    db: &DbGeneric,
    the_type: &'static str,
    handle: Handle,
    data: &Value,
) -> Result<UnusedRow, ToolError> {
    let saga_id = data["saga_id"].as_str().unwrap_or_default().to_owned();
    let text = match the_type {
        "events" => get_event_text(db, &handle)?,
        "notes" => get_note_text(db, &handle)?,
        "places" => ReadDb::get_place_from_handle(db, &handle)?
            .get_name()
            .get_value()
            .to_owned(),
        _ => data[name_ix(the_type)]
            .as_str()
            .unwrap_or_default()
            .to_owned(),
    };
    Ok(UnusedRow {
        the_type,
        saga_id,
        text,
        handle,
    })
}

/// `get_event_text`: the description, or the type, date and place.
fn get_event_text(db: &DbGeneric, handle: &str) -> Result<String, ToolError> {
    let event = ReadDb::get_event_from_handle(db, handle)?;
    let mut text = event.description.clone();
    if text.is_empty() {
        text = event.r#type.string();
        let date = saga_date::datehandler::display(&event.date);
        if !date.is_empty() {
            text.push_str(&format!("; {date}"));
        }
        if !event.place.is_empty() {
            let place = crate::display_place::displayer().display_event(db, Some(&event), -1)?;
            text.push_str(&format!("; {place}"));
        }
    }
    Ok(text)
}

/// `get_note_text`: the note's text with its white space collapsed, cut after 80 characters.
fn get_note_text(db: &DbGeneric, handle: &str) -> Result<String, ToolError> {
    let note = ReadDb::get_note_from_handle(db, handle)?;
    let text = note.get().split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 80 {
        return Ok(format!("{}...", text.chars().take(80).collect::<String>()));
    }
    Ok(text)
}

/// `do_remove`: remove the marked rows, last row first, in one transaction "Remove unused objects", then `request_rebuild`.
pub fn do_remove(db: &mut DbGeneric, marked: &[UnusedRow]) -> Result<(), DbError> {
    let mut trans = db.transaction_begin(&tr("Remove unused objects"), false);
    for row in marked.iter().rev() {
        let key = TABLES
            .iter()
            .find(|(name, _)| *name == row.the_type)
            .map(|(_, key)| *key)
            .expect("a row of the tool");
        db.remove(key, &row.handle, &mut trans);
    }
    db.transaction_commit(&mut trans)?;
    db.request_rebuild();
    Ok(())
}
