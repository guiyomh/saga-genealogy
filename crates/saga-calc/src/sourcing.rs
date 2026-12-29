//! How well the civil status of a person is sourced: Saga's own (`port/notes.md`, M7, M8 and "Records to find"), Gramps has nothing like it. The lights of the person list, the badge of the person sheet and the lights of the fan chart all follow this rule.

use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventtype::EventType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;

use crate::dbread::ReadDb;
use crate::records::{self, Level, Reached};
use crate::utils_db::{get_birth_or_fallback, get_death_or_fallback, get_marriage_or_fallback};

/// How well the vital events are sourced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sourcing {
    /// Every record expected of the person has reached the level the tree wants ([`records::wanted`]).
    Complete,
    /// At least one has a source, be it another than the record.
    Partial,
    /// None has one.
    None,
}

impl Sourcing {
    /// The light of records that have reached these levels.
    pub fn of(records: &[Reached], wanted: Level) -> Sourcing {
        if records.iter().all(|r| r.level.is_none() && !r.other) {
            Sourcing::None
        } else if records.iter().all(|r| r.level >= Some(wanted)) {
            Sourcing::Complete
        } else {
            Sourcing::Partial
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
    let wanted = records::wanted(db);
    let reached: Vec<Reached> = records::expected(db, person)
        .iter()
        .map(|record| record.reached(db, wanted))
        .collect();
    Sourcing::of(&reached, wanted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lights_follow_the_wanted_level() {
        use Level::{Image, Sourced};
        let light = |levels: &[Option<Level>], wanted| {
            let records: Vec<Reached> = levels
                .iter()
                .map(|level| Reached {
                    level: *level,
                    ..Reached::default()
                })
                .collect();
            Sourcing::of(&records, wanted)
        };
        assert_eq!(light(&[], Sourced), Sourcing::None);
        assert_eq!(light(&[None, None], Sourced), Sourcing::None);
        assert_eq!(light(&[Some(Sourced), None], Sourced), Sourcing::Partial);
        assert_eq!(
            light(&[Some(Sourced), Some(Image)], Sourced),
            Sourcing::Complete
        );
        assert_eq!(
            light(&[Some(Sourced), Some(Image)], Image),
            Sourcing::Partial
        );
        let other = Reached {
            other: true,
            ..Reached::default()
        };
        assert_eq!(Sourcing::of(&[other], Sourced), Sourcing::Partial);
    }
}
