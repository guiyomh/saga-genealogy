//! Saving the page that edits a union: the family, its union and its other events, with the sources, the people present and the notes of each, all in one transaction, so that one Undo takes everything back. A Saga addition: in Gramps, the events of a family are saved one by one by their own editor, and only once the family is in the tree. The rules and the writes of `EditFamily.save` apply (`crate::edit`).
//!
//! A union has one type on the page ([`UnionKind`]), where Gramps has two: the relationship of the family and the type of its event. [`kind_of`] reads it, [`relation_of`] and [`event_type_of`] write it.

use saga_calc::tool::normalizesources::Wording;
use saga_db::generic::DbGeneric;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::sagatype::SagaType;

use crate::edit::{
    SaveError, Saved, check_family, data_has_changed, original_of, write_family, write_new_family,
};
use crate::event_form::{
    EventForm, NoteForm, event_changes, notes_change, write_event, write_notes,
};
use crate::i18n::tr;
use crate::media_files::with_files;

/// What the page saves.
#[derive(Debug, Clone)]
pub struct FamilyForm {
    pub family: Family,
    pub events: Vec<EventForm>,
    pub notes: Vec<NoteForm>,
    /// The words written in the tree for a link.
    pub wording: Wording,
}

/// The types of a union.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnionKind {
    Marriage,
    Unmarried,
    CivilUnion,
    Engagement,
    Unknown,
    /// With a name of its own.
    Other,
}

impl UnionKind {
    pub const ALL: [UnionKind; 6] = [
        UnionKind::Marriage,
        UnionKind::Unmarried,
        UnionKind::CivilUnion,
        UnionKind::Engagement,
        UnionKind::Unknown,
        UnionKind::Other,
    ];
}

/// The name of the event of a civil union, which Gramps has no type for.
fn civil_union() -> String {
    FamilyRelType::from_value(FamilyRelType::CIVIL_UNION).to_string()
}

fn is_civil_union(name: &str) -> bool {
    let name = name.trim().to_lowercase();
    name == "civil union" || name == "pacs" || name == civil_union().to_lowercase()
}

/// The relationship of a family for a type of union; `name` is that of [`UnionKind::Other`].
pub fn relation_of(kind: UnionKind, name: &str) -> FamilyRelType {
    FamilyRelType::from_value(match kind {
        UnionKind::Marriage => FamilyRelType::MARRIED,
        UnionKind::Unmarried | UnionKind::Engagement => FamilyRelType::UNMARRIED,
        UnionKind::CivilUnion => FamilyRelType::CIVIL_UNION,
        UnionKind::Unknown => FamilyRelType::UNKNOWN,
        UnionKind::Other => return FamilyRelType::from_string(name.trim()),
    })
}

/// The type of the event of a union: a custom one, "Union" or "Civil Union", where Gramps has none.
pub fn event_type_of(kind: UnionKind, name: &str) -> EventType {
    let custom = |name: &str| EventType::from_parts(EventType::CUSTOM, name);
    match kind {
        UnionKind::Marriage => EventType::from_value(EventType::MARRIAGE),
        UnionKind::Engagement => EventType::from_value(EventType::ENGAGEMENT),
        UnionKind::CivilUnion => custom(&civil_union()),
        UnionKind::Unmarried | UnionKind::Unknown => custom(&tr("Union")),
        UnionKind::Other => EventType::from_string(name.trim()),
    }
}

/// The type of a union of the tree, from the relationship of its family and its event, with the name of [`UnionKind::Other`].
pub fn kind_of(family: &Family, event: Option<&Event>) -> (UnionKind, String) {
    let relation = family.get_relationship();
    if relation.is_custom() {
        return (UnionKind::Other, relation.custom_string().to_owned());
    }
    if relation.value() == FamilyRelType::CIVIL_UNION {
        return (UnionKind::CivilUnion, String::new());
    }
    let kind = match event.map(|e| e.get_type().value()) {
        Some(EventType::MARRIAGE | EventType::MARR_ALT) => UnionKind::Marriage,
        Some(EventType::ENGAGEMENT) => UnionKind::Engagement,
        Some(EventType::CUSTOM)
            if event.is_some_and(|e| is_civil_union(e.get_type().custom_string())) =>
        {
            UnionKind::CivilUnion
        }
        _ => match relation.value() {
            FamilyRelType::MARRIED => UnionKind::Marriage,
            FamilyRelType::UNMARRIED => UnionKind::Unmarried,
            _ => UnionKind::Unknown,
        },
    };
    (kind, String::new())
}

/// The events of a family, in their order.
pub fn events_of(db: &DbGeneric, family: &Family) -> Vec<Event> {
    family
        .get_event_ref_list()
        .iter()
        .filter_map(|r| r.r#ref.as_ref())
        .filter_map(|h| db.get_event_from_handle(h).ok())
        .collect()
}

/// Which of the events of a family is its union: the first marriage, else the event named as a union, else the engagement of a couple that is neither married nor in a civil union.
pub fn union_event(family: &Family, events: &[Event]) -> Option<usize> {
    let relation = family.get_relationship();
    let is_named = |event: &Event| {
        let name = event.get_type().custom_string().trim().to_lowercase();
        event.get_type().is_custom()
            && !name.is_empty()
            && (name == "union"
                || name == tr("Union").to_lowercase()
                || is_civil_union(&name)
                || (relation.is_custom() && name == relation.custom_string().trim().to_lowercase()))
    };
    let of = |types: &[i32]| {
        events
            .iter()
            .position(|e| types.contains(&e.get_type().value()))
    };
    of(&[EventType::MARRIAGE, EventType::MARR_ALT])
        .or_else(|| events.iter().position(is_named))
        .or_else(|| {
            let engaged = matches!(
                relation.value(),
                FamilyRelType::UNMARRIED | FamilyRelType::UNKNOWN
            );
            engaged.then(|| of(&[EventType::ENGAGEMENT])).flatten()
        })
}

/// Save the page in one transaction, "Add Family" or "Edit Family": `None` when nothing changed. A new family carries the handle its page gave it.
pub fn save(db: &mut DbGeneric, form: FamilyForm) -> Saved {
    let FamilyForm {
        mut family,
        events,
        notes,
        wording,
    } = form;
    let original = original_of(db, &family);
    let events: Vec<EventForm> = events
        .into_iter()
        .filter(|form| event_changes(db, form))
        .collect();
    let more = !events.is_empty() || notes_change(db, &notes);
    check_family(db, &family, original.is_none(), more)?;
    let changed = original.as_ref().is_none_or(|original| {
        more || data_has_changed(db, &family, Some(original), &Family::default())
    });
    if !changed {
        return Ok(None);
    }
    let msg = match original {
        Some(_) => tr("Edit Family"),
        None => tr("Add Family"),
    };
    with_files(db, &msg, |db, trans| -> Result<(), SaveError> {
        for form in events {
            write_event(
                db,
                &mut family,
                EventRoleType::FAMILY,
                form,
                &wording,
                trans,
            )?;
        }
        write_notes(db, &mut family.note_list, notes, trans)?;
        match &original {
            Some(original) => write_family(db, &mut family, original, trans)?,
            None => write_new_family(db, &mut family, trans)?,
        }
        Ok(())
    })?;
    Ok(Some(msg))
}
