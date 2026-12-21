//! Port of the gramps/gen/lib/test/merge_test.py classes `EventCheck` and `FamilyCheck`, with the mixin tests they use (`PrivacyBaseTest`, `NoteBaseTest`, `MediaBaseTest`, `AttrBaseTest`), and of the non-database part of `serialize_test.py` (`EventCheck`, `FamilyCheck`: `BaseCheck.test_data_to_object`).
//!
//! `CitationBaseTest.test_citation_merge` adds the handle of a new `Citation`, `None` in Gramps and the empty handle here. `DatabaseCheck` of `serialize_test.py` and the cases of `schema_test.py` read `example.gramps`, which needs the XML import of milestone M3. Gramps passes an integer to `Attribute.set_value`; Saga takes the string "10".

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::baseobj::{BaseObject, FromState};
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::json_utils;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::notebase::NoteBase;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::{AttributeType, GrampsType};

/// The `merge` of a primary object, which is inherent and not a trait method.
trait Merge {
    fn merge_with(&mut self, other: &Self);
}

impl Merge for saga_model::event::Event {
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
}

impl Merge for saga_model::family::Family {
    fn merge_with(&mut self, other: &Self) {
        self.merge(other);
    }
}

/// `PrivacyBaseTest.test_privacy_merge`.
fn privacy_base_test<T: Merge + BaseObject + PrivacyBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    assert_eq!(phoenix.serialize(), titanic.serialize());
    titanic.set_privacy(true);
    ref_obj.set_privacy(true);
    phoenix.merge_with(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `NoteBaseTest.test_note_merge`.
fn note_base_test<T: Merge + BaseObject + NoteBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    titanic.add_note("123456".to_owned());
    ref_obj.add_note("123456".to_owned());
    phoenix.merge_with(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `Citation()` with a reference and a page, as the Gramps tests build it; its handle is `None` in Gramps, the empty handle here (handle lists hold strings), as in `sources_merge_test.rs`.
fn citation_handle(source: &str, page: &str) -> String {
    let mut citation = Citation::new();
    citation.set_reference_handle(Some(source.to_owned()));
    if !page.is_empty() {
        citation.set_page(page.to_owned());
    }
    citation.handle.clone().unwrap_or_default()
}

/// `CitationBaseTest.test_citation_merge`.
fn citation_base_test<T: Merge + BaseObject + CitationBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    let handle = citation_handle("123456", "p.10");
    titanic.add_citation(handle.clone());
    ref_obj.add_citation(handle);
    phoenix.merge_with(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `MediaBaseTest.test_media_merge`.
fn media_base_test<T: Merge + BaseObject + MediaBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    let mut mediaref = MediaRef::new();
    mediaref.set_reference_handle(Some("123456".to_owned()));
    titanic.add_media_reference(mediaref.clone());
    ref_obj.add_media_reference(mediaref);
    phoenix.merge_with(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `AttrBaseTest.test_attribute_merge`.
fn attr_base_test<T: Merge + BaseObject + AttributeRootBase<Attr = Attribute>>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    let mut attr = Attribute::new();
    attr.set_type(AttributeType::from_value(AttributeType::AGE));
    attr.set_value("10".to_owned());
    titanic.add_attribute(attr.clone());
    ref_obj.add_attribute(attr);
    phoenix.merge_with(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `serialize_test.BaseCheck.test_data_to_object`: a new object round-trips through its state. Saga's `data_to_object` builds a new object; Gramps returns the cached one (`id` equal), which has no counterpart here.
fn test_data_to_object<T: FromState + BaseObject>() {
    let object = T::default();
    let data = json_utils::object_to_dict(&object);
    assert!(data["handle"].is_null());
    let obj = json_utils::data_to_object(&data).unwrap();
    assert_eq!(object.serialize(), obj.serialize());
}

mod event_check {
    use super::*;
    use saga_model::event::Event;

    /// `setUp`: `Event(self.phoenix)` copies the event.
    fn set_up() -> (Event, Event, Event) {
        let mut phoenix = Event::new();
        phoenix.set_description("hello world");
        let titanic = phoenix.clone();
        let ref_obj = phoenix.clone();
        (phoenix, titanic, ref_obj)
    }

    #[test]
    fn test_privacy_merge() {
        let (p, t, r) = set_up();
        privacy_base_test(p, t, r);
    }

    #[test]
    fn test_note_merge() {
        let (p, t, r) = set_up();
        note_base_test(p, t, r);
    }

    #[test]
    fn test_citation_merge() {
        let (p, t, r) = set_up();
        citation_base_test(p, t, r);
    }

    #[test]
    fn test_media_merge() {
        let (p, t, r) = set_up();
        media_base_test(p, t, r);
    }

    #[test]
    fn test_attribute_merge() {
        let (p, t, r) = set_up();
        attr_base_test(p, t, r);
    }

    /// `serialize_test.EventCheck`.
    #[test]
    fn test_data_to_object() {
        super::test_data_to_object::<Event>();
    }
}

mod family_check {
    use super::*;
    use saga_model::childref::ChildRef;
    use saga_model::eventbase::EventBase;
    use saga_model::eventref::EventRef;
    use saga_model::family::Family;
    use saga_model::ldsord::LdsOrd;
    use saga_model::ldsordbase::LdsOrdBase;
    use saga_model::primaryobj::BasicPrimaryObject;
    use saga_model::{ChildRefType, EventRoleType, FamilyRelType};

    fn family() -> Family {
        let mut family = Family::new();
        family.set_father_handle(Some("123456".to_owned()));
        family.set_mother_handle(Some("654321".to_owned()));
        family.set_relationship(FamilyRelType::from_value(FamilyRelType::MARRIED));
        family
    }

    fn set_up() -> (Family, Family, Family) {
        (family(), family(), family())
    }

    fn child_ref(handle: &str) -> ChildRef {
        let mut childref = ChildRef::new();
        childref.set_reference_handle(Some(handle.to_owned()));
        childref
    }

    fn event_ref_role(role: i32) -> EventRef {
        let mut eventref = EventRef::new();
        eventref.set_role(EventRoleType::from_value(role));
        eventref
    }

    fn event_ref(handle: &str) -> EventRef {
        let mut eventref = EventRef::new();
        eventref.set_reference_handle(Some(handle.to_owned()));
        eventref
    }

    #[test]
    fn test_privacy_merge() {
        let (p, t, r) = set_up();
        privacy_base_test(p, t, r);
    }

    #[test]
    fn test_note_merge() {
        let (p, t, r) = set_up();
        note_base_test(p, t, r);
    }

    #[test]
    fn test_citation_merge() {
        let (p, t, r) = set_up();
        citation_base_test(p, t, r);
    }

    #[test]
    fn test_media_merge() {
        let (p, t, r) = set_up();
        media_base_test(p, t, r);
    }

    #[test]
    fn test_attribute_merge() {
        let (p, t, r) = set_up();
        attr_base_test(p, t, r);
    }

    #[test]
    fn test_relation_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.set_relationship(FamilyRelType::from_value(FamilyRelType::UNKNOWN));
        titanic.set_relationship(FamilyRelType::from_value(FamilyRelType::UNMARRIED));
        ref_obj.set_relationship(FamilyRelType::from_value(FamilyRelType::UNMARRIED));
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_eventref_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let evtref = event_ref_role(EventRoleType::WITNESS);
        titanic.add_event_ref(evtref.clone());
        ref_obj.add_event_ref(evtref);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_ldsord_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut ldsord = LdsOrd::new();
        ldsord.set_temple("London");
        titanic.add_lds_ord(ldsord.clone());
        ref_obj.add_lds_ord(ldsord);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_childref_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let childref = child_ref("123456");
        titanic.add_child_ref(childref.clone());
        ref_obj.add_child_ref(childref);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_mergechildref_identical() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_child_ref(child_ref("123456"));
        titanic.add_child_ref(child_ref("123456"));
        ref_obj.add_child_ref(child_ref("123456"));
        phoenix.merge_child_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_mergechildref_equal() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut childref2 = child_ref("123456");
        childref2.add_note("N1".to_owned());
        let mut childref3 = child_ref("123456");
        childref3.add_note("N1".to_owned());
        phoenix.add_child_ref(child_ref("123456"));
        titanic.add_child_ref(childref2);
        ref_obj.add_child_ref(childref3);
        phoenix.merge_child_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_mergechildref_different() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_child_ref(child_ref("123456"));
        titanic.add_child_ref(child_ref("654321"));
        ref_obj.add_child_ref(child_ref("123456"));
        ref_obj.add_child_ref(child_ref("654321"));
        phoenix.merge_child_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_childref_absent() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_child_ref(child_ref("234567"));
        phoenix.add_child_ref(child_ref("345678"));
        ref_obj.add_child_ref(child_ref("765432"));
        ref_obj.add_child_ref(child_ref("345678"));
        phoenix.replace_handle_reference("Person", "234567", "765432");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_childref_identical() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_child_ref(child_ref("234567"));
        phoenix.add_child_ref(child_ref("765432"));
        ref_obj.add_child_ref(child_ref("765432"));
        phoenix.replace_handle_reference("Person", "234567", "765432");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_childref_equal() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut childref1 = child_ref("234567");
        childref1.set_privacy(true);
        let mut childref3 = child_ref("765432");
        childref3.set_privacy(true);
        phoenix.add_child_ref(childref1);
        phoenix.add_child_ref(child_ref("765432"));
        ref_obj.add_child_ref(childref3);
        phoenix.replace_handle_reference("Person", "234567", "765432");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    /// Gramps notes that this case is impossible: `is_equivalent` is only DIFFERENT when the handles differ.
    #[test]
    fn test_replace_childref_different() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut childref1 = child_ref("234567");
        childref1.set_mother_relation(ChildRefType::from_string("Adopted"));
        phoenix.add_child_ref(childref1);
        phoenix.add_child_ref(child_ref("765432"));
        ref_obj.add_child_ref(child_ref("765432"));
        phoenix.replace_handle_reference("Person", "234567", "765432");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_mergeeventref_identical() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref_role(EventRoleType::WITNESS));
        titanic.add_event_ref(event_ref_role(EventRoleType::WITNESS));
        ref_obj.add_event_ref(event_ref_role(EventRoleType::WITNESS));
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_mergeeventref_equal() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        let mut eventref2 = event_ref_role(EventRoleType::WITNESS);
        eventref2.add_note("N1".to_owned());
        let mut eventref3 = event_ref_role(EventRoleType::WITNESS);
        eventref3.add_note("N1".to_owned());
        phoenix.add_event_ref(event_ref_role(EventRoleType::WITNESS));
        titanic.add_event_ref(eventref2);
        ref_obj.add_event_ref(eventref3);
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_mergeeventref_different() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref_role(EventRoleType::WITNESS));
        titanic.add_event_ref(event_ref_role(EventRoleType::CLERGY));
        ref_obj.add_event_ref(event_ref_role(EventRoleType::WITNESS));
        ref_obj.add_event_ref(event_ref_role(EventRoleType::CLERGY));
        phoenix.merge_event_ref_list(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_event_absent() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(event_ref("234567"));
        phoenix.replace_handle_reference("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_event_identical() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(event_ref("654321"));
        phoenix.replace_handle_reference("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_event_equal() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut eventref1 = event_ref("123456");
        eventref1.set_privacy(true);
        let mut eventref3 = event_ref("654321");
        eventref3.set_privacy(true);
        phoenix.add_event_ref(eventref1);
        phoenix.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(eventref3);
        phoenix.replace_handle_reference("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_event_different() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut eventref1 = event_ref("123456");
        eventref1.set_role(EventRoleType::from_value(EventRoleType::WITNESS));
        let mut eventref3 = event_ref("654321");
        eventref3.set_role(EventRoleType::from_value(EventRoleType::WITNESS));
        phoenix.add_event_ref(eventref1);
        phoenix.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(eventref3);
        ref_obj.add_event_ref(event_ref("654321"));
        phoenix.replace_handle_reference("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_event_order_first() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("234567"));
        phoenix.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(event_ref("123456"));
        ref_obj.add_event_ref(event_ref("234567"));
        phoenix.replace_handle_reference("Event", "654321", "123456");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_replace_event_order_last() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix.add_event_ref(event_ref("123456"));
        phoenix.add_event_ref(event_ref("234567"));
        phoenix.add_event_ref(event_ref("654321"));
        ref_obj.add_event_ref(event_ref("234567"));
        ref_obj.add_event_ref(event_ref("654321"));
        phoenix.replace_handle_reference("Event", "123456", "654321");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    /// `serialize_test.FamilyCheck`.
    #[test]
    fn test_data_to_object() {
        super::test_data_to_object::<Family>();
    }
}
