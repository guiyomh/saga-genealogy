//! The family view of the D6 mockup, as data: a family, both spouses with their parents and their other unions, the relationship type, the family's events with their sources and witnesses, the children in order with their relationship to each parent, the notes and media.
//!
//! It shows what Gramps' family editor (gramps/gui/editors/editfamily.py) shows: the father and mother, the relationship type, the children with `frel` and `mrel`, the events, the notes and the media. The spouses' parents and other unions are Saga's additions, as Gramps' relationship view (gramps/plugins/view/relview.py) shows them around the active person (`port/notes.md`, M7).

use saga_calc::ReadDb;
use saga_model::baseobj::Handle;
use saga_model::childreftype::ChildRefType;
use saga_model::eventbase::EventBase;
use saga_model::family::Family;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::person::card::{PersonCard, card, card_of};
use crate::person::sheet::model::marriage_text;
use crate::records::lines::{CitationLine, EventLine, MediaLine, event_line};
use crate::tree::graph_colors::{color_graph_family, hex};

/// Another union of a spouse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherUnion {
    pub handle: Handle,
    pub spouse: Option<PersonCard>,
    pub marriage: String,
    pub children: usize,
}

/// A spouse: their card, their parents (first parent family) and their unions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spouse {
    pub card: PersonCard,
    pub father: Option<PersonCard>,
    pub mother: Option<PersonCard>,
    /// The parent family of the father and of the mother above, when it has a father or a mother: where the view's up arrows go (a Saga addition).
    pub father_up: Option<Handle>,
    pub mother_up: Option<Handle>,
    /// The rank of this family among the spouse's families, from 1, and their count.
    pub rank: usize,
    pub unions: usize,
    pub other_unions: Vec<OtherUnion>,
}

/// A child of the family, with the relationship to each parent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChildLine {
    pub card: PersonCard,
    pub father_relation: String,
    pub mother_relation: String,
    /// Both relationships are birth ones.
    pub birth: bool,
    /// The child's first union: where the view's down arrow goes (a Saga addition).
    pub family: Option<Handle>,
}

/// The family view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilySheet {
    pub handle: Handle,
    pub saga_id: String,
    pub father: Option<Spouse>,
    pub mother: Option<Spouse>,
    pub relationship: String,
    /// Whether the family is marked private.
    pub private: bool,
    /// The family's tags: name and colour (`crate::ui::colors::parse_color`).
    pub tags: Vec<(String, Option<u32>)>,
    /// The family node colours of `color_graph_family`.
    pub fill: u32,
    pub border: u32,
    /// The marriage or the event standing for it, as the person sheet words it.
    pub marriage: String,
    pub marriage_citations: Vec<CitationLine>,
    pub events: Vec<EventLine>,
    /// The people named by the family's events, with their role, once each.
    pub witnesses: Vec<(PersonCard, String)>,
    pub children: Vec<ChildLine>,
    pub notes: Vec<String>,
    pub media: Vec<MediaLine>,
}

/// The family the family view shows for a person: their first union, else the first family where they are a child.
pub fn family_of(person: &Person) -> Option<Handle> {
    person
        .get_family_handle_list()
        .first()
        .or_else(|| person.get_parent_family_handle_list().first())
        .cloned()
}

/// The first parent family of a person, when it has a father or a mother.
fn parents_up(db: &dyn ReadDb, handle: Option<&Handle>) -> Option<Handle> {
    let person = db
        .get_person_from_handle(handle.filter(|h| !h.is_empty())?)
        .ok()?;
    let family = db
        .get_family_from_handle(person.get_parent_family_handle_list().first()?)
        .ok()?;
    (family.get_father_handle().is_some() || family.get_mother_handle().is_some())
        .then(|| family.handle.clone())
        .flatten()
}

