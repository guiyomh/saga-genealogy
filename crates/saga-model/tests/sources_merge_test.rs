//! Port of the gramps/gen/lib/test/merge_test.py classes for sources, citations and media: `SourceCheck`, `CitationBaseCheck`, `CitationCheck` and `MediaCheck`, with the mixin tests they use (`PrivacyBaseTest`, `NoteBaseTest`, `MediaBaseTest`, `AttrBaseTest`, `CitationBaseTest`).
//!
//! The Gramps tests add `citation.handle` of a new `Citation`, which is `None`; Saga handle lists hold strings, so the tests add the empty handle, which plays the same part. Gramps passes an integer to `Attribute.set_value`; Saga takes the string "10".

use saga_model::attrbase::AttributeRootBase;
use saga_model::attribute::{Attribute, AttributeRoot};
use saga_model::baseobj::BaseObject;
use saga_model::citation::Citation;
use saga_model::citationbase::CitationBase;
use saga_model::media::Media;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::MediaRef;
use saga_model::notebase::NoteBase;
use saga_model::privacybase::PrivacyBase;
use saga_model::refbase::RefBase;
use saga_model::reporef::RepoRef;
use saga_model::src::Source;
use saga_model::srcattribute::SrcAttribute;
use saga_model::{AttributeType, GrampsType, Handle, SrcAttributeType};

/// The handle of a new `Citation` whose source is `source` and page `page`, as the Gramps tests use it: Gramps `None`, the empty handle here.
fn citation_handle(source: &str, page: &str) -> Handle {
    let mut citation = Citation::new();
    citation.set_reference_handle(Some(source.to_owned()));
    citation.set_page(page.to_owned());
    citation.handle.clone().unwrap_or_default()
}

/// The three objects of a merge test, and the merge of the class.
struct Fixture<T> {
    phoenix: T,
    titanic: T,
    ref_obj: T,
    merge: fn(&mut T, &T),
}

impl<T: BaseObject> Fixture<T> {
    fn merge_and_check(mut self) {
        (self.merge)(&mut self.phoenix, &self.titanic);
        assert_eq!(self.phoenix.serialize(), self.ref_obj.serialize());
    }
}

/// `PrivacyBaseTest.test_privacy_merge`.
fn privacy_base_test<T: BaseObject + PrivacyBase>(mut f: Fixture<T>) {
    assert_eq!(f.phoenix.serialize(), f.titanic.serialize());
    f.titanic.set_privacy(true);
    f.ref_obj.set_privacy(true);
    f.merge_and_check();
}

/// `NoteBaseTest.test_note_merge`.
fn note_base_test<T: BaseObject + NoteBase>(mut f: Fixture<T>) {
    let note_handle = "123456";
    f.titanic.add_note(note_handle.to_owned());
    f.ref_obj.add_note(note_handle.to_owned());
    f.merge_and_check();
}

/// `MediaBaseTest.test_media_merge`.
fn media_base_test<T: BaseObject + MediaBase>(mut f: Fixture<T>) {
    let mut mediaref = MediaRef::new();
    mediaref.set_reference_handle(Some("123456".to_owned()));
    f.titanic.add_media_reference(mediaref.clone());
    f.ref_obj.add_media_reference(mediaref);
    f.merge_and_check();
}

/// `AttrBaseTest.test_attribute_merge`.
fn attr_base_test<T: BaseObject + AttributeRootBase<Attr = Attribute>>(mut f: Fixture<T>) {
    let mut attr = Attribute::new();
    attr.set_type(AttributeType::from_value(AttributeType::AGE));
    attr.set_value("10".to_owned());
    f.titanic.add_attribute(attr.clone());
    f.ref_obj.add_attribute(attr);
    f.merge_and_check();
}

/// `CitationBaseTest.test_citation_merge`.
fn citation_base_test<T: BaseObject + CitationBase>(mut f: Fixture<T>) {
    let handle = citation_handle("123456", "p.10");
    f.titanic.add_citation(handle.clone());
    f.ref_obj.add_citation(handle);
    f.merge_and_check();
}

fn src_attr(t: &str, value: &str) -> SrcAttribute {
    let mut attr = SrcAttribute::new();
    attr.set_type(SrcAttributeType::from_string(t));
    attr.set_value(value.to_owned());
    attr
}

/// The `test_merge_datamap` of `SourceCheck` and `CitationCheck`.
fn merge_datamap<T: BaseObject + AttributeRootBase<Attr = SrcAttribute>>(mut f: Fixture<T>) {
    let attr1 = src_attr("A", "a");
    let attr2 = src_attr("B", "b");
    let attr3 = src_attr("B", "bb");
    let attr4 = src_attr("C", "c");
    f.phoenix
        .set_attribute_list(vec![attr1.clone(), attr2.clone()]);
    f.titanic
        .set_attribute_list(vec![attr3.clone(), attr4.clone()]);
    f.ref_obj
        .set_attribute_list(vec![attr1, attr2, attr3, attr4]);
    f.merge_and_check();
}

