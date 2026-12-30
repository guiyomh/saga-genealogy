//! The sort, the filters, the rows shown and the rows ticked of a list, without GPUI.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use saga_model::baseobj::Handle;

use crate::records::list::model::Row;

/// The choice "Without a tag" among [`ListState::tags`]: no tag has this handle.
pub const UNTAGGED: &str = "";

/// A line of the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridLine {
    /// The heading of a group, with how many cards it has.
    Heading(String, usize),
    /// The cards of these places in [`ListState::visible`].
    Cards(Range<usize>),
}

/// The sort, the filters and the rows shown of a list, without GPUI.
#[derive(Debug, Clone, Default)]
pub struct ListState {
    pub rows: Vec<Row>,
    /// The column sorted on and whether descending; `None` keeps the model's order.
    pub sort: Option<(usize, bool)>,
    /// The quick filter chosen (0: all).
    pub filter: usize,
    /// The text filter, folded as the search folds its queries (`crate::i18n::fold`): lower case, without accents.
    pub text: String,
    /// The rows the rules keep (Gramps' sidebar filter); `None` without rules.
    pub keep: Option<HashSet<Handle>>,
    /// In a hierarchy: the handles of the rows whose children are shown.
    pub expanded: HashSet<Handle>,
    /// In a filtered hierarchy: the rows opened because a descendant is kept.
    pub opened: HashSet<Handle>,
    /// Indexes into `rows` of the rows shown, in order.
    pub visible: Vec<usize>,
    pub hierarchy: bool,
    /// The tags chosen: a row is kept when it has one of them; [`UNTAGGED`] is for those without any.
    pub tags: HashSet<Handle>,
    /// The order of the grid (`ListModel::orders`), whose groups it follows instead of `sort`; `None` for a table.
    pub order: Option<usize>,
    /// The rows ticked; in a hierarchy, only those without children, unless `checks_alone`.
    pub checked: HashSet<Handle>,
    /// A tick takes the row alone (`ListModel::checks_alone`).
    pub checks_alone: bool,
    /// In a hierarchy: how many of the rows without children under a row are ticked, and how many there are.
    marks: HashMap<Handle, (usize, usize)>,
}

impl ListState {
    /// Replace the rows, keep the sort, the filters and the expanded rows.
    pub fn set_rows(&mut self, rows: Vec<Row>, hierarchy: bool) {
        self.rows = rows;
        self.hierarchy = hierarchy;
        self.update();
    }

    /// Sort on `col`: ascending first, descending on a second click.
    pub fn sort_by(&mut self, col: usize) {
        self.sort = match self.sort {
            Some((c, false)) if c == col => Some((col, true)),
            _ => Some((col, false)),
        };
        self.update();
    }

    pub fn set_filter(&mut self, filter: usize) {
        self.filter = filter;
        self.update();
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = crate::i18n::fold(text.trim());
        self.update();
    }

    /// Keep only these rows (the rules' result), or every row.
    pub fn set_keep(&mut self, keep: Option<HashSet<Handle>>) {
        self.keep = keep;
        self.update();
    }

    /// Choose a tag, or leave it.
    pub fn toggle_tag(&mut self, tag: &str) {
        if !self.tags.remove(tag) {
            self.tags.insert(tag.to_owned());
        }
        self.update();
    }

    /// Choose these tags only.
    pub fn set_tags(&mut self, tags: HashSet<Handle>) {
        self.tags = tags;
        self.update();
    }

    fn has_tag(&self, row: &Row) -> bool {
        let own = row.card.as_ref().map_or(&[][..], |card| &card.tags);
        self.tags.is_empty()
            || own.iter().any(|tag| self.tags.contains(tag))
            || own.is_empty() && self.tags.contains(UNTAGGED)
    }

    /// The lines of the grid, `per` cards in each: under their headings when the order has groups.
    pub fn grid_lines(&self, per: usize) -> Vec<GridLine> {
        let per = per.max(1);
        let group = |ix: usize| {
            let card = self.rows[self.visible[ix]].card.as_ref()?;
            card.groups.get(self.order?)
        };
        let mut lines = Vec::new();
        let mut start = 0;
        while start < self.visible.len() {
            let own = group(start);
            let same = |ix: &usize| group(*ix).map(|g| &g.key) == own.map(|g| &g.key);
            let end = start + (start..self.visible.len()).take_while(same).count();
            if let Some(group) = own {
                lines.push(GridLine::Heading(group.title.clone(), end - start));
            }
            let cards = (start..end).step_by(per);
            lines.extend(cards.map(|at| GridLine::Cards(at..(at + per).min(end))));
            start = end;
        }
        lines
    }

