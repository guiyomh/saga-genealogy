//! The history of places, asked of Wikidata: a Saga addition (`saga_calc::history`, `port/notes.md`, M9).
//!
//! [`WikidataLookup`] answers what [`saga_calc::history::fetch::fetch`] asks ([`HistorySource`]) with the requests, the pauses and the User-Agent it already has for the places. A question names a place by its item and nothing of the people who lived there. The answers are not kept here: they go to the tables of `saga_calc::history::store`.

use saga_calc::history::fetch::{HistorySource, SourceError};
use saga_calc::tool::wikidata::{Entity, LookupError, LookupStatus, PlaceLookup};
use serde_json::Value;

use crate::wikidata::{SPARQL, WikidataLookup};

/// Whether the query service failed on this question alone, so that the next may pass: it cut it after its minute (`504`), or its engine gave it up (`500`).
fn is_too_heavy(error: &LookupError) -> bool {
    matches!(error, LookupError::Status(500 | 504))
}

impl HistorySource for WikidataLookup {
    fn watch(&mut self, status: LookupStatus) {
        PlaceLookup::watch(self, status);
    }

    fn sparql(&mut self, query: &str) -> Result<Value, SourceError> {
        if self.offline {
            return Err(SourceError::Stopped(LookupError::Other(
                "offline".to_owned(),
            )));
        }
        self.get_from(SPARQL, &[("query", query), ("format", "json")])
            .map_err(|error| {
                if is_too_heavy(&error) {
                    SourceError::TooHeavy(error.to_string())
                } else {
                    SourceError::Stopped(error)
                }
            })
    }

    fn by_name(&mut self, name: &str, language: &str) -> Result<Vec<String>, SourceError> {
        PlaceLookup::by_name(self, name, language).map_err(SourceError::Stopped)
    }

    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, SourceError> {
        PlaceLookup::entities(self, ids).map_err(SourceError::Stopped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_asked_offline() {
        let mut offline = WikidataLookup::new(None, true);
        assert_eq!(
            offline.sparql("SELECT"),
            Err(SourceError::Stopped(LookupError::Other(
                "offline".to_owned()
            )))
        );
    }
}
