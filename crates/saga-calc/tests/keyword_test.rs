//! Port of gramps/gen/utils/test/keyword_test.py.

use saga_calc::keyword::{
    get_keyword_from_translation, get_translation_from_keyword, keywords_table,
};

#[test]
fn test_from_keyword() {
    for kw in keywords_table() {
        assert_eq!(get_translation_from_keyword(kw.keyword), kw.standard);
    }
}

#[test]
fn test_from_translation() {
    for kw in keywords_table() {
        assert_eq!(get_keyword_from_translation(&kw.standard), kw.keyword);
    }
}

#[test]
fn test_from_lower() {
    for kw in keywords_table() {
        assert_eq!(
            get_keyword_from_translation(&kw.standard.to_lowercase()),
            kw.keyword
        );
    }
}

#[test]
fn test_from_upper() {
    for kw in keywords_table() {
        assert_eq!(
            get_keyword_from_translation(&kw.upper),
            kw.keyword.to_uppercase()
        );
    }
}
