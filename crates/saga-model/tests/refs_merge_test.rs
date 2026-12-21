//! Port of the gramps/gen/lib/test/merge_test.py classes for attributes and secondary references: `AttributeCheck`, `AttributeBaseCheck`, `EventRefCheck`, `MediaBaseCheck`, `MediaRefCheck`, `RepoRefCheck`, with the mixin tests they use (`PrivacyBaseTest`, `NoteBaseTest`, `AttrBaseTest`, `MediaBaseTest`, `CitationBaseTest`).
//!
//! `CitationBaseTest` and `EventRefCheck.test_replace` add `citation.handle` of a new `Citation`, which is `None` in Gramps; Saga handle lists hold strings, so they add the empty handle, which plays the same part. Gramps passes an integer to `set_value` and a string to `set_rectangle`; Saga takes the string "10" and the four integers.

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::baseobj::Equivalence;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::eventref::EventRef;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::notebase::NoteBase;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::reporef::RepoRef;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::{AttributeType, EventRoleType, GrampsType};

/// `PrivacyBaseTest.test_privacy_merge`.
fn privacy_base_test<T: SecondaryObject + PrivacyBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    assert_eq!(phoenix.serialize(), titanic.serialize());
    titanic.set_privacy(true);
    ref_obj.set_privacy(true);
    phoenix.merge(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `NoteBaseTest.test_note_merge`.
fn note_base_test<T: SecondaryObject + NoteBase>(mut phoenix: T, mut titanic: T, mut ref_obj: T) {
    let note_handle = "123456";
    titanic.add_note(note_handle.to_owned());
    ref_obj.add_note(note_handle.to_owned());
    phoenix.merge(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// The handle of a new `Citation` of the source `source`, page `page`: Gramps `None`, the empty handle here.
fn citation_handle(source: &str, page: &str) -> String {
    let mut citation = Citation::new();
    citation.set_reference_handle(Some(source.to_owned()));
    citation.set_page(page.to_owned());
    citation.handle.clone().unwrap_or_default()
}

/// `CitationBaseTest.test_citation_merge`.
fn citation_base_test<T: SecondaryObject + CitationBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    let handle = citation_handle("123456", "p.10");
    titanic.add_citation(handle.clone());
    ref_obj.add_citation(handle);
    phoenix.merge(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

fn age_10() -> Attribute {
    let mut attr = Attribute::new();
    attr.set_type(AttributeType::from_value(AttributeType::AGE));
    attr.set_value("10".to_owned());
    attr
}

/// `AttrBaseTest.test_attribute_merge`.
fn attr_base_test<T: SecondaryObject + AttributeRootBase<Attr = Attribute>>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
) {
    let attr = age_10();
    titanic.add_attribute(attr.clone());
    ref_obj.add_attribute(attr);
    phoenix.merge(&titanic);
    assert_eq!(phoenix.serialize(), ref_obj.serialize());
}

/// `MediaBaseTest.test_media_merge`, for an object whose `merge` is given (Gramps runs it on `Media`, `Source`, `Person`…, ported later; it runs here on a bare `MediaBase`, `Holder`, merged through `_merge_media_list`).
fn media_base_test<T: MediaBase>(
    mut phoenix: T,
    mut titanic: T,
    mut ref_obj: T,
    merge: fn(&mut T, &T),
) {
    let mut mediaref = MediaRef::new();
    mediaref.set_reference_handle(Some("123456".to_owned()));
    titanic.add_media_reference(mediaref.clone());
    ref_obj.add_media_reference(mediaref);
    merge(&mut phoenix, &titanic);
    assert_eq!(
        phoenix.serialize_media_list(),
        ref_obj.serialize_media_list()
    );
}

/// A bare `MediaBase` or `AttributeBase`, as the Gramps tests instantiate them.
#[derive(Default)]
struct Holder {
    media_list: Vec<MediaRef>,
    attribute_list: Vec<Attribute>,
}

impl MediaBase for Holder {
    fn media_list(&self) -> &Vec<MediaRef> {
        &self.media_list
    }
    fn media_list_mut(&mut self) -> &mut Vec<MediaRef> {
        &mut self.media_list
    }
}

impl AttributeRootBase for Holder {
    type Attr = Attribute;
    fn attribute_list(&self) -> &Vec<Attribute> {
        &self.attribute_list
    }
    fn attribute_list_mut(&mut self) -> &mut Vec<Attribute> {
        &mut self.attribute_list
    }
}

#[test]
fn media_base_test_on_media_base() {
    media_base_test(
        Holder::default(),
        Holder::default(),
        Holder::default(),
        |a, b| a.merge_media_list(b),
    );
}

mod attribute_check {
    use super::*;

    fn set_up() -> (Attribute, Attribute, Attribute) {
        let phoenix = age_10();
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
    fn test_type_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Identical);
        titanic.set_type(AttributeType::from_value(AttributeType::MOTHER_AGE));
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_value_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_value("12".to_owned());
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Equal);
    }

    #[test]
    fn test_value_merge() {
        let (mut phoenix, mut titanic, ref_obj) = set_up();
        titanic.set_value("12".to_owned());
        phoenix.merge(&titanic);
        assert!(phoenix.is_equal(&ref_obj));
    }
}

mod attribute_base_check {
    use super::*;

    fn set_up() -> (Holder, Holder, Holder) {
        let mut phoenix = Holder::default();
        phoenix.add_attribute(age_10());
        (phoenix, Holder::default(), Holder::default())
    }

    #[test]
    fn test_identical() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let attr = age_10();
        ref_list.add_attribute(attr.clone());
        titanic.add_attribute(attr);
        phoenix.merge_attribute_list(&titanic);
        assert_eq!(
            phoenix.serialize_attribute_list(),
            ref_list.serialize_attribute_list()
        );
    }

    #[test]
    fn test_equal() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let mut attr = age_10();
        attr.add_note("123456".to_owned());
        titanic.add_attribute(attr.clone());
        ref_list.add_attribute(attr);
        phoenix.merge_attribute_list(&titanic);
        assert_eq!(
            phoenix.serialize_attribute_list(),
            ref_list.serialize_attribute_list()
        );
    }

    #[test]
    fn test_different() {
        let (mut phoenix, mut titanic, _) = set_up();
        let mut attr = age_10();
        attr.set_value("12".to_owned());
        titanic.add_attribute(attr.clone());
        let mut ref_list = Holder {
            attribute_list: phoenix.attribute_list.clone(),
            ..Holder::default()
        };
        ref_list.add_attribute(attr);
        phoenix.merge_attribute_list(&titanic);
        assert_eq!(
            phoenix.serialize_attribute_list(),
            ref_list.serialize_attribute_list()
        );
    }
}

