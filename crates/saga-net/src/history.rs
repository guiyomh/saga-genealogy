//! The history of places, asked of Wikidata: a Saga addition (`saga_calc::history`, `port/notes.md`, M9).
//!
//! [`WikidataLookup`] answers what [`saga_calc::history::fetch::fetch`] asks ([`HistorySource`]) with the requests, the pauses and the User-Agent it already has for the places. A question names a place by its item and nothing of the people who lived there. The answers are not kept here: they go to the tables of `saga_calc::history::store`.

use saga_calc::history::fetch::{HistorySource, SourceError};
use saga_calc::tool::wikidata::{Entity, LookupError, LookupStatus, PlaceLookup};
use serde_json::Value;

use crate::wikidata::{SPARQL, WikidataLookup};

/// What the query service answers to a question it cut after its minute: this one is too heavy, the next may pass.
const CUT: &str = "HTTP 500";

fn stopped(error: LookupError) -> SourceError {
    SourceError::Stopped(error.0)
}

/// Whether an error is that of one question, not of the service.
fn too_heavy(error: &LookupError) -> bool {
    error.0.ends_with(CUT)
}

impl HistorySource for WikidataLookup {
    fn watch(&mut self, status: LookupStatus) {
        PlaceLookup::watch(self, status);
    }

    fn sparql(&mut self, query: &str) -> Result<Value, SourceError> {
        if self.offline {
            return Err(SourceError::Stopped("offline".to_owned()));
        }
        self.get_from(SPARQL, &[("query", query), ("format", "json")])
            .map_err(|error| {
                if too_heavy(&error) {
                    SourceError::TooHeavy(error.0)
                } else {
                    stopped(error)
                }
            })
    }

    fn by_name(&mut self, name: &str, language: &str) -> Result<Vec<String>, SourceError> {
        PlaceLookup::by_name(self, name, language).map_err(stopped)
    }

    fn entities(&mut self, ids: &[String]) -> Result<Vec<Entity>, SourceError> {
        PlaceLookup::entities(self, ids).map_err(stopped)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_question_is_too_heavy_and_the_rest_stops_the_run() {
        assert!(too_heavy(&LookupError("Wikidata: HTTP 500".to_owned())));
        assert!(!too_heavy(&LookupError("Wikidata: HTTP 429".to_owned())));
        assert!(!too_heavy(&LookupError("Wikidata: io: timeout".to_owned())));
        let mut offline = WikidataLookup::new(None, true);
        assert_eq!(
            offline.sparql("SELECT"),
            Err(SourceError::Stopped("offline".to_owned()))
        );
    }
}
