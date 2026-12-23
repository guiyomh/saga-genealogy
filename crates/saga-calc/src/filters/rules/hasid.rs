//! Port of gramps/gen/filters/rules/_hasgrampsid.py: the object with a Gramps ID, and the `HasIdOf` rule of each namespace, which finds the handle of the ID when it is prepared.
//!
//! Gramps' `HasId` keeps `selected_handles` in a class attribute, shared by the instances that never set their own; every `HasIdOf` sets its own in `prepare`. Saga gives each rule its own set.

use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasId`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasId",
    labels: &[Msg::tr("ID:")],
    name: Msg::plain("Object with <Id>"),
    description: Msg::plain("Matches objects with a specified Gramps ID"),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: None,
    make: super::hasid::make,
};

/// `HasId`, and `HasIdOf`.
#[derive(Debug)]
pub struct HasId {
    base: RuleBase,
    /// `selected_handles`.
    selected_handles: Mutex<HashSet<Handle>>,
}

/// `HasId(arg, use_regex, use_case)`, and the `HasIdOf` classes.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasId {
        base: RuleBase::new(class, arg, use_regex, use_case),
        selected_handles: Mutex::new(HashSet::new()),
    })
}

fn handle_of<T: BasicPrimaryObject>(obj: Option<T>) -> Option<Handle> {
    obj.and_then(|o| o.handle().cloned())
}

impl Rule for HasId {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    /// `HasIdOf.prepare`: the handle of the object with the ID, in the table of the rule's namespace.
    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let module = self.base.class().module;
        if module.is_empty() {
            return Ok(());
        }
        let saga_id = self.base.arg(0)?;
        let handle = match module {
            "person" => handle_of(db.get_person_from_saga_id(&saga_id)?),
            "family" => handle_of(db.get_family_from_saga_id(&saga_id)?),
            "event" => handle_of(db.get_event_from_saga_id(&saga_id)?),
            "source" => handle_of(db.get_source_from_saga_id(&saga_id)?),
            "citation" => handle_of(db.get_citation_from_saga_id(&saga_id)?),
            "place" => handle_of(db.get_place_from_saga_id(&saga_id)?),
            "media" => handle_of(db.get_media_from_saga_id(&saga_id)?),
            "repository" => handle_of(db.get_repository_from_saga_id(&saga_id)?),
            "note" => handle_of(db.get_note_from_saga_id(&saga_id)?),
            _ => None,
        };
        *self
            .selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = handle.into_iter().collect();
        Ok(())
    }

    fn reset(&self) {
        self.selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        Some(
            self.selected_handles
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone(),
        )
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        Ok(self
            .selected_handles
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(&obj.handle()))
    }
}
