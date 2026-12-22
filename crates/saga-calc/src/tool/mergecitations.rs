//! Port of gramps/plugins/tool/mergecitations.py
//!
//! "Merge Citations": merge the citations of each source that have the same page, and, unless ignored, the same date and confidence. `MergeCitations.on_merge_ok_clicked` without its window: `merge_citations` does the merges and returns their number, `merged_message` is the text of Gramps' closing dialog.

use std::collections::HashMap;

use saga_db::DbError;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::get_date;

use crate::merge::{MergeCitationQuery, MergeError};
use crate::string::conf_strings;

/// `ALL_FIELDS`: match on page, date and confidence.
pub const ALL_FIELDS: i64 = 0;
/// `IGNORE_DATE`.
pub const IGNORE_DATE: i64 = 1;
/// `IGNORE_CONFIDENCE`.
pub const IGNORE_CONFIDENCE: i64 = 2;
/// `IGNORE_BOTH`.
pub const IGNORE_BOTH: i64 = 3;

/// `_val2label`: the matching choices of the dialog, as msgids.
pub const FIELDS_LABELS: [(i64, &str); 4] = [
    (ALL_FIELDS, "Match on Page/Volume, Date and Confidence"),
    (IGNORE_DATE, "Ignore Date"),
    (IGNORE_CONFIDENCE, "Ignore Confidence"),
    (IGNORE_BOTH, "Ignore Date and Confidence"),
];

/// The merges of `on_merge_ok_clicked`, source by source in handle order: the number of merges. Kept from Gramps: a merge that fails an assertion is counted all the same (Gramps prints the two citations and goes on), and a merge done before an error stays done.
pub fn merge_citations(
    db: &mut DbGeneric,
    fields: i64,
    dont_merge_notes: bool,
) -> Result<usize, MergeError> {
    let mut num_merges = 0;
    for handle in db.get_handles(ObjKey::Source) {
        let mut dict: HashMap<String, Handle> = HashMap::new();
        let citation_handle_list = db.find_backlink_handles(&handle, None);
        for (class_name, citation_handle) in citation_handle_list {
            if class_name != "Citation" {
                return Err(MergeError::Merge(format!(
                    "Encountered an object of type {class_name} that has a citation reference."
                )));
            }
            let citation: Citation = match db.get_citation_from_handle(&citation_handle) {
                Ok(citation) => citation,
                Err(DbError::Handle(_)) => continue,
                Err(err) => return Err(err.into()),
            };
            let mut key = citation.page.clone();
            if fields != IGNORE_DATE && fields != IGNORE_BOTH {
                key.push('\n');
                key.push_str(&get_date(&citation));
            }
            if fields != IGNORE_CONFIDENCE && fields != IGNORE_BOTH {
                let level = citation.confidence;
                let name = conf_strings()
                    .into_iter()
                    .find(|(conf, _)| *conf == level)
                    .map(|(_, name)| name)
                    .ok_or_else(|| MergeError::Merge(format!("KeyError: {level}")))?;
                key.push('\n');
                key.push_str(&name);
            }
            let free = !dont_merge_notes || citation.note_list.is_empty();
            if let Some(citation_match_handle) = dict.get(&key).filter(|_| free) {
                let citation_match = db.get_citation_from_handle(citation_match_handle)?;
                match MergeCitationQuery::new(db, citation_match, citation).execute() {
                    Ok(()) | Err(MergeError::Assertion(_)) => {}
                    Err(err) => return Err(err),
                }
                num_merges += 1;
            } else if free {
                dict.insert(key, citation_handle);
            }
        }
    }
    db.request_rebuild();
    Ok(num_merges)
}

/// The text of Gramps' "Number of merges done" dialog.
pub fn merged_message(num_merges: usize) -> String {
    saga_i18n::glocale()
        .ngettext(
            "{number_of} citation merged",
            "{number_of} citations merged",
            num_merges as i64,
        )
        .replace("{number_of}", &num_merges.to_string())
}