fn spouse(db: &dyn ReadDb, handle: Option<&Handle>, family: &str) -> Option<Spouse> {
    let handle = handle.filter(|h| !h.is_empty())?;
    let person = db.get_person_from_handle(handle).ok()?;
    let parents = person
        .get_parent_family_handle_list()
        .first()
        .and_then(|h| db.get_family_from_handle(h).ok());
    let families = person.get_family_handle_list();
    let other_unions = families
        .iter()
        .filter(|h| h.as_str() != family)
        .filter_map(|h| db.get_family_from_handle(h).ok())
        .map(|other| {
            let partner = if other.get_father_handle() == Some(handle) {
                other.get_mother_handle()
            } else {
                other.get_father_handle()
            };
            OtherUnion {
                handle: other.handle.clone().unwrap_or_default(),
                spouse: card_of(db, partner),
                marriage: marriage_text(db, &other),
                children: other.get_child_ref_list().len(),
            }
        })
        .collect();
    Some(Spouse {
        card: card(db, &person),
        father: parents
            .as_ref()
            .and_then(|f| card_of(db, f.get_father_handle())),
        mother: parents
            .as_ref()
            .and_then(|f| card_of(db, f.get_mother_handle())),
        father_up: parents
            .as_ref()
            .and_then(|f| parents_up(db, f.get_father_handle())),
        mother_up: parents
            .as_ref()
            .and_then(|f| parents_up(db, f.get_mother_handle())),
        rank: families
            .iter()
            .position(|h| h == family)
            .map_or(0, |i| i + 1),
        unions: families.len(),
        other_unions,
    })
}

impl FamilySheet {
    /// The family view of the family `handle`.
    pub fn build(db: &dyn ReadDb, handle: &str) -> Option<Self> {
        let family: Family = db.get_family_from_handle(handle).ok()?;
        let (fill, border) = color_graph_family(db, &family);
        let mut events: Vec<EventLine> = family
            .get_event_ref_list()
            .iter()
            .filter_map(|event_ref| {
                let event = db.get_event_from_handle(event_ref.r#ref.as_deref()?).ok()?;
                let role = event_ref.get_role();
                let role = (!role.is_family()).then(|| role.to_string());
                Some(event_line(db, &event, "", role))
            })
            .collect();
        events.sort_by_key(|e| (e.sort_value == 0, e.sort_value));
        let marriage_citations = saga_calc::utils_db::get_marriage_or_fallback(db, &family, None)
            .ok()
            .flatten()
            .and_then(|found| found.event.handle)
            .and_then(|h| events.iter().find(|e| e.handle == h))
            .map(|e| e.citations.clone())
            .unwrap_or_default();
        let mut witnesses: Vec<(PersonCard, String)> = Vec::new();
        for event in &events {
            for (person, role) in &event.participants {
                if !witnesses.iter().any(|(p, _)| p.handle == person.handle) {
                    witnesses.push((person.clone(), role.clone()));
                }
            }
        }
        let children = family
            .get_child_ref_list()
            .iter()
            .filter_map(|child_ref| {
                Some(ChildLine {
                    card: card_of(db, child_ref.r#ref.as_ref())?,
                    father_relation: child_ref.frel.to_string(),
                    mother_relation: child_ref.mrel.to_string(),
                    birth: child_ref.frel.value() == ChildRefType::BIRTH
                        && child_ref.mrel.value() == ChildRefType::BIRTH,
                    family: child_ref
                        .r#ref
                        .as_ref()
                        .and_then(|h| db.get_person_from_handle(h).ok())
                        .and_then(|child| child.get_family_handle_list().first().cloned()),
                })
            })
            .collect();
        let notes = family
            .note_list
            .iter()
            .filter_map(|h| db.get_note_from_handle(h).ok())
            .map(|note| note.get())
            .collect();
        let media = family
            .media_list
            .iter()
            .filter_map(|media_ref| crate::records::lines::media_line(db, media_ref))
            .collect();
        Some(FamilySheet {
            handle: handle.to_owned(),
            saga_id: family.saga_id.clone().unwrap_or_default(),
            father: spouse(db, family.get_father_handle(), handle),
            mother: spouse(db, family.get_mother_handle(), handle),
            relationship: family.get_relationship().to_string(),
            private: family.private,
            tags: family
                .tag_list
                .iter()
                .filter_map(|h| db.get_tag_from_handle(h).ok())
                .map(|tag| {
                    (
                        tag.get_name().to_owned(),
                        crate::ui::colors::parse_color(tag.get_color()),
                    )
                })
                .collect(),
            fill: hex(&fill),
            border: hex(&border),
            marriage: marriage_text(db, &family),
            marriage_citations,
            events,
            witnesses,
            children,
            notes,
            media,
        })
    }
}
