//! The texts and the sections that the lists share, without GPUI.

use std::collections::HashMap;

use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_usecases::delete::class_label;

use crate::i18n::gramps;
use crate::records::list::model::{DETAIL_LINES, DetailLine, DetailSection};

/// The text of the field `field` among the rules, the last one given; empty when none.
pub fn field_text(rules: &[(usize, String)], field: usize) -> String {
    rules
        .iter()
        .rev()
        .find(|(f, _)| *f == field)
        .map(|(_, text)| text.trim().to_owned())
        .unwrap_or_default()
}

/// The kind of object of a Gramps class name.
pub fn obj_key(class: &str) -> Option<ObjKey> {
    ObjKey::from_class_name(class)
}

/// The lines of the objects that refer to `handle` (Gramps' backlinks gramplets, gramps/plugins/gramplet/backlinks.py): the object's navigation label and its kind, at most [`DETAIL_LINES`], with the count of all. `classes` limits them to these classes.
pub fn backlink_section(
    db: &DbGeneric,
    title: String,
    handle: &str,
    classes: Option<&[&str]>,
) -> DetailSection {
    let mut links = db.find_backlink_handles(handle, classes);
    links.sort();
    links.dedup();
    let count = links.len();
    let lines = links
        .into_iter()
        .take(DETAIL_LINES)
        .map(|(class, h)| object_line(db, &class, &h))
        .collect();
    DetailSection {
        title,
        count: Some(count),
        lines,
    }
}

/// A line naming an object: its navigation label (gramps/gen/utils/db.py, `navigation_label`), its translated kind, and a link to it.
pub fn object_line(db: &DbGeneric, class: &str, handle: &str) -> DetailLine {
    let text = saga_calc::utils_db::navigation_label(db, class, handle)
        .ok()
        .flatten()
        .unwrap_or_else(|| handle.to_owned());
    let key = obj_key(class);
    // An event names the people and families it belongs to: each gets a link to its sheet.
    let links = if class == "Event" {
        let mut owners = db.find_backlink_handles(handle, Some(&["Person", "Family"]));
        owners.sort();
        owners.dedup();
        owners
            .into_iter()
            .filter_map(|(class, owner)| {
                let key = obj_key(&class)?;
                let label = saga_calc::utils_db::navigation_label(db, &class, &owner)
                    .ok()
                    .flatten()?;
                Some((label, (key, owner)))
            })
            .collect()
    } else {
        Vec::new()
    };
    DetailLine {
        links,
        text,
        note: key.map(class_label).unwrap_or_default(),
        target: key.map(|k| (k, handle.to_owned())),
    }
}

/// The lines of a list of notes: the first words of each.
pub fn note_section(db: &DbGeneric, notes: &[Handle]) -> Option<DetailSection> {
    if notes.is_empty() {
        return None;
    }
    let lines = notes
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .map(|note| DetailLine {
            links: Vec::new(),
            text: preview(&note.get()),
            note: note.r#type.to_string(),
            target: note.handle.clone().map(|h| (ObjKey::Note, h)),
        })
        .collect();
    Some(DetailSection {
        title: gramps("Notes"),
        count: Some(notes.len()),
        lines,
    })
}

/// The lines of a list of citations: the source's title and the volume or page.
pub fn citation_section(db: &DbGeneric, citations: &[Handle]) -> Option<DetailSection> {
    if citations.is_empty() {
        return None;
    }
    let lines = citations
        .iter()
        .filter_map(|h| db.get_citation_from_handle(h).ok())
        .map(|citation| {
            let source = citation
                .source_handle
                .as_deref()
                .and_then(|h| db.get_source_from_handle(h).ok())
                .map(|s| s.title.clone())
                .unwrap_or_default();
            DetailLine {
                links: Vec::new(),
                text: source,
                note: citation.page.clone(),
                target: citation.handle.clone().map(|h| (ObjKey::Citation, h)),
            }
        })
        .collect();
    Some(DetailSection {
        title: gramps("Citations"),
        count: Some(citations.len()),
        lines,
    })
}

/// The names of the tags of an object, sorted (the models' `column_tags`).
pub fn tag_names(tags: &HashMap<Handle, String>, list: &[Handle]) -> String {
    let mut names: Vec<&String> = list.iter().filter_map(|h| tags.get(h)).collect();
    let locale = saga_calc::sagalocale::saga_locale();
    names.sort_by_cached_key(|n| locale.sort_key(n));
    names
        .into_iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The tag names of the tree, by handle.
pub fn tag_map(db: &DbGeneric) -> HashMap<Handle, String> {
    db.iter_tags()
        .filter_map(Result::ok)
        .filter_map(|t| Some((t.handle.clone()?, t.name.clone())))
        .collect()
}

/// The texts of Gramps types (event, place, note types…), translated once per value: translating each row's type costs more than the rest of the row.
#[derive(Default)]
pub struct TypeTexts(HashMap<(i32, String), String>);

impl TypeTexts {
    /// `str(type)`.
    pub fn get<T: saga_model::sagatype::SagaType + std::fmt::Display>(&mut self, t: &T) -> String {
        self.0
            .entry((t.value(), t.custom_string().to_owned()))
            .or_insert_with(|| t.to_string())
            .clone()
    }
}

/// The models' `sort_change`: `"%012x" % change`.
pub fn change_key(change: i64) -> String {
    format!("{change:012x}")
}

/// The models' `column_change`: `format_time(change)`.
pub fn change_text(change: i64) -> String {
    saga_date::datehandler::format_time(change)
}

/// The models' `column_private`: Gramps draws a lock; Saga writes a padlock.
pub fn private_text(private: bool) -> String {
    if private {
        "🔒".to_owned()
    } else {
        String::new()
    }
}

/// The text and the sort key of a date column (`EventModel.column_date` and `sort_date`, `CitationBaseModel.citation_date` and `citation_sort_date`): the date as displayed and `"%09d"` of its sort value (an empty date too, as Gramps' raw date is always there); an invalid date's key in `INVALID_DATE_FORMAT` (`<b>%s</b>`). Saga draws no markup: an invalid date's text is plain.
pub fn date_cells(date: &saga_date::date::Date) -> (String, String) {
    let text = saga_date::datehandler::display(date);
    let key = format!("{:09}", date.get_sort_value());
    if date.get_valid() {
        (text, key)
    } else {
        (text, format!("<b>{key}</b>"))
    }
}

/// The quick filter flag bits of the filters whose test is true; bit 0 ("All") is always set.
pub fn flags(tests: &[bool]) -> u64 {
    tests.iter().enumerate().fold(
        1,
        |acc, (i, &on)| if on { acc | (1 << (i + 1)) } else { acc },
    )
}

/// `NoteModel.column_preview`: the text on one line, its blanks collapsed, cut at 80 characters with "...".
pub fn preview(text: &str) -> String {
    let note = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if note.chars().count() > 80 {
        let cut: String = note.chars().take(80).collect();
        format!("{cut}...")
    } else {
        note
    }
}
