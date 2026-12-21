//! Port of gramps/gen/lib/placeref.py

use serde_json::{Value, json};

use saga_date::Date;
use saga_i18n::glocale;

use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::datebase::DateBase;
use crate::locationbase::state_map;
use crate::refbase::RefBase;
use crate::secondaryobj::SecondaryObject;

/// `PlaceRef`: a link from a place to an enclosing place in the place hierarchy, with the date it held.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlaceRef {
    pub r#ref: Option<Handle>,
    pub date: Date,
}

impl RefBase for PlaceRef {
    fn reference(&self) -> Option<&Handle> {
        self.r#ref.as_ref()
    }
    fn reference_mut(&mut self) -> &mut Option<Handle> {
        &mut self.r#ref
    }
}

impl DateBase for PlaceRef {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl PlaceRef {
    /// `PlaceRef()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl BaseObject for PlaceRef {
    fn class_name(&self) -> &'static str {
        "PlaceRef"
    }

    fn serialize(&self) -> Value {
        json!([self.r#ref, self.serialize_date(false)])
    }

    fn get_object_state(&self) -> Value {
        json!({
            "ref": self.r#ref,
            "date": self.date.get_object_state(),
            "_class": "PlaceRef",
        })
    }

    /// The enclosing place. Gramps returns `("Place", None)` for a reference without a handle; Saga returns nothing, as a `HandleRef` always has a handle; see `port/notes.md`, M2.
    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        self.r#ref
            .iter()
            .map(|h| ("Place".to_owned(), h.clone()))
            .collect()
    }
}

impl FromState for PlaceRef {
    const CLASS_NAME: &'static str = "PlaceRef";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 2, "PlaceRef")?;
        self.r#ref = read::opt_string(&items[0], "ref")?;
        self.unserialize_date(&items[1])?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state_map(state, "PlaceRef")?;
        if let Some(v) = state.get("ref") {
            self.r#ref = read::opt_string(v, "ref")?;
        }
        if let Some(v) = state.get("date") {
            let mut date = Date::new();
            date.set_object_state(v)?;
            self.date = date;
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Place ref"),
            "properties": {
                "_class": {"enum": ["PlaceRef"]},
                "ref": {
                    "type": "string",
                    "title": tr("Handle"),
                    "maxLength": 50,
                },
                "date": Date::get_schema(),
            },
        })
    }
}

impl SecondaryObject for PlaceRef {
    /// `DIFFERENT` when the handle or the date (by sort value, as Gramps compares dates) differ, `IDENTICAL` when the serialized data are the same, `EQUAL` otherwise.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.r#ref != other.r#ref || !self.date.same_sortval(&other.date) {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
