//! Port of gramps/gen/filters/optimizer.py: the handles a filter can match, from the rules that know them in advance (`selected_handles`) and the filters of the same namespace that rules match (`find_filter`).

use std::collections::HashSet;

use saga_model::baseobj::Handle;

use crate::filters::genericfilter::GenericFilter;
use crate::filters::rules::Rule;

/// A set of handles, `None` for "no restriction".
pub type Handles = Option<HashSet<Handle>>;

/// `Optimizer`.
#[derive(Debug)]
pub struct Optimizer<'a> {
    top_level_filter: &'a GenericFilter,
}

impl<'a> Optimizer<'a> {
    /// `Optimizer(top_level_filter)`.
    pub fn new(top_level_filter: &'a GenericFilter) -> Self {
        Optimizer { top_level_filter }
    }

    /// `compute_potential_handles_for_filter`: the handles that can match (`handles_in`) and those that cannot (`handles_out`).
    pub fn compute_potential_handles_for_filter(
        &self,
        filter: &GenericFilter,
    ) -> (Handles, Handles) {
        if filter.flist.is_empty() {
            return (None, None);
        }
        let mut handles_in: Handles = None;
        let mut handles_out: Handles = None;
        for rule in &filter.flist {
            if filter.logical_op == crate::filters::LogicalOp::And || filter.flist.len() == 1 {
                let (rule_in, rule_out) = self.compute_potential_handles_for_rule(rule.as_ref());
                if let Some(rule_in) = rule_in {
                    handles_in = Some(match handles_in {
                        None => rule_in,
                        Some(current) => current.intersection(&rule_in).cloned().collect(),
                    });
                }
                if let Some(rule_out) = rule_out {
                    handles_out = Some(match handles_out {
                        None => rule_out,
                        Some(current) => current.union(&rule_out).cloned().collect(),
                    });
                }
            }
        }
        if filter.invert {
            std::mem::swap(&mut handles_in, &mut handles_out);
        }
        (handles_in, handles_out)
    }

    /// `compute_potential_handles_for_rule`.
    pub fn compute_potential_handles_for_rule(&self, rule: &dyn Rule) -> (Handles, Handles) {
        if let Some(selected) = rule.selected_handles() {
            return (Some(selected), None);
        }
        if let Some(Some(filter)) = rule.find_filter() {
            if self.is_same_namespace(&filter) {
                return self.compute_potential_handles_for_filter(&filter);
            }
        }
        (None, None)
    }

    /// `is_same_namespace`: whether the filter is for the objects of the top level filter.
    pub fn is_same_namespace(&self, filter: &GenericFilter) -> bool {
        self.top_level_filter.namespace == filter.namespace
    }
}
