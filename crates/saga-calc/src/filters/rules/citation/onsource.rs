//! The citation rules that apply a base rule to the source of the citation: `HasSource`, `HasSourceIdOf`, `HasSourceNoteRegexp` and `RegExpSourceIdOf`, which in Gramps call the base class's `apply_to_one` with the source.
//!
//! Not a Gramps file. The base rule is held as a rule of its own, which gets the arguments of the citation rule and is prepared and reset with it.

use std::collections::HashSet;
use std::sync::Arc;

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::rule::MakeRule;
use crate::filters::rules::{Rule, RuleBase, RuleClass};

/// A citation rule that applies a base rule to the citation's source.
#[derive(Debug)]
pub(super) struct OnSource {
    base: RuleBase,
    inner: Arc<dyn Rule>,
}

/// The citation rule of `class`, applying the base rule `inner_make` of `inner_class`.
pub(super) fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
    inner_class: &'static RuleClass,
    inner_make: MakeRule,
) -> Arc<dyn Rule> {
    Arc::new(OnSource {
        base: RuleBase::new(class, arg.clone(), use_regex, use_case),
        inner: inner_make(inner_class, arg, use_regex, use_case),
    })
}

impl Rule for OnSource {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        self.inner.set_list(self.base.list());
        self.inner.requestprepare(db)
    }

    fn reset(&self) {
        self.inner.requestreset();
    }

    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        self.inner.selected_handles()
    }

    /// `dbase.get_source_from_handle(citation.source_handle)`, then the base rule on the source.
    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let Obj::Citation(citation) = obj else {
            return Err(obj.no_attribute("source_handle"));
        };
        let source =
            db.get_source_from_handle(citation.source_handle.as_deref().unwrap_or_default())?;
        self.inner.apply_to_one(db, &Obj::Source(source))
    }
}
