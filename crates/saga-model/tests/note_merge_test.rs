//! Port of the `NoteCheck` and `TagBaseCheck` classes of gramps/gen/lib/test/merge_test.py
//!
//! Gramps gives the link tags of `NoteCheck` the ranges `[0, 3]`, a flat list where `StyledTextTag` expects (start, end) pairs; the tests only compare notes built alike, so Saga uses the pair `(0, 3)`. Gramps `TagBase()` is a concrete class; Saga tests the `TagBase` trait on a small struct, and compares its tag list, which is what `TagBase.serialize` returns.

use saga_model::baseobj::BaseObject;
use saga_model::note::Note;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::privacybase::PrivacyBase;
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use saga_model::tagbase::TagBase;

fn link(value: &str, ranges: (i64, i64)) -> StyledTextTag {
    StyledTextTag::new(
        StyledTextTagType::Link,
        Some(StyleValue::Str(value.to_owned())),
        vec![ranges],
    )
}

/// Gramps `NoteCheck`, with the `PrivacyBaseTest` mixin.
mod note_check {
    use super::*;

    fn set_up() -> (Note, Note, Note) {
        (
            Note::new("hello world"),
            Note::new("hello world"),
            Note::new("hello world"),
        )
    }

    #[test]
    fn test_privacy_merge() {
        let (mut phoenix, mut titanic, mut ref_obj) = set_up();
        assert_eq!(phoenix.serialize(), titanic.serialize());
        titanic.set_privacy(true);
        ref_obj.set_privacy(true);
        phoenix.merge(&titanic);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_note_replace_handle_reference() {
        let (mut phoenix, _, mut ref_obj) = set_up();
        phoenix
            .text
            .set_tags(vec![link("gramps://Event/handle/e0000", (0, 3))]);
        ref_obj
            .text
            .set_tags(vec![link("gramps://Event/handle/e0001", (0, 3))]);
        phoenix.replace_handle_reference("Event", "e0000", "e0001");
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }

    #[test]
    fn test_note_has_handle_reference() {
        let (mut phoenix, _, _) = set_up();
        phoenix
            .text
            .set_tags(vec![link("gramps://Event/handle/e0000", (0, 3))]);
        assert!(phoenix.has_handle_reference("Event", "e0000"));
        assert!(!phoenix.has_handle_reference("Event", "e0001"));
    }

    #[test]
    fn test_note_get_referenced_handles() {
        let (mut phoenix, _, _) = set_up();
        phoenix.text.set_tags(vec![
            link("gramps://Event/handle/e0000", (0, 2)),
            link("gramps://Person/handle/i0001", (2, 3)),
        ]);
        phoenix.add_tag("t1234".to_owned());
        let tag_list = phoenix.get_referenced_handles();
        let expected: Vec<(String, String)> =
            [("Event", "e0000"), ("Person", "i0001"), ("Tag", "t1234")]
                .iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect();
        assert_eq!(tag_list, expected);
        assert!(!phoenix.has_handle_reference("Event", "e0001"));
    }

    #[test]
    fn test_note_remove_handle_references() {
        let (mut phoenix, _, ref_obj) = set_up();
        phoenix
            .text
            .set_tags(vec![link("gramps://Event/handle/e0000", (0, 3))]);
        phoenix.remove_handle_references("Event", &["e0000".to_owned()]);
        assert_eq!(phoenix.serialize(), ref_obj.serialize());
    }
}

#[derive(Default, Clone)]
struct Tagged(Vec<String>);

impl TagBase for Tagged {
    fn tag_list(&self) -> &Vec<String> {
        &self.0
    }
    fn tag_list_mut(&mut self) -> &mut Vec<String> {
        &mut self.0
    }
}

/// Gramps `TagBaseCheck`.
mod tag_base_check {
    use super::*;

    fn set_up() -> (Tagged, Tagged) {
        let mut phoenix = Tagged::default();
        phoenix.add_tag("123456".to_owned());
        (phoenix, Tagged::default())
    }

    #[test]
    fn test_identical() {
        let (mut phoenix, mut titanic) = set_up();
        let ref_list = phoenix.clone();
        titanic.add_tag(phoenix.get_tag_list()[0].clone());
        phoenix.merge_tag_list(&titanic);
        assert_eq!(phoenix.get_tag_list(), ref_list.get_tag_list());
    }

    #[test]
    fn test_different() {
        let (mut phoenix, mut titanic) = set_up();
        titanic.set_tag_list(Vec::new());
        let tag_handle = "654321".to_owned();
        titanic.add_tag(tag_handle.clone());
        let mut ref_list = phoenix.clone();
        ref_list.add_tag(tag_handle);
        phoenix.merge_tag_list(&titanic);
        assert_eq!(phoenix.get_tag_list(), ref_list.get_tag_list());
    }
}
