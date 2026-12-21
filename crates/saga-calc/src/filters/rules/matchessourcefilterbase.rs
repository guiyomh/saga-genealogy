//! Port of gramps/gen/filters/rules/_matchessourcefilterbase.py: the objects with a direct citation of a source that a custom source filter matches.

use std::sync::{Arc, Mutex};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::matchesfilterbase::{find_filter, prepare_filter, reset_filter};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `MatchesSourceFilterBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "MatchesSourceFilterBase",
    labels: &[Msg::tr("Source filter name:")],
    name: Msg::plain("Objects with source matching the <source filter>"),
    description: Msg::plain(
        "Matches objects with sources that match the specified source filter name",
    ),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: Some("Source"),
    make: super::matchessourcefilterbase::make,
};

/// `MatchesSourceFilterBase`.
#[derive(Debug)]
pub struct MatchesSourceFilterBase {
    base: RuleBase,
    /// `MSF_filt`, once prepared.
    filt: Mutex<Option<Option<Arc<GenericFilter>>>>,
}

/// `MatchesSourceFilterBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesSourceFilterBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        filt: Mutex::new(None),
    })
}

impl Rule for MatchesSourceFilterBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        prepare_filter(&self.base, db)?;
        *self.filt.lock().unwrap_or_else(|e| e.into_inner()) = Some(find_filter(&self.base)?);
        Ok(())
    }

    fn reset(&self) {
        reset_filter(&self.base);
    }

    fn find_filter(&self) -> Option<Option<Arc<GenericFilter>>> {
        Some(find_filter(&self.base).ok().flatten())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let filt = self
            .filt
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "MSF_filt"))?;
        let Some(filt) = filt else {
            return Ok(false);
        };
        for citation_handle in obj.citation_list()? {
            let citation = db.get_citation_from_handle(citation_handle)?;
            let source_handle = citation.source_handle.unwrap_or_default();
            let source = db.get_source_from_handle(&source_handle)?;
            if filt.apply_to_one(db, &Obj::Source(source))? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
