//! Port of gramps/gen/lib/attrbase.py
//!
//! Gramps `AttributeRootBase` holds a list of objects of its `_CLASS`; `AttributeBase` and `SrcAttributeBase` only set `_CLASS` to `Attribute` or `SrcAttribute`. Here [`AttributeRootBase`] is a trait whose associated `Attr` is that class, and [`AttributeBase`] and [`SrcAttributeBase`] are its two instances, implemented for every holder of the matching list.

use serde_json::Value;

use crate::attribute::{Attribute, AttributeRoot};
use crate::baseobj::{BaseObject, FromState, StateError, read};
use crate::reflist;
use crate::srcattribute::SrcAttribute;

/// `AttributeRootBase`: the attributes of an object.
pub trait AttributeRootBase {
    /// Gramps `_CLASS`.
    type Attr: AttributeRoot + BaseObject;

    /// The `attribute_list` attribute.
    fn attribute_list(&self) -> &Vec<Self::Attr>;
    fn attribute_list_mut(&mut self) -> &mut Vec<Self::Attr>;

    /// `AttributeRootBase.serialize`.
    fn serialize_attribute_list(&self) -> Value {
        Value::Array(
            self.attribute_list()
                .iter()
                .map(BaseObject::serialize)
                .collect(),
        )
    }

    /// `AttributeRootBase.unserialize`.
    fn unserialize_attribute_list(&mut self, data: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(data, "attribute_list")? {
            let mut attr = Self::Attr::default();
            attr.unserialize(item)?;
            list.push(attr);
        }
        *self.attribute_list_mut() = list;
        Ok(())
    }

    /// The states of the attributes, as `object_to_dict` writes the `attribute_list` of an object state.
    fn attribute_list_state(&self) -> Value {
        Value::Array(
            self.attribute_list()
                .iter()
                .map(BaseObject::get_object_state)
                .collect(),
        )
    }

    /// The attributes of an object state.
    fn attribute_list_from_state(&mut self, state: &Value) -> Result<(), StateError> {
        let mut list = Vec::new();
        for item in read::array(state, "attribute_list")? {
            let mut attr = Self::Attr::default();
            attr.set_object_state(item)?;
            list.push(attr);
        }
        *self.attribute_list_mut() = list;
        Ok(())
    }

    /// `add_attribute`.
    fn add_attribute(&mut self, attribute: Self::Attr) {
        self.attribute_list_mut().push(attribute);
    }

    /// `remove_attribute`: whether it was there. Gramps compares objects by identity (`in`, `list.remove`); Saga by value, so the first attribute equal to `attribute` is removed.
    fn remove_attribute(&mut self, attribute: &Self::Attr) -> bool
    where
        Self::Attr: PartialEq,
    {
        let list = self.attribute_list_mut();
        if let Some(i) = list.iter().position(|a| a == attribute) {
            list.remove(i);
            return true;
        }
        false
    }

    fn get_attribute_list(&self) -> &Vec<Self::Attr> {
        self.attribute_list()
    }

    fn set_attribute_list(&mut self, attribute_list: Vec<Self::Attr>) {
        *self.attribute_list_mut() = attribute_list;
    }

    /// `_merge_attribute_list`.
    fn merge_attribute_list(&mut self, acquisition: &dyn AttributeRootBase<Attr = Self::Attr>) {
        let addenda = acquisition.get_attribute_list().clone();
        reflist::merge_list(self.attribute_list_mut(), &addenda);
    }
}

/// `AttributeBase`: a list of `Attribute`.
pub trait AttributeBase: AttributeRootBase<Attr = Attribute> {}

impl<T: AttributeRootBase<Attr = Attribute> + ?Sized> AttributeBase for T {}

/// `SrcAttributeBase`: a list of `SrcAttribute`.
pub trait SrcAttributeBase: AttributeRootBase<Attr = SrcAttribute> {}

impl<T: AttributeRootBase<Attr = SrcAttribute> + ?Sized> SrcAttributeBase for T {}
