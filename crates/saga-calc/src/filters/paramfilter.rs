//! Port of gramps/gen/filters/_paramfilter.py: a person filter whose rules take their first arguments from parameters.

use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::genericfilter::{GenericFilter, Namespace};
use crate::filters::{Error, FilterError};

/// `ParamFilter`.
#[derive(Debug, Clone)]
pub struct ParamFilter {
    /// The filter itself.
    pub filter: GenericFilter,
    /// `param_list`.
    pub param_list: Vec<String>,
}

impl ParamFilter {
    /// `ParamFilter(source)`: a copy of `source`, or an empty person filter.
    pub fn new(source: Option<&GenericFilter>) -> Self {
        let mut filter = match source {
            Some(source) => GenericFilter::from_source(source),
            None => GenericFilter::new(Namespace::Person),
        };
        filter.need_param = 1;
        ParamFilter {
            filter,
            param_list: Vec::new(),
        }
    }

    /// `set_parameter`.
    pub fn set_parameter(&mut self, param: &str) {
        self.param_list = vec![param.to_owned()];
    }

    /// `apply`: put the parameters in the rules' arguments, then apply the filter.
    pub fn apply(&self, db: &dyn ReadDb, id_list: Option<&[Handle]>) -> Result<Vec<Handle>, Error> {
        for rule in &self.filter.flist {
            let mut new_list = rule.list();
            for (index, param) in self.param_list.iter().enumerate() {
                *new_list.get_mut(index).ok_or_else(|| {
                    Error::raise("IndexError", "list assignment index out of range")
                })? = param.clone();
            }
            rule.set_list(new_list);
        }
        for rule in &self.filter.flist {
            if rule.nrprepare() > 0 {
                return Err(FilterError::new(
                    "Custom filters can not twice be used in a parameter filter",
                    "",
                )
                .into());
            }
            rule.requestprepare(db)?;
        }
        let result = self.filter.apply(db, id_list, false)?;
        for rule in &self.filter.flist {
            rule.requestreset();
        }
        Ok(result)
    }
}
