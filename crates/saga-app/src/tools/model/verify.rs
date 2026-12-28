//! "Verify the Data": the warnings grouped by message, their marks, and the file where the marks are kept.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use saga_calc::tool::verify::{ERROR, VerifyResult};
use saga_db::dbconst::ObjKey;
use saga_model::baseobj::Handle;
use serde_json::{Value, json};

use crate::tools::model::MARKS_DIR;

/// A rule's ID and parameters, as `Rule.report_itself` gives them.
pub type RuleId = (i64, Vec<i64>);

/// `VerifyResults.ignores`: the rules marked for each object.
pub type Ignores = BTreeMap<Handle, BTreeSet<RuleId>>;

/// Keep the marks files of this thread in `dir` rather than Saga's user data directory, or there again with `None`; for tests, which must not touch the user's.
pub fn set_marks_dir(dir: Option<PathBuf>) {
    MARKS_DIR.with(|d| *d.borrow_mut() = dir);
}

/// `_set_filename`: the file of a tree's marks, named by the MD5 of the tree's path with the extension `vfm`, in Saga's user data directory (Gramps' `USER_DATA_VERSION`).
pub fn ignores_path(tree_path: &Path) -> PathBuf {
    let dir = MARKS_DIR
        .with(|d| d.borrow().clone())
        .unwrap_or_else(saga_db::recentfiles::user_data_dir);
    let md5 = saga_db::file::md5_hex(tree_path.to_string_lossy().as_bytes());
    dir.join(format!("{md5}.vfm"))
}

/// `load_ignored`: the marks kept in `path`, none when the file is missing or cannot be read. Saga writes JSON (`{handle: [[rule, [parameters…]], …]}`) where Gramps pickles its dictionary.
pub fn load_ignored(path: &Path) -> Ignores {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Ignores::new();
    };
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
        return Ignores::new();
    };
    let mut ignores = Ignores::new();
    for (handle, rules) in map {
        let set: BTreeSet<RuleId> = rules
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|rule| {
                let id = rule.get(0)?.as_i64()?;
                let params = rule
                    .get(1)?
                    .as_array()?
                    .iter()
                    .filter_map(Value::as_i64)
                    .collect();
                Some((id, params))
            })
            .collect();
        ignores.insert(handle, set);
    }
    ignores
}

/// `save_ignored`: write the marks to `path`; whether it was written.
pub fn save_ignored(path: &Path, ignores: &Ignores) -> bool {
    let map: serde_json::Map<String, Value> = ignores
        .iter()
        .map(|(handle, rules)| {
            let rules: Vec<Value> = rules
                .iter()
                .map(|(id, params)| json!([id, params]))
                .collect();
            (handle.clone(), Value::Array(rules))
        })
        .collect();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(path, Value::Object(map).to_string()).is_ok()
}

/// A group of `VerifyResults`' tree: the warnings with the same message.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifyGroup {
    pub msg: String,
    /// The rows of the group, indexes into [`VerifyModel::rows`].
    pub rows: Vec<usize>,
    /// The first warning's severity is an error: the line is red.
    pub error: bool,
}

/// The list of `VerifyResults`: the results, each with its mark, grouped by message in the order they came.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VerifyModel {
    pub rows: Vec<(VerifyResult, bool)>,
    pub groups: Vec<VerifyGroup>,
    /// "Hide marked".
    pub hide_marked: bool,
}

impl VerifyModel {
    /// `add_results` for each result: marked when `ignores` has its rule for its object; grouped by message (`parent_iter_cache`, keyed by the message since some rules have messages of their own).
    pub fn new(results: Vec<VerifyResult>, ignores: &Ignores) -> Self {
        let mut model = VerifyModel::default();
        for result in results {
            let marked = ignores
                .get(&result.handle)
                .is_some_and(|rules| rules.contains(&result.rule_id));
            let index = model.rows.len();
            match model.groups.iter_mut().find(|g| g.msg == result.msg) {
                Some(group) => group.rows.push(index),
                None => model.groups.push(VerifyGroup {
                    msg: result.msg.clone(),
                    rows: vec![index],
                    error: result.severity == ERROR,
                }),
            }
            model.rows.push((result, marked));
        }
        model
    }

    /// The number of marked warnings.
    pub fn marked(&self) -> usize {
        self.rows.iter().filter(|(_, m)| *m).count()
    }

    /// Whether every warning of a group is marked: the group's own mark.
    pub fn group_marked(&self, group: usize) -> bool {
        self.groups[group].rows.iter().all(|&r| self.rows[r].1)
    }

    /// `selection_toggled` on a warning.
    pub fn toggle(&mut self, row: usize) {
        self.rows[row].1 = !self.rows[row].1;
    }

    /// `selection_toggled` on a group: its warnings all take the opposite of the group's mark.
    pub fn toggle_group(&mut self, group: usize) {
        let mark = !self.group_marked(group);
        for &row in &self.groups[group].rows {
            self.rows[row].1 = mark;
        }
    }

    /// `mark_unmark`: Mark all, Unmark all.
    pub fn mark_all(&mut self, mark: bool) {
        for row in &mut self.rows {
            row.1 = mark;
        }
    }

    /// `invert_clicked`.
    pub fn invert(&mut self) {
        for row in &mut self.rows {
            row.1 = !row.1;
        }
    }

    /// The groups shown and their warnings shown: all, or with "Hide marked" those not marked (a group whose warnings are all marked is hidden).
    pub fn visible(&self) -> Vec<(usize, Vec<usize>)> {
        self.groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                let rows: Vec<usize> = group
                    .rows
                    .iter()
                    .copied()
                    .filter(|&r| !(self.hide_marked && self.rows[r].1))
                    .collect();
                (index, rows)
            })
            .filter(|(_, rows)| !rows.is_empty())
            .collect()
    }

    /// `set_parent_text`: the group's message with the number of its warnings shown.
    pub fn group_text(&self, group: usize, shown: usize) -> String {
        format!("{} ({shown})", self.groups[group].msg)
    }

    /// `get_new_marking`: the marks of the warnings listed, to be saved.
    pub fn ignores(&self) -> Ignores {
        let mut ignores = Ignores::new();
        for (result, marked) in &self.rows {
            if *marked {
                ignores
                    .entry(result.handle.clone())
                    .or_default()
                    .insert(result.rule_id.clone());
            }
        }
        ignores
    }
}

/// The table of an object a warning names: Gramps' `Rule.TYPE_PERSON` or `TYPE_FAMILY`.
pub fn verify_key(the_type: &str) -> ObjKey {
    if the_type == "Family" {
        ObjKey::Family
    } else {
        ObjKey::Person
    }
}
