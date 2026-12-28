//! The values of the options, between their text and what the reports take.

use saga_calc::pyvalue::PyValue;
use saga_db::DbGeneric;
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use saga_model::surnamebase::SurnameBase;

use crate::i18n::tr;
use crate::records::editor::choices::object_choices;

/// The text of a value in a field: a whole float without its ".0" stays a float to Python, so it keeps it.
pub(super) fn number_text(value: &PyValue) -> String {
    value.py_str()
}

/// A number typed in a `NumberOption`'s field: of the type of its value, between its bounds (`GuiNumberOption`'s spin button).
pub(super) fn parse_number(
    text: &str,
    value: &PyValue,
    min: &PyValue,
    max: &PyValue,
) -> Option<PyValue> {
    let text = text.trim();
    let number = match value {
        PyValue::Int(_) => PyValue::Int(text.parse::<i64>().ok()?),
        _ => PyValue::Float(text.parse::<f64>().ok().filter(|f| f.is_finite())?),
    };
    let as_f64 = |v: &PyValue| match v {
        PyValue::Int(i) => Some(*i as f64),
        PyValue::Float(f) => Some(*f),
        _ => None,
    };
    let n = as_f64(&number)?;
    if as_f64(min).is_some_and(|m| n < m) || as_f64(max).is_some_and(|m| n > m) {
        return None;
    }
    Some(number)
}

/// The objects of a kind for a search, by Gramps ID.
pub(super) fn id_choices(db: &DbGeneric, key: ObjKey) -> Vec<(Handle, String)> {
    object_choices(db, key)
        .into_iter()
        .filter_map(|(handle, label)| {
            let gid = saga_id_of(db, key, &handle)?;
            Some((gid, label))
        })
        .collect()
}

fn saga_id_of(db: &DbGeneric, key: ObjKey, handle: &str) -> Option<String> {
    match key {
        ObjKey::Media => db.get_media_from_handle(handle).ok()?.saga_id,
        ObjKey::Place => db.get_place_from_handle(handle).ok()?.saga_id,
        ObjKey::Note => db.get_note_from_handle(handle).ok()?.saga_id,
        _ => None,
    }
}

pub(super) fn object_label_of_id(db: &DbGeneric, key: ObjKey, gid: &str) -> Option<String> {
    let handle = match key {
        ObjKey::Media => db.get_media_from_saga_id(gid).ok()??.handle?,
        ObjKey::Place => db.get_place_from_saga_id(gid).ok()??.handle?,
        ObjKey::Note => db.get_note_from_saga_id(gid).ok()??.handle?,
        _ => return None,
    };
    let label = crate::records::editor::choices::object_label(
        db,
        crate::records::editor::choices::class_of(key),
        &handle,
    )?;
    Some(format!("{label} ({gid})"))
}

/// The surnames of the tree's people, sorted, for `SurnameColorOption`'s Add (`LastNameDialog`).
pub(super) fn surname_choices(db: &DbGeneric) -> Vec<(Handle, String)> {
    let mut surnames: Vec<String> = db
        .iter_people()
        .filter_map(Result::ok)
        .map(|p| p.get_primary_name().get_surname())
        .filter(|s| !s.is_empty())
        .collect();
    surnames.sort();
    surnames.dedup();
    surnames.into_iter().map(|s| (s.clone(), s)).collect()
}

/// The label of a mosaic: "2 sheets · 2 × 1, landscape · 95 %"; without the fill for a mosaic set by hand.
pub(super) fn mosaic_label(mosaic: &saga_chart::tile::Mosaic) -> String {
    let sheets = mosaic.columns * mosaic.rows;
    let count = if sheets == 1 {
        tr("1 sheet")
    } else {
        tr("%d sheets").replace("%d", &sheets.to_string())
    };
    let orientation = match mosaic.orientation {
        saga_chart::page::Orientation::Portrait => tr("portrait"),
        saga_chart::page::Orientation::Landscape => tr("landscape"),
    };
    let mut label = if sheets == 1 {
        format!("{count} · {orientation}")
    } else {
        format!(
            "{count} · {} × {}, {orientation}",
            mosaic.columns, mosaic.rows
        )
    };
    // A mosaic set by hand has no fill yet.
    if mosaic.fill >= 0.0 {
        label += &format!(" · {} %", (mosaic.fill * 100.0).round() as i64);
    }
    label
}
