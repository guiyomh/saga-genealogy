//! Port of gramps/gen/filters/rules/citation/_matchesrepositoryfilter.py: the citations whose source has a repository reference that a custom repository filter matches.

use std::sync::{Arc, Mutex};

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::rules::matchesfilterbase::{find_filter, prepare_filter, reset_filter};
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `rules.citation.MatchesRepositoryFilter`.
pub static CLASS: RuleClass = RuleClass {
    module: "citation",
    class_name: "MatchesRepositoryFilter",
    labels: &[Msg::tr("Repository filter name:")],
    name: Msg::tr(
        "Citations with a source with a repository reference matching the <repository filter>",
    ),
    description: Msg::tr(
        "Matches citations with sources with a repository reference that match a certain repository filter",
    ),
    category: Msg::tr("General filters"),
    allow_regex: false,
    namespace: Some("Repository"),
    make: self::make,
};

/// `MatchesRepositoryFilter`.
#[derive(Debug)]
pub struct MatchesRepositoryFilter {
    base: RuleBase,
    /// `MRF_filt`, once prepared.
    filt: Mutex<Option<Option<Arc<GenericFilter>>>>,
}

/// `MatchesRepositoryFilter(arg, use_regex, use_case)`.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(MatchesRepositoryFilter {
        base: RuleBase::new(class, arg, use_regex, use_case),
        filt: Mutex::new(None),
    })
}

impl Rule for MatchesRepositoryFilter {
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
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "MRF_filt"))?;
        let Some(filt) = filt else {
            return Ok(false);
        };
        let Obj::Citation(citation) = obj else {
            return Err(obj.no_attribute("source_handle"));
        };
        let source =
            db.get_source_from_handle(citation.source_handle.as_deref().unwrap_or_default())?;
        for reporef in &source.reporef_list {
            let repo =
                db.get_repository_from_handle(reporef.r#ref.as_deref().unwrap_or_default())?;
            if filt.apply_to_one(db, &Obj::Repository(repo))? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
