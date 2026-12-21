//! Port of gramps/gen/utils/libformatting.py, the part the importers use.
//!
//! `ImportInfo`. Not ported: `FormattingHelper`, which formats places, events and people for the GUI views and comes with them (M6).

use indexmap::IndexMap;

/// `ImportInfo`: what an import reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportInfo {
    pub info: IndexMap<String, String>,
}

impl ImportInfo {
    /// `ImportInfo(default_info)`.
    pub fn new(default_info: Option<IndexMap<String, String>>) -> Self {
        ImportInfo {
            info: default_info.unwrap_or_default(),
        }
    }

    /// `info_text`: one `key: value` line per entry.
    pub fn info_text(&self) -> String {
        self.info
            .iter()
            .map(|(key, value)| format!("{key}: {value}\n"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_text_lists_the_entries() {
        let mut info = IndexMap::new();
        info.insert("Results".to_owned(), "done".to_owned());
        assert_eq!(ImportInfo::new(Some(info)).info_text(), "Results: done\n");
        assert_eq!(ImportInfo::new(None).info_text(), "");
    }
}
