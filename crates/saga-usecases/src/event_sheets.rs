//! An event that several people have: whose sheets it is on, and taking it off one of them (Saga additions, `port/notes.md`, M9).

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::eventbase::EventBase;

use crate::edit::{Saved, person_name};
use crate::i18n::tr;

/// Someone whose sheet shows an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnSheet {
    pub person: Handle,
    pub name: String,
    /// The event is theirs, or their union's: they are not a witness only.
    pub own: bool,
}

/// The people whose sheet shows the event: those who refer to it, and the spouses of the unions that do. Those whose event it is come first.
pub fn on_sheets(db: &DbGeneric, event: &str) -> Vec<OnSheet> {
    let mut found: Vec<OnSheet> = Vec::new();
    let mut add = |person: &Handle, own: Option<bool>| {
        let Ok(object) = db.get_person_from_handle(person) else {
            return;
        };
        let own = own.unwrap_or_else(|| {
            let mut refs = object.get_event_ref_list().iter();
            refs.any(|r| r.r#ref.as_deref() == Some(event) && r.get_role().is_primary())
        });
        match found.iter_mut().find(|p| p.person == *person) {
            Some(known) => known.own |= own,
            None => found.push(OnSheet {
                person: person.clone(),
                name: person_name(&object),
                own,
            }),
        }
    };
    for (class, handle) in db.find_backlink_handles(event, Some(&["Person", "Family"])) {
        if class == "Person" {
            add(&handle, None);
        } else if let Ok(family) = db.get_family_from_handle(&handle) {
            for spouse in [family.get_father_handle(), family.get_mother_handle()] {
                if let Some(spouse) = spouse.filter(|h| !h.is_empty()) {
                    add(spouse, Some(true));
                }
            }
        }
    }
    found.sort_by_key(|p| !p.own);
    found
}

/// Whether the event can be taken off the sheet of `person` and stay in the tree: they refer to it, and it is someone else's too.
pub fn can_leave(db: &DbGeneric, event: &str, person: &str) -> bool {
    let refers = db.get_person_from_handle(person).is_ok_and(|p| {
        let mut refs = p.get_event_ref_list().iter();
        refs.any(|r| r.r#ref.as_deref() == Some(event))
    });
    refers
        && on_sheets(db, event)
            .iter()
            .any(|p| p.own && p.person != person)
}

/// Take the event off the sheet of `person`: the event stays with the others. `None` when it cannot be ([`can_leave`]).
pub fn leave(db: &mut DbGeneric, event: &str, person: &str) -> Saved {
    if !can_leave(db, event, person) {
        return Ok(None);
    }
    let msg = tr("Modify Event");
    db.with_txn(&msg, |db, trans| {
        let mut person = db.get_person_from_handle(person)?;
        person
            .event_ref_list_mut()
            .retain(|r| r.r#ref.as_deref() != Some(event));
        db.set_birth_death_index(&mut person)?;
        db.commit_person(&mut person, trans, None);
        Ok(Some(msg.clone()))
    })
}
