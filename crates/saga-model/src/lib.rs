//! Genealogical objects and their rules.
//!
//! Will port `gramps/gen/lib` (people, families, events, places, sources, citations, repositories, media, notes, tags) at milestone M2.

#![forbid(unsafe_code)]

#[cfg(test)]
mod tests {
    #[test]
    fn crate_builds() {
        assert_eq!(env!("CARGO_PKG_NAME"), "saga-model");
    }
}
