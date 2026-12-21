//! Port of gramps/gen/lib/test/grampstype_test.py
//!
//! Gramps builds `MAP` from `vals = "zz ab cd ef"`: rows `(k, v * 2, v)`. Gramps subclasses `GT0` to change the blacklist; Saga declares three types from the same table.

use saga_model::gramps_type;
use saga_model::grampstype::GrampsType;

gramps_type! {
    /// Gramps `GT0`: `_DEFAULT = 1` and `_CUSTOM = 3`, avoiding the pre-coded 0.
    pub enum GT0: "GT0" {
        Zz = ZZ = 0,
        Ab = AB = 1,
        Cd = CD = 2,
    }
    custom: EF = 3;
    default: AB;
    datamap: [
        (ZZ, "zzzz", "zz"),
        (AB, "abab", "ab"),
        (CD, "cdcd", "cd"),
        (EF, "efef", "ef"),
    ];
}

gramps_type! {
    /// Gramps `GT1`: `GT0` with `_BLACKLIST = BLIST = [1, 3]`.
    pub enum GT1: "GT1" {
        Zz = ZZ = 0,
        Ab = AB = 1,
        Cd = CD = 2,
    }
    custom: EF = 3;
    default: AB;
    blacklist: [AB, EF];
    datamap: [
        (ZZ, "zzzz", "zz"),
        (AB, "abab", "ab"),
        (CD, "cdcd", "cd"),
        (EF, "efef", "ef"),
    ];
}

gramps_type! {
    /// Gramps `GT2`: `GT1` with `_BLACKLIST = None`.
    pub enum GT2: "GT2" {
        Zz = ZZ = 0,
        Ab = AB = 1,
        Cd = CD = 2,
    }
    custom: EF = 3;
    default: AB;
    datamap: [
        (ZZ, "zzzz", "zz"),
        (AB, "abab", "ab"),
        (CD, "cdcd", "cd"),
        (EF, "efef", "ef"),
    ];
}

const KEYS: usize = 4;
const BLIST: [i32; 2] = [1, 3];

/// Gramps `Test1`: some basic tests.
mod test1 {
    use super::*;

    #[test]
    fn test_basic() {
        let gt = GT0::new();
        // The Rust enum is a GrampsType by construction; spot-check that the maps get built.
        assert_eq!(gt.value(), 1);
        assert_eq!(GT0::e2i_map().len(), KEYS);
    }

    /// Init sets values for int, str, tuple. This test depends on having `_DEFAULT=1`, `_CUSTOM=3`.
    #[test]
    fn test_init_value() {
        let cases: [(GT0, i32, &str); 10] = [
            (GT0::new(), 1, "abab"), // all DEFAULT
            (GT0::from_value(0), 0, "zzzz"),
            (GT0::from_value(1), 1, "abab"),
            (GT0::from_string("efef"), 3, "efef"), // matches CUSTOM
            (GT0::from_string("zzzz"), 0, "zzzz"),
            (GT0::from_string("x"), 3, "x"), // nomatch gives CUSTOM
            (GT0::from_string(""), 3, ""),   // nomatch gives CUSTOM
            (GT0::from_tuple(Some((0, Some("zero")))), 0, "zzzz"), // normal behavior
            (GT0::from_tuple(Some((2, None))), 2, "cdcd"), // DEFAULT-string, just like int
            (GT0::from_tuple(None), 1, "abab"), // DEFAULT-pair
        ];
        for (gt, v, u) in cases {
            assert_eq!(gt.value(), v, "{gt:?}");
            assert_eq!(gt.string(), u, "{gt:?}");
        }
    }
}

/// Gramps `Test2`: the blacklist added to fix bug #1680.
mod test2 {
    use super::*;

    #[test]
    fn test_blacklist() {
        // The maps have their lengths reduced by the blacklist.
        assert_eq!(GT1::e2i_map().len(), KEYS - BLIST.len());
        // And are un-blacklisted again with no blacklist.
        assert_eq!(GT2::e2i_map().len(), KEYS);
    }
}
