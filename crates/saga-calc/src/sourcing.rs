//! How well the civil status of a person is sourced: Saga's own (`port/notes.md`, M7 and M8), Gramps has nothing like it. The lights of the person list, the badge of the person sheet and the lights of the fan chart all follow this rule.

use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::dbread::ReadDb;
use crate::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};

/// How well the vital events are sourced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sourcing {
    /// Every vital event the tree holds has a citation.
    Complete,
    /// Some have one.
    Partial,
    /// None has one, or there is no vital event.
    None,
}

impl Sourcing {
    /// The sourcing of `total` vital events, `cited` of which have a citation.
    pub fn of_counts(cited: usize, total: usize) -> Sourcing {
        match cited {
            0 => Sourcing::None,
            c if c == total => Sourcing::Complete,
            _ => Sourcing::Partial,
        }
    }
}

/// The kind of a vital event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vital {
    /// The birth, or the event standing for it (`get_birth_or_fallback`).
    Birth,
    /// A baptism or a christening.
    Baptism,
    /// The marriage of one of their families, or the event standing for it (`get_marriage_or_fallback`): a decision of the user, 2026-12-25.
    Marriage,
    /// The death, or the event standing for it (`get_death_or_fallback`).
    Death,
    /// A burial or a cremation.
    Burial,
}

/// The vital events of a person, with their kind, the marriages of all their families between the baptism and the death; an event counts once.
pub fn vital_events(db: &dyn ReadDb, person: &Person) -> Vec<(Vital, Event)> {
    let mut found: Vec<(Vital, Event)> = Vec::new();
    let mut push = |kind: Vital, event: Event| {
        if !found.iter().any(|(_, e)| e.handle == event.handle) {
            found.push((kind, event));
        }
    };
    let primary_of = |types: &[i32]| -> Option<Event> {
        person
            .get_event_ref_list()
            .iter()
            .filter(|r| r.get_role().is_primary())
            .filter_map(|r| r.r#ref.as_ref())
            .filter_map(|h| db.get_event_from_handle(h).ok())
            .find(|event| types.iter().any(|t| event.get_type().value() == *t))
    };
    if let Some(birth) = get_birth_or_fallback(db, person, None).ok().flatten() {
        push(Vital::Birth, birth.event);
    }
    if let Some(event) = primary_of(&[EventType::BAPTISM, EventType::CHRISTEN]) {
        push(Vital::Baptism, event);
    }
    for family in person.get_family_handle_list() {
        if let Ok(family) = db.get_family_from_handle(family)
            && let Some(marriage) = get_marriage_or_fallback(db, &family, None).ok().flatten()
        {
            push(Vital::Marriage, marriage.event);
        }
    }
    if let Some(death) = get_death_or_fallback(db, person, None).ok().flatten() {
        push(Vital::Death, death.event);
    }
    if let Some(event) = primary_of(&[EventType::BURIAL, EventType::CREMATION]) {
        push(Vital::Burial, event);
    }
    found
}

/// The civil status sourcing of a person.
pub fn sourcing(db: &dyn ReadDb, person: &Person) -> Sourcing {
    let vitals = vital_events(db, person);
    let cited = vitals
        .iter()
        .filter(|(_, e)| !e.citation_list.is_empty())
        .count();
    Sourcing::of_counts(cited, vitals.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lights_follow_the_cited_events() {
        assert_eq!(Sourcing::of_counts(0, 0), Sourcing::None);
        assert_eq!(Sourcing::of_counts(0, 2), Sourcing::None);
        assert_eq!(Sourcing::of_counts(1, 2), Sourcing::Partial);
        assert_eq!(Sourcing::of_counts(2, 2), Sourcing::Complete);
    }
}
