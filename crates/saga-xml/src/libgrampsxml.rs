//! Port of gramps/plugins/lib/libgrampsxml.py
//!
//! The version of the Gramps XML format that Gramps 6.0 reads and writes.

/// `GRAMPS_XML_VERSION_TUPLE`: version for Gramps 6.0.
pub const GRAMPS_XML_VERSION_TUPLE: (i64, i64, i64) = (1, 7, 2);

/// `GRAMPS_XML_VERSION`.
pub const GRAMPS_XML_VERSION: &str = "1.7.2";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_string_joins_the_tuple() {
        let (a, b, c) = GRAMPS_XML_VERSION_TUPLE;
        assert_eq!(GRAMPS_XML_VERSION, format!("{a}.{b}.{c}"));
    }
}
