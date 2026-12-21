//! Port of gramps/gen/lib/test/styledtext_test.py
//!
//! Gramps builds its tags and texts as class attributes of `Test1` and copies `B` with `deepcopy` where an operation shifts its tags in place; Saga builds them in each test.

use saga_model::baseobj::BaseObject;
use saga_model::grampstype::GrampsType;
use saga_model::styledtext::{StyledText, TextItem};
use saga_model::styledtexttag::StyledTextTag;
use saga_model::styledtexttagtype::{StyleValue, StyledTextTagType};
use serde_json::json;

fn tag(code: i32, value: &str, ranges: &[(i64, i64)]) -> StyledTextTag {
    StyledTextTag::new(
        StyledTextTagType::from_value(code),
        Some(StyleValue::Str(value.to_owned())),
        ranges.to_vec(),
    )
}

/// Gramps `Test1`.
mod test1 {
    use super::*;

    fn t1() -> StyledTextTag {
        tag(1, "v1", &[(0, 2), (2, 4), (4, 6)])
    }
    fn t2() -> StyledTextTag {
        tag(2, "v2", &[(1, 3), (3, 5), (0, 7)])
    }
    fn t3() -> StyledTextTag {
        tag(0, "v3", &[(0, 1)])
    }
    fn t4() -> StyledTextTag {
        tag(2, "v2", &[(8, 10), (10, 12), (7, 14)])
    }
    fn t5() -> StyledTextTag {
        tag(2, "v2", &[(19, 21), (21, 23), (18, 25)])
    }
    fn a() -> StyledText {
        StyledText::new("123X456", vec![t1()])
    }
    fn b() -> StyledText {
        StyledText::new("abcXdef", vec![t2()])
    }
    fn c() -> StyledText {
        StyledText::new("\n", Vec::new())
    }
    const S: &str = "cleartext";

    fn joined() -> StyledText {
        let (a, b) = (a(), b());
        c().join(&[TextItem::Styled(&a), TextItem::Str(S), TextItem::Styled(&b)])
    }

    #[test]
    fn test_join() {
        let expected = StyledText::new("123X456\ncleartext\nabcXdef", vec![t1(), t5()]);
        assert_eq!(joined().serialize(), expected.serialize());
    }

    #[test]
    fn test_split() {
        let l = joined().split(None, -1).expect("split");
        assert_eq!(l[0].serialize(), a().serialize());
        assert_eq!(l[1].to_string(), S);
        assert_eq!(l[2].serialize(), b().serialize());
    }

    #[test]
    fn test_replace() {
        let c = joined()
            .replace("X", &StyledText::new("_", vec![t3()]), -1)
            .expect("replace");
        let expected = json!([
            "123_456\ncleartext\nabc_def",
            [
                [[0, ""], "v3", [[3, 4]]],
                [[0, ""], "v3", [[21, 22]]],
                [[1, ""], "v1", [[0, 2], [2, 3]]],
                [[1, ""], "v1", [[4, 6]]],
                [[2, ""], "v2", [[19, 21], [18, 21]]],
                [[2, ""], "v2", [[22, 23], [22, 25]]],
            ],
        ]);
        assert_eq!(c.serialize(), expected);
    }

    #[test]
    fn test_add() {
        let mut b = b();
        let sum = a().add(&mut b);
        let expected = StyledText::new("123X456abcXdef", vec![t1(), t4()]);
        assert_eq!(sum.serialize(), expected.serialize());
        // The tag type keeps the code given.
        assert_eq!(sum.tags[1].name.value(), 2);
    }
}