fn reporef(handle: &str) -> RepoRef {
    let mut reporef = RepoRef::new();
    reporef.set_reference_handle(Some(handle.to_owned()));
    reporef
}

mod source_check {
    use super::*;

    fn set_up() -> Fixture<Source> {
        let make = || {
            let mut source = Source::new();
            source.set_title("Source 1".to_owned());
            source
        };
        Fixture {
            phoenix: make(),
            titanic: make(),
            ref_obj: make(),
            merge: Source::merge,
        }
    }

    /// The fixture, merged through `_merge_reporef_list` only.
    fn set_up_reporef_list() -> Fixture<Source> {
        Fixture {
            merge: Source::merge_reporef_list,
            ..set_up()
        }
    }

    #[test]
    fn test_privacy_merge() {
        privacy_base_test(set_up());
    }

    #[test]
    fn test_note_merge() {
        note_base_test(set_up());
    }

    #[test]
    fn test_media_merge() {
        media_base_test(set_up());
    }

    #[test]
    fn test_merge_datamap() {
        merge_datamap(set_up());
    }

    #[test]
    fn test_merge_reporef() {
        let mut f = set_up();
        let reporef = reporef("123456");
        f.titanic.add_repo_reference(reporef.clone());
        f.ref_obj.add_repo_reference(reporef);
        f.merge_and_check();
    }

    #[test]
    fn test_merge_reporef_identical() {
        let mut f = set_up_reporef_list();
        let reporef = reporef("123456");
        f.phoenix.add_repo_reference(reporef.clone());
        f.titanic.add_repo_reference(reporef.clone());
        f.ref_obj.add_repo_reference(reporef);
        f.merge_and_check();
    }

    #[test]
    fn test_merge_reporef_equal() {
        let mut f = set_up_reporef_list();
        let reporef1 = reporef("123456");
        let mut reporef2 = reporef("123456");
        reporef2.set_privacy(true);
        f.phoenix.add_repo_reference(reporef1);
        f.titanic.add_repo_reference(reporef2.clone());
        f.ref_obj.add_repo_reference(reporef2);
        f.merge_and_check();
    }

    #[test]
    fn test_merge_reporef_different() {
        let mut f = set_up_reporef_list();
        let reporef1 = reporef("123456");
        let reporef2 = reporef("234567");
        f.phoenix.add_repo_reference(reporef1.clone());
        f.titanic.add_repo_reference(reporef2.clone());
        f.ref_obj.add_repo_reference(reporef1);
        f.ref_obj.add_repo_reference(reporef2);
        f.merge_and_check();
    }

