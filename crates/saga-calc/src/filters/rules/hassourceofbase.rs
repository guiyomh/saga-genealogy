//! Port of gramps/gen/filters/rules/_hassourceofbase.py: the objects with a citation of a source, or without any citation when no source is given.
//!
//! Gramps reads the citations of the object and its parts with `get_all_citation_lists`, which also appends the citations of the parts to the object's own list, so that the rules applied after this one see them; Saga reads them without changing the object. See `port/notes.md`, M6.

use std::sync::{Arc, Mutex};

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::Error;
use crate::filters::genericfilter::Obj;
use crate::filters::rules::{Msg, Rule, RuleBase, RuleClass};

/// `HasSourceOfBase`.
pub static CLASS: RuleClass = RuleClass {
    module: "",
    class_name: "HasSourceOfBase",
    labels: &[Msg::tr("Source ID:")],
    name: Msg::plain("Object with the <source>"),
    description: Msg::plain("Matches objects who have a particular source"),
    category: Msg::tr("Citation/source filters"),
    allow_regex: false,
    namespace: None,
    make: super::hassourceofbase::make,
};

/// What `prepare` sets: `nosource` and `source_handle`.
#[derive(Debug, Clone)]
struct Prepared {
    nosource: bool,
    source_handle: Option<Handle>,
}

/// `HasSourceOfBase`.
#[derive(Debug)]
pub struct HasSourceOfBase {
    base: RuleBase,
    prepared: Mutex<Option<Prepared>>,
}

/// `HasSourceOfBase(arg, use_regex, use_case)`, and the classes built on it.
pub fn make(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(HasSourceOfBase {
        base: RuleBase::new(class, arg, use_regex, use_case),
        prepared: Mutex::new(None),
    })
}

/// `get_all_citation_lists`: the citations of the object, of its parts and of their parts.
fn all_citations(obj: &Obj) -> Result<Vec<Handle>, Error> {
    let base = obj.citation_base()?;
    let mut all = base.citation_list().clone();
    for item in base.get_citation_child_list() {
        all.extend(item.get_citation_list().iter().cloned());
        for subitem in item.get_citation_child_list() {
            all.extend(subitem.get_citation_list().iter().cloned());
        }
    }
    Ok(all)
}

impl Rule for HasSourceOfBase {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn prepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let source_id = self.base.arg(0)?;
        let nosource = source_id.is_empty();
        let source_handle = if nosource {
            None
        } else {
            db.get_source_from_gramps_id(&source_id)?
                .and_then(|s| s.handle)
        };
        *self.prepared.lock().unwrap_or_else(|e| e.into_inner()) = Some(Prepared {
            nosource,
            source_handle,
        });
        Ok(())
    }

    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error> {
        let prepared = self
            .prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| Error::attribute(self.base.class().class_name, "source_handle"))?;
        match prepared.source_handle.filter(|h| !h.is_empty()) {
            None => Ok(prepared.nosource && all_citations(obj)?.is_empty()),
            Some(source_handle) => {
                for citation_handle in all_citations(obj)? {
                    let citation = db.get_citation_from_handle(&citation_handle)?;
                    if citation.source_handle.as_deref() == Some(source_handle.as_str()) {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }
}
