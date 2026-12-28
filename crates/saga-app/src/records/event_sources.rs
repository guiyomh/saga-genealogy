//! The sources an event has, as its block shows them (`crate::records::event_block`).

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

/// A source the event has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationRow {
    pub handle: Handle,
    pub title: String,
    pub page: String,
    /// The web address of the record.
    pub link: Option<String>,
}

pub(crate) fn citation_row(db: &DbGeneric, handle: &Handle) -> Option<CitationRow> {
    let citation = db.get_citation_from_handle(handle).ok()?;
    let title = citation
        .get_reference_handle()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title)
        .unwrap_or_default();
    let link = citation
        .note_list
        .iter()
        .filter_map(|h| db.get_note_from_handle(h).ok())
        .flat_map(|note| crate::records::lines::note_links(&note))
        .next();
    Some(CitationRow {
        handle: handle.clone(),
        title,
        page: citation.page,
        link,
    })
}
