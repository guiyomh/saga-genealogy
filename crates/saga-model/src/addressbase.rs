//! Port of gramps/gen/lib/addressbase.py

use serde_json::Value;

use crate::address::Address;
use crate::baseobj::{BaseObject, Equivalence, FromState, StateError, read};
use crate::secondaryobj::SecondaryObject;

/// `AddressBase`: the postal addresses of an object (a person, a repository).
///
/// Gramps `serialize` and `unserialize` of the mixin are `serialize_addresses` and `unserialize_addresses`.
pub trait AddressBase {
    /// The `address_list` attribute.
    fn address_list(&self) -> &Vec<Address>;
    fn address_list_mut(&mut self) -> &mut Vec<Address>;

    /// `AddressBase.serialize`.
    fn serialize_addresses(&self) -> Value {
        Value::Array(
            self.address_list()
                .iter()
                .map(BaseObject::serialize)
                .collect(),
        )
    }

    /// `AddressBase.unserialize`.
    fn unserialize_addresses(&mut self, data: &Value) -> Result<(), StateError> {
        let addresses = read::array(data, "address_list")?
            .iter()
            .map(|item| {
                let mut address = Address::new();
                address.unserialize(item)?;
                Ok(address)
            })
            .collect::<Result<Vec<_>, StateError>>()?;
        *self.address_list_mut() = addresses;
        Ok(())
    }

    fn get_address_list(&self) -> &Vec<Address> {
        self.address_list()
    }

    fn set_address_list(&mut self, address_list: Vec<Address>) {
        *self.address_list_mut() = address_list;
    }

    /// `_merge_address_list`: each address of the acquisition is merged into the first equal one of the addresses this object had before, dropped if one is identical, appended otherwise.
    fn merge_address_list(&mut self, acquisition: &dyn AddressBase) {
        let original = self.address_list().len();
        for addendum in acquisition.get_address_list() {
            let mut found = false;
            for i in 0..original {
                let address = &mut self.address_list_mut()[i];
                match address.is_equivalent(addendum) {
                    Equivalence::Identical => {
                        found = true;
                        break;
                    }
                    Equivalence::Equal => {
                        address.merge(addendum);
                        found = true;
                        break;
                    }
                    Equivalence::Different => {}
                }
            }
            if !found {
                self.address_list_mut().push(addendum.clone());
            }
        }
    }

    fn add_address(&mut self, address: Address) {
        self.address_list_mut().push(address);
    }

    /// `remove_address`: whether the address was in the list. Gramps finds the address by identity (`Address` has no `__eq__`), so Saga takes its position; see `port/notes.md`, M2.
    fn remove_address(&mut self, index: usize) -> bool {
        if index < self.address_list().len() {
            self.address_list_mut().remove(index);
            true
        } else {
            false
        }
    }
}