    /// The rows shown that have a picture, in order, for the viewer.
    pub fn pictures(&self) -> Vec<&str> {
        let rows = self.visible.iter().map(|&i| &self.rows[i]);
        rows.filter(|row| row.card.as_ref().is_some_and(|card| card.missing.is_none()))
            .map(|row| row.handle.as_str())
            .collect()
    }

    /// Show or hide the children of `handle`.
    pub fn toggle(&mut self, handle: &str) {
        if !self.expanded.remove(handle) {
            self.expanded.insert(handle.to_owned());
        }
        self.update();
    }

    /// Whether something hides rows.
    pub fn filtered(&self) -> bool {
        self.filter != 0 || !self.text.is_empty() || self.keep.is_some() || !self.tags.is_empty()
    }

    fn kept(&self, row: &Row) -> bool {
        (self.filter == 0 || row.flags & (1 << self.filter) != 0)
            && self.keep.as_ref().is_none_or(|k| k.contains(&row.handle))
            && self.has_tag(row)
            && (self.text.is_empty() || {
                // As the Search section reads a query: every word, in any order and in any column, accents and case aside. Gramps' search bar looks for the text as typed in one column.
                let cells: Vec<String> = row
                    .cells
                    .iter()
                    .chain([&row.note])
                    .chain(&row.label)
                    .map(|cell| crate::i18n::fold(cell))
                    .collect();
                self.text
                    .split_whitespace()
                    .all(|word| cells.iter().any(|cell| cell.contains(word)))
            })
    }

    /// How many rows the filters keep: in a hierarchy, those of its closed branches too, and not the rows shown only because they contain one.
    pub fn kept_count(&self) -> usize {
        if self.hierarchy {
            self.rows.iter().filter(|r| self.kept(r)).count()
        } else {
            self.visible.len()
        }
    }

    /// Compute the rows shown. A filtered hierarchy shows the rows kept with their ancestors, which are open, as Gramps' tree models add the missing parents of the nodes a filter keeps (gramps/gui/views/treemodels/treebasemodel.py, `TreeBaseModel.add_node` with `add_parent`).
    pub fn update(&mut self) {
        let filtered = self.filtered();
        let mut opened = HashSet::new();
        let flat = !self.hierarchy;
        let mut visible: Vec<usize> = if flat {
            (0..self.rows.len())
                .filter(|&i| self.kept(&self.rows[i]))
                .collect()
        } else if filtered {
            let index: HashMap<&str, usize> = self
                .rows
                .iter()
                .enumerate()
                .map(|(i, r)| (r.handle.as_str(), i))
                .collect();
            // The rows kept, with their ancestors, which are open.
            let mut keep = vec![false; self.rows.len()];
            let mut found = vec![false; self.rows.len()];
            for (i, row) in self.rows.iter().enumerate() {
                if !self.kept(row) {
                    continue;
                }
                found[i] = true;
                keep[i] = true;
                let mut parent = row.parent.as_deref();
                while let Some(&p) = parent.and_then(|h| index.get(h)) {
                    opened.insert(self.rows[p].handle.clone());
                    if keep[p] {
                        break;
                    }
                    keep[p] = true;
                    parent = self.rows[p].parent.as_deref();
                }
            }
            // A row found can still be opened: its other descendants show under it as without a filter (a Saga addition).
            let mut shown = vec![false; self.rows.len()];
            let mut below = vec![false; self.rows.len()];
            for (i, row) in self.rows.iter().enumerate() {
                let opened_by_hand = row.parent.as_deref().is_some_and(|h| {
                    index.get(h).is_some_and(|&p| {
                        shown[p] && (found[p] || below[p]) && self.expanded.contains(h)
                    })
                });
                shown[i] = keep[i] || opened_by_hand;
                below[i] = !keep[i] && opened_by_hand;
            }
            (0..self.rows.len()).filter(|&i| shown[i]).collect()
        } else {
            let mut shown = HashSet::new();
            let mut out = Vec::new();
            for (i, row) in self.rows.iter().enumerate() {
                let open = match &row.parent {
                    None => true,
                    Some(p) => shown.contains(p.as_str()) && self.expanded.contains(p),
                };
                if open {
                    shown.insert(row.handle.as_str());
                    out.push(i);
                }
            }
            out
        };
        if let Some(order) = self.order {
            visible.sort_by_cached_key(|&i| {
                let row = &self.rows[i];
                let group = row.card.as_ref().and_then(|card| card.groups.get(order));
                let (key, within) = group
                    .map(|g| (g.key.clone(), g.within.clone()))
                    .unwrap_or_default();
                (key, within, row.key(0))
            });
        } else if let Some((col, descending)) = self.sort {
            if flat {
                visible.sort_by_cached_key(|&i| self.rows[i].key(col));
                if descending {
                    visible.reverse();
                }
            } else {
                visible = self.sort_tree(&visible, col, descending);
            }
        }
        self.visible = visible;
        self.opened = opened;
    }