mod event_ref_check {
    use super::*;

    fn set_up() -> (EventRef, EventRef, EventRef) {
        let mut phoenix = EventRef::new();
        phoenix.set_reference_handle(Some("123456".to_owned()));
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
    fn test_attribute_merge() {
        let (p, t, r) = set_up();
        attr_base_test(p, t, r);
    }

    #[test]
    fn test_handle_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Identical);
        titanic.set_reference_handle(Some("654321".to_owned()));
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_role_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_role(EventRoleType::from_value(EventRoleType::WITNESS));
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Equal);
    }

    #[test]
    fn test_replace() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        let mut attr1 = age_10();
        attr1.add_citation(citation_handle("123456", "p.10"));
        attr1.add_citation(citation_handle("234567", "p.20"));
        let mut attr2 = age_10();
        attr2.add_citation(citation_handle("123456", "p.10"));
        attr2.add_citation(citation_handle("654321", "p.20"));
        phoenix.add_attribute(attr1);
        ref_obj.add_attribute(attr2);
        phoenix.replace_citation_references("234567", "654321");
        assert!(phoenix.is_equal(&ref_obj));
    }
}

mod media_base_check {
    use super::*;

    fn media_ref(handle: &str, rect: [i32; 4]) -> MediaRef {
        let mut mediaref = MediaRef::new();
        mediaref.set_reference_handle(Some(handle.to_owned()));
        mediaref.set_rectangle(Some(rect));
        mediaref
    }

    fn set_up() -> (Holder, Holder, Holder) {
        let mut phoenix = Holder::default();
        phoenix.add_media_reference(media_ref("123456", [10, 10, 90, 90]));
        (phoenix, Holder::default(), Holder::default())
    }

    fn assert_same(a: &Holder, b: &Holder) {
        assert_eq!(a.serialize_media_list(), b.serialize_media_list());
    }