    #[test]
    fn test_replace_reporef_nonew() {
        let mut f = set_up();
        f.phoenix.add_repo_reference(reporef("123456"));
        f.ref_obj.add_repo_reference(reporef("654321"));
        f.phoenix.replace_repo_references("123456", "654321");
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_replace_reporef_identical() {
        let mut f = set_up();
        f.phoenix.add_repo_reference(reporef("123456"));
        f.phoenix.add_repo_reference(reporef("234567"));
        f.phoenix.add_repo_reference(reporef("654321"));
        f.ref_obj.add_repo_reference(reporef("234567"));
        f.ref_obj.add_repo_reference(reporef("654321"));
        f.phoenix.replace_repo_references("123456", "654321");
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_replace_reporef_equal() {
        let mut f = set_up();
        let mut reporef3 = reporef("654321");
        reporef3.set_privacy(true);
        f.phoenix.add_repo_reference(reporef("123456"));
        f.phoenix.add_repo_reference(reporef("234567"));
        f.phoenix.add_repo_reference(reporef3.clone());
        f.ref_obj.add_repo_reference(reporef("234567"));
        f.ref_obj.add_repo_reference(reporef3);
        f.phoenix.replace_repo_references("123456", "654321");
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }

    #[test]
    fn test_replace_reporef_different() {
        let mut f = set_up();
        let mut reporef3 = reporef("654321");
        reporef3.set_call_number("100".to_owned());
        let reporef4 = reporef("654321");
        f.phoenix.add_repo_reference(reporef("123456"));
        f.phoenix.add_repo_reference(reporef("234567"));
        f.phoenix.add_repo_reference(reporef3.clone());
        f.ref_obj.add_repo_reference(reporef4);
        f.ref_obj.add_repo_reference(reporef("234567"));
        f.ref_obj.add_repo_reference(reporef3);
        f.phoenix.replace_repo_references("123456", "654321");
        assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
    }
}

/// `CitationBaseCheck`, on a bare `CitationBase`.
mod citation_base_check {
    use super::*;

    #[derive(Default)]
    struct Holder {
        citation_list: Vec<Handle>,
    }

    impl CitationBase for Holder {
        fn citation_list(&self) -> &Vec<Handle> {
            &self.citation_list
        }
        fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
            &mut self.citation_list
        }
    }

    fn set_up() -> (Holder, Holder, Holder) {
        let mut phoenix = Holder::default();
        phoenix.add_citation(citation_handle("123456", ""));
        (phoenix, Holder::default(), Holder::default())
    }

    #[test]
    fn test_replace_nonew() {
        let (mut phoenix, _titanic, mut obj_list) = set_up();
        obj_list.add_citation(citation_handle("654321", ""));
        phoenix.replace_citation_references("123456", "654321");
        assert_eq!(phoenix.citation_list, obj_list.citation_list);
    }

    #[test]
    fn test_replace_newpresent() {
        let (mut phoenix, _titanic, mut obj_list) = set_up();
        let citation = citation_handle("654321", "p.10");
        let citation2 = citation_handle("234567", "");
        phoenix.add_citation(citation.clone());
        phoenix.add_citation(citation2.clone());
        obj_list.add_citation(citation2);
        obj_list.add_citation(citation);
        phoenix.replace_citation_references("123456", "654321");
        assert_eq!(phoenix.citation_list, obj_list.citation_list);
    }

    #[test]
    fn test_merge_identical() {
        let (mut phoenix, mut titanic, mut obj_list) = set_up();
        let citation = citation_handle("123456", "");
        titanic.add_citation(citation.clone());
        obj_list.add_citation(citation);
        phoenix.merge_citation_list(&titanic);
        assert_eq!(phoenix.citation_list, obj_list.citation_list);
    }

    #[test]
    fn test_merge_different() {
        let (mut phoenix, mut titanic, mut obj_list) = set_up();
        let citation = citation_handle("234567", "");
        let citation2 = citation_handle("123456", "");
        titanic.add_citation(citation.clone());
        obj_list.add_citation(citation2);
        obj_list.add_citation(citation);
        phoenix.merge_citation_list(&titanic);
        assert_eq!(phoenix.citation_list, obj_list.citation_list);
    }
}

mod citation_check {
    use super::*;

    fn set_up() -> Fixture<Citation> {
        let make = || {
            let mut citation = Citation::new();
            citation.set_reference_handle(Some("123456".to_owned()));
            citation.set_page("p.10".to_owned());
            citation
        };
        Fixture {
            phoenix: make(),
            titanic: make(),
            ref_obj: make(),
            merge: Citation::merge,
        }
    }

    #[test]
    fn test_privacy_merge() {
        privacy_base_test(set_up());
    }

    #[test]
    fn test_media_merge() {
        media_base_test(set_up());
    }

    #[test]
    fn test_note_merge() {
        note_base_test(set_up());
    }

    #[test]
    fn test_merge_confidence() {
        let known_values = [
            (0, 0, 0),
            (0, 1, 0),
            (0, 2, 0),
            (0, 3, 0),
            (0, 4, 0),
            (1, 0, 0),
            (1, 1, 1),
            (1, 2, 1),
            (1, 3, 1),
            (1, 4, 4),
            (2, 0, 0),
            (2, 1, 1),
            (2, 2, 2),
            (2, 3, 3),
            (2, 4, 4),
            (3, 0, 0),
            (3, 1, 1),
            (3, 2, 3),
            (3, 3, 3),
            (3, 4, 4),
            (4, 0, 0),
            (4, 1, 4),
            (4, 2, 4),
            (4, 3, 4),
            (4, 4, 4),
        ];
        let mut f = set_up();
        for (val1, val2, val_merge) in known_values {
            f.phoenix.set_confidence_level(val1);
            f.titanic.set_confidence_level(val2);
            f.ref_obj.set_confidence_level(val_merge);
            f.phoenix.merge(&f.titanic);
            assert_eq!(f.phoenix.serialize(), f.ref_obj.serialize());
        }
    }

    #[test]
    fn test_merge_datamap() {
        merge_datamap(set_up());
    }
}

mod media_check {
    use super::*;

    fn set_up() -> Fixture<Media> {
        let mut phoenix = Media::new();
        phoenix.set_path("example.png");
        Fixture {
            titanic: phoenix.clone(),
            ref_obj: phoenix.clone(),
            phoenix,
            merge: Media::merge,
        }
    }

    #[test]
    fn test_privacy_merge() {
        privacy_base_test(set_up());
    }

    #[test]
    fn test_attribute_merge() {
        attr_base_test(set_up());
    }

    #[test]
    fn test_note_merge() {
        note_base_test(set_up());
    }

    #[test]
    fn test_citation_merge() {
        citation_base_test(set_up());
    }
}
