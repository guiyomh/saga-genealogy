//! What the editors offer to choose from, and the labels of the objects of a tree, without GPUI.

use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_usecases::edit::EventTarget;

use crate::i18n::gramps;

/// The entries of `items` whose label holds every word of `query`, in any order, accents and case aside (`crate::search::model::fold`), at most `max`.
pub fn matches<'a>(
    items: &'a [(Handle, String)],
    query: &str,
    max: usize,
) -> Vec<&'a (Handle, String)> {
    let query = crate::search::model::fold(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    items
        .iter()
        .filter(|(_, label)| {
            let label = crate::search::model::fold(label);
            query.split_whitespace().all(|word| label.contains(word))
        })
        .take(max)
        .collect()
}

/// The types offered as chips, as in the D7 mockup; others go through "Other type…".
pub fn type_choices(target: &EventTarget) -> Vec<i32> {
    match target {
        EventTarget::Person(_) => vec![
            EventType::BIRTH,
            EventType::BAPTISM,
            EventType::DEATH,
            EventType::BURIAL,
            EventType::OCCUPATION,
            EventType::CENSUS,
            EventType::RESIDENCE,
            EventType::DEGREE,
        ],
        EventTarget::Family(_) => vec![
            EventType::MARRIAGE,
            EventType::ENGAGEMENT,
            EventType::MARR_BANNS,
            EventType::MARR_CONTR,
            EventType::DIVORCE,
            EventType::RESIDENCE,
            EventType::CENSUS,
        ],
    }
}

/// The roles offered as chips.
pub fn role_choices(target: &EventTarget) -> Vec<i32> {
    match target {
        EventTarget::Person(_) => vec![
            EventRoleType::PRIMARY,
            EventRoleType::WITNESS,
            EventRoleType::INFORMANT,
            EventRoleType::CLERGY,
            EventRoleType::CELEBRANT,
            EventRoleType::AIDE,
        ],
        EventTarget::Family(_) => vec![EventRoleType::FAMILY],
    }
}

/// The citation confidence levels (`conf_strings` of gramps/gen/utils/string.py).
pub fn confidence_labels() -> [String; 5] {
    [
        gramps("Very Low"),
        gramps("Low"),
        gramps("Normal"),
        gramps("High"),
        gramps("Very High"),
    ]
}

/// The label of a primary object in a section or a back reference list: a person's name, a family's partners, "Type date" of an event, a place's title, a source's title, "Source, page" of a citation, a media's title, a note's first line, a repository's name.
pub fn object_label(db: &DbGeneric, class: &str, handle: &str) -> Option<String> {
    let date = |d: &saga_date::date::Date| {
        if d.is_empty() {
            String::new()
        } else {
            saga_date::datehandler::display(d)
        }
    };
    Some(match class {
        "Person" => {
            let p = db.get_person_from_handle(handle).ok()?;
            saga_calc::display_name::displayer()
                .display(&p)
                .unwrap_or_default()
        }
        "Family" => {
            let f = db.get_family_from_handle(handle).ok()?;
            saga_calc::utils_db::family_name(&f, db, None).unwrap_or_default()
        }
        "Event" => {
            let e = db.get_event_from_handle(handle).ok()?;
            format!("{} {}", e.get_type(), date(e.get_date_object()))
                .trim()
                .to_owned()
        }
        "Place" => {
            let p = db.get_place_from_handle(handle).ok()?;
            saga_calc::display_place::displayer()
                .display(db, Some(&p), None, 0)
                .unwrap_or_default()
        }
        "Source" => db.get_source_from_handle(handle).ok()?.get_title().clone(),
        "Citation" => citation_lines(db, &[handle.to_owned()]).pop()?.1,
        "Media" => {
            let m = db.get_media_from_handle(handle).ok()?;
            if m.get_description().is_empty() {
                m.get_path().clone()
            } else {
                m.get_description().clone()
            }
        }
        "Note" => first_line(&db.get_note_from_handle(handle).ok()?.get()),
        "Repository" => db
            .get_repository_from_handle(handle)
            .ok()?
            .get_name()
            .to_owned(),
        _ => return None,
    })
}

/// The first line of a text, cut at 80 characters.
pub fn first_line(text: &str) -> String {
    let line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let cut: String = line.trim().chars().take(80).collect();
    if cut.chars().count() < line.trim().chars().count() {
        format!("{cut}…")
    } else {
        cut
    }
}

/// The class name of a table.
pub fn class_of(key: ObjKey) -> &'static str {
    key.class_name()
}

/// The objects of a kind, labelled, for a picker.
pub fn object_choices(db: &DbGeneric, key: ObjKey) -> Vec<(Handle, String)> {
    let class = class_of(key);
    let handles: Vec<Handle> = match key {
        ObjKey::Citation => db
            .iter_citations()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Note => db
            .iter_notes()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Media => db
            .iter_media()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Event => db
            .iter_events()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Place => db
            .iter_places()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Repository => db
            .iter_repositories()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        ObjKey::Source => db
            .iter_sources()
            .filter_map(Result::ok)
            .filter_map(|o| o.handle)
            .collect(),
        _ => Vec::new(),
    };
    handles
        .into_iter()
        .filter_map(|h| {
            let label = object_label(db, class, &h)?;
            Some((h, label))
        })
        .collect()
}

/// `BackRefList`: the objects that refer to `handle`, as class, handle and label, in Gramps' class order.
pub fn back_references(db: &DbGeneric, handle: &str) -> Vec<(String, Handle, String)> {
    let mut found: Vec<(String, Handle, String)> = db
        .find_backlink_handles(handle, None)
        .into_iter()
        .map(|(class, h)| {
            let label = object_label(db, &class, &h).unwrap_or_default();
            (class, h, label)
        })
        .collect();
    const ORDER: [&str; 9] = [
        "Person",
        "Family",
        "Event",
        "Place",
        "Source",
        "Citation",
        "Media",
        "Repository",
        "Note",
    ];
    found.sort_by_key(|(class, _, _)| ORDER.iter().position(|c| c == class).unwrap_or(9));
    found
}

/// The class shown in a back reference line, as `BackRefModel` names it.
pub fn class_label(class: &str) -> String {
    gramps(class)
}

/// The lines of citations: "Source title, page".
pub fn citation_lines(db: &DbGeneric, handles: &[Handle]) -> Vec<(Handle, String)> {
    handles
        .iter()
        .filter_map(|h| {
            let citation = db.get_citation_from_handle(h).ok()?;
            let source = citation
                .get_reference_handle()
                .and_then(|s| db.get_source_from_handle(s).ok())
                .map(|s| s.get_title().clone())
                .unwrap_or_default();
            let page = citation.get_page();
            let line = if page.is_empty() {
                source
            } else {
                format!("{source}, {page}")
            };
            Some((h.clone(), line))
        })
        .collect()
}

/// The text of a date, empty for an empty date.
pub fn date_text(date: &saga_date::date::Date) -> String {
    if date.is_empty() {
        String::new()
    } else {
        saga_date::datehandler::display(date)
    }
}

/// The date a text gives, as the date fields parse it.
pub fn parse_date(text: &str) -> saga_date::date::Date {
    let mut date = saga_date::date::Date::default();
    if !text.trim().is_empty() {
        saga_date::datehandler::set_date(&mut date, text);
    }
    date
}

/// The first three labels of a list, joined.
pub fn summary<'a>(labels: impl Iterator<Item = &'a str>) -> String {
    let labels: Vec<&str> = labels.filter(|l| !l.is_empty()).collect();
    let mut text = labels
        .iter()
        .take(3)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if labels.len() > 3 {
        text.push('…');
    }
    text
}
