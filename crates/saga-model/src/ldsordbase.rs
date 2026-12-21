//! Port of gramps/gen/lib/ldsordbase.py

use serde_json::Value;

use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::ldsord::LdsOrd;
use crate::secondaryobj::SecondaryObject;

/// `LdsOrdBase`: an object with a list of LDS ordinances.
pub trait LdsOrdBase {
    /// The `lds_ord_list` attribute.
    fn lds_ord_list(&self) -> &Vec<LdsOrd>;
    fn lds_ord_list_mut(&mut self) -> &mut Vec<LdsOrd>;

    /// `LdsOrdBase.serialize`.
    fn serialize_lds_ord_list(&self) -> Value {
        Value::Array(
            self.lds_ord_list()
                .iter()
                .map(BaseObject::serialize)
                .collect(),
        )
    }

    /// `LdsOrdBase.unserialize`.
    fn unserialize_lds_ord_list(&mut self, data: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(data, "lds_ord_list")? {
            let mut lds_ord = LdsOrd::default();
            lds_ord.unserialize(item)?;
            list.push(lds_ord);
        }
        *self.lds_ord_list_mut() = list;
        Ok(())
    }

    /// `add_lds_ord`.
    fn add_lds_ord(&mut self, lds_ord: LdsOrd) {
        self.lds_ord_list_mut().push(lds_ord);
    }

    /// `remove_lds_ord`: whether it was in the list. Gramps finds the object by identity; Saga names it by its position. See `port/notes.md`, M2.
    fn remove_lds_ord(&mut self, index: usize) -> bool {
        let list = self.lds_ord_list_mut();
        if index < list.len() {
            list.remove(index);
            true
        } else {
            false
        }
    }

    fn get_lds_ord_list(&self) -> &Vec<LdsOrd> {
        self.lds_ord_list()
    }

    fn set_lds_ord_list(&mut self, lds_ord_list: Vec<LdsOrd>) {
        *self.lds_ord_list_mut() = lds_ord_list;
    }

    /// `_merge_lds_ord_list`: each ordinance of the acquisition is merged into the first equivalent one among the ordinances this object had before, or appended.
    fn merge_lds_ord_list(&mut self, acquisition: &dyn LdsOrdBase) {
        let original = self.lds_ord_list().len();
        for addendum in acquisition.get_lds_ord_list() {
            let mut found = false;
            for i in 0..original {
                let ldsord = &mut self.lds_ord_list_mut()[i];
                match ldsord.is_equivalent(addendum) {
                    Equivalence::Identical => {
                        found = true;
                        break;
                    }
                    Equivalence::Equal => {
                        ldsord.merge(addendum);
                        found = true;
                        break;
                    }
                    Equivalence::Different => {}
                }
            }
            if !found {
                self.lds_ord_list_mut().push(addendum.clone());
            }
        }
    }
}