    #[test]
    fn test_merge_identical() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let mediaref = media_ref("123456", [10, 10, 90, 90]);
        titanic.add_media_reference(mediaref.clone());
        ref_list.add_media_reference(mediaref);
        phoenix.merge_media_list(&titanic);
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_merge_equal() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let mut mediaref = media_ref("123456", [10, 10, 90, 90]);
        mediaref.set_privacy(true);
        titanic.add_media_reference(mediaref.clone());
        ref_list.add_media_reference(mediaref);
        phoenix.merge_media_list(&titanic);
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_merge_different() {
        let (mut phoenix, mut titanic, mut ref_list) = set_up();
        let mediaref1 = media_ref("123456", [10, 10, 90, 90]);
        let mediaref2 = media_ref("123456", [20, 10, 90, 90]);
        titanic.add_media_reference(mediaref2.clone());
        ref_list.add_media_reference(mediaref1);
        ref_list.add_media_reference(mediaref2);
        phoenix.merge_media_list(&titanic);
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_replace_absent() {
        let (mut phoenix, _, mut ref_list) = set_up();
        ref_list.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        phoenix.replace_media_references("123456", "654321");
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_replace_identical() {
        let (mut phoenix, _, mut ref_list) = set_up();
        phoenix.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        ref_list.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        phoenix.replace_media_references("123456", "654321");
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_replace_equal() {
        let (mut phoenix, _, mut ref_list) = set_up();
        let mut mediaref1 = media_ref("654321", [10, 10, 90, 90]);
        mediaref1.set_privacy(true);
        let mut mediaref2 = media_ref("654321", [10, 10, 90, 90]);
        mediaref2.set_privacy(true);
        phoenix.add_media_reference(mediaref1);
        ref_list.add_media_reference(mediaref2);
        phoenix.replace_media_references("123456", "654321");
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_replace_different() {
        let (mut phoenix, _, mut ref_list) = set_up();
        phoenix.add_media_reference(media_ref("654321", [20, 20, 90, 90]));
        ref_list.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        ref_list.add_media_reference(media_ref("654321", [20, 20, 90, 90]));
        phoenix.replace_media_references("123456", "654321");
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_replace_order_first() {
        let (mut phoenix, _, mut ref_list) = set_up();
        phoenix.add_media_reference(media_ref("234567", [10, 10, 90, 90]));
        phoenix.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        ref_list.add_media_reference(media_ref("123456", [10, 10, 90, 90]));
        ref_list.add_media_reference(media_ref("234567", [10, 10, 90, 90]));
        phoenix.replace_media_references("654321", "123456");
        assert_same(&phoenix, &ref_list);
    }

    #[test]
    fn test_replace_order_last() {
        let (mut phoenix, _, mut ref_list) = set_up();
        phoenix.add_media_reference(media_ref("234567", [10, 10, 90, 90]));
        phoenix.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        ref_list.add_media_reference(media_ref("234567", [10, 10, 90, 90]));
        ref_list.add_media_reference(media_ref("654321", [10, 10, 90, 90]));
        phoenix.replace_media_references("123456", "654321");
        assert_same(&phoenix, &ref_list);
    }
}

mod media_ref_check {
    use super::*;

    fn set_up() -> (MediaRef, MediaRef, MediaRef) {
        let mut phoenix = MediaRef::new();
        phoenix.set_rectangle(Some([10, 10, 90, 90]));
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
    fn test_attribute_merge() {
        let (p, t, r) = set_up();
        attr_base_test(p, t, r);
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
    fn test_ref_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Identical);
        titanic.set_reference_handle(Some("123456".to_owned()));
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_rect_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_rectangle(Some([20, 20, 80, 80]));
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Equal);
    }
}

mod repo_ref_check {
    use super::*;

    fn set_up() -> (RepoRef, RepoRef, RepoRef) {
        let mut phoenix = RepoRef::new();
        phoenix.set_reference_handle(Some("123456".to_owned()));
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
    fn test_handle_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Identical);
        titanic.set_reference_handle(Some("654321".to_owned()));
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_callnr_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_call_number("10".to_owned());
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Different);
    }

    #[test]
    fn test_privacy_equivalence() {
        let (phoenix, mut titanic, _) = set_up();
        titanic.set_privacy(true);
        assert_eq!(phoenix.is_equivalent(&titanic), Equivalence::Equal);
    }
}