    /// The rows a tick on the row `i` takes: itself, or in a hierarchy the rows without children under it.
    fn leaves(&self, i: usize) -> Vec<usize> {
        let row = &self.rows[i];
        if !self.hierarchy || self.checks_alone || !row.has_children {
            return vec![i];
        }
        (i + 1..self.rows.len())
            .take_while(|&k| self.rows[k].depth > row.depth)
            .filter(|&k| !self.rows[k].has_children)
            .collect()
    }

    /// The ticks after the rows or the ticks changed: those of rows gone are dropped, and the rows with children are counted.
    pub fn sync_checks(&mut self) {
        let leaves: HashSet<&str> = self
            .rows
            .iter()
            .filter(|r| !self.hierarchy || self.checks_alone || !r.has_children)
            .map(|r| r.handle.as_str())
            .collect();
        self.checked.retain(|h| leaves.contains(h.as_str()));
        self.marks.clear();
        if !self.hierarchy || self.checks_alone {
            return;
        }
        // The rows are in depth-first order: the rows above the current one.
        let mut above: Vec<&Row> = Vec::new();
        for row in &self.rows {
            above.truncate(row.depth);
            if row.has_children {
                above.push(row);
                continue;
            }
            let on = usize::from(self.checked.contains(&row.handle));
            for parent in &above {
                let mark = self.marks.entry(parent.handle.clone()).or_default();
                mark.0 += on;
                mark.1 += 1;
            }
        }
    }

    /// Whether a row is ticked; `None` for a row with only some of its rows ticked.
    pub fn check_mark(&self, row: &Row) -> Option<bool> {
        match self.marks.get(&row.handle) {
            Some((0, _)) => Some(false),
            Some((on, all)) if on == all => Some(true),
            Some(_) => None,
            None => Some(self.checked.contains(&row.handle)),
        }
    }

    /// Tick these rows, or untick them when they all are.
    fn toggle_rows(&mut self, rows: Vec<usize>) {
        let all = rows
            .iter()
            .all(|&i| self.checked.contains(&self.rows[i].handle));
        for i in rows {
            let handle = &self.rows[i].handle;
            if all {
                self.checked.remove(handle);
            } else {
                self.checked.insert(handle.clone());
            }
        }
        self.sync_checks();
    }

    /// Tick or untick a row, with every row under it.
    pub fn toggle_check(&mut self, handle: &str) {
        if let Some(i) = self.rows.iter().position(|r| r.handle == handle) {
            self.toggle_rows(self.leaves(i));
        }
    }

    /// The rows a tick on the header takes: those the filters keep, with the rows under them; when a tick takes the row alone, those of them that are shown.
    pub(super) fn all_leaves(&self) -> Vec<usize> {
        if self.checks_alone {
            return self
                .visible
                .iter()
                .copied()
                .filter(|&i| self.kept(&self.rows[i]))
                .collect();
        }
        let mut out: Vec<usize> = (0..self.rows.len())
            .filter(|&i| self.kept(&self.rows[i]))
            .flat_map(|i| self.leaves(i))
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Tick every row the filters keep, or untick them when they all are.
    pub fn toggle_all_checks(&mut self) {
        self.toggle_rows(self.all_leaves());
    }

    /// Whether the children of the row `handle` are shown: opened by hand, or by a filter that keeps a descendant.
    pub fn is_open(&self, handle: &str) -> bool {
        self.opened.contains(handle) || self.expanded.contains(handle)
    }

    /// Sort the rows of a hierarchy among their siblings, each followed by its shown descendants.
    fn sort_tree(&self, shown: &[usize], col: usize, descending: bool) -> Vec<usize> {
        let mut children: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
        for &i in shown {
            children
                .entry(self.rows[i].parent.as_deref())
                .or_default()
                .push(i);
        }
        for list in children.values_mut() {
            list.sort_by_cached_key(|&i| self.rows[i].key(col));
            if descending {
                list.reverse();
            }
            // A group ("No repository") stays after its siblings.
            list.sort_by_key(|&i| self.rows[i].group);
        }
        let mut out = Vec::with_capacity(shown.len());
        let mut stack: Vec<usize> = children.get(&None).cloned().unwrap_or_default();
        stack.reverse();
        while let Some(i) = stack.pop() {
            out.push(i);
            if let Some(kids) = children.get(&Some(self.rows[i].handle.as_str())) {
                stack.extend(kids.iter().rev());
            }
        }
        out
    }
}
