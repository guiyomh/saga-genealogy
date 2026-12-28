//! The lookup of the places on Wikidata, or a test's in its place.

use std::sync::Arc;

use saga_calc::tool::wikidata::PlaceLookup;
use saga_net::wikidata::WikidataLookup;

/// Makes the lookup of "Normalise places", offline or not: Wikidata's, or a test's.
pub type LookupMaker = Arc<dyn Fn(bool) -> Box<dyn PlaceLookup + Send> + Send + Sync>;

/// Wikidata, with the cache under Saga's user cache directory.
pub fn wikidata_maker() -> LookupMaker {
    Arc::new(|offline| {
        Box::new(WikidataLookup::new(
            Some(WikidataLookup::default_cache()),
            offline,
        ))
    })
}
