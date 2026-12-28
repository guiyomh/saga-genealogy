//! The preview of "Normalise sources from web links".

use std::collections::HashSet;

use saga_calc::tool::normalizesources::{NormalizePlan, RepositoryView, Summary, Wording};
use saga_model::baseobj::Handle;

use crate::i18n::tr;

/// The words the tool writes in the tree, in the interface's language.
pub fn normalize_wording() -> Wording {
    Wording {
        view: tr("view {n}"),
        register_title: tr("{repository}, register {key}"),
        tree_title: tr("Geneanet, tree of {user}"),
    }
}

/// A row of the preview: a repository, a register or a citation, by their places in [`NormalizeModel::tree`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizeRow {
    Repository(usize),
    Register(usize, usize),
    Citation(usize, usize, usize),
}

/// What the preview's panel lists: the repositories, registers and citations, or the original sources removed, kept, or with links not recognised.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NormalizeTab {
    #[default]
    Preview,
    Removed,
    Kept,
    Unrecognised,
}

/// The preview of "Normalise sources from web links": the plan, and the repositories and registers unticked.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalizeModel {
    pub plan: NormalizePlan,
    /// The whole plan as a tree, whatever is unticked.
    pub tree: Vec<RepositoryView>,
    /// The keys unticked: a site's key or a register's.
    pub excluded: HashSet<String>,
    /// The plan less what is unticked, and the original sources it still rewrites.
    current: NormalizePlan,
    moved: HashSet<Handle>,
}

impl NormalizeModel {
    pub fn new(plan: NormalizePlan) -> Self {
        let tree = plan.tree();
        let mut model = NormalizeModel {
            current: plan.clone(),
            plan,
            tree,
            excluded: HashSet::new(),
            moved: HashSet::new(),
        };
        model.refresh();
        model
    }

    fn refresh(&mut self) {
        let excluded: Vec<String> = self.excluded.iter().cloned().collect();
        self.current = self.plan.without(&excluded);
        self.moved = self
            .current
            .moves
            .iter()
            .map(|m| m.source.handle.clone())
            .collect();
    }

    /// The plan Apply writes.
    pub fn current(&self) -> &NormalizePlan {
        &self.current
    }

    /// The numbers of what Apply writes.
    pub fn summary(&self) -> Summary {
        self.current.summary()
    }

    /// Tick or untick a repository (all its registers) or a register.
    pub fn toggle(&mut self, row: NormalizeRow) {
        let key = match row {
            NormalizeRow::Repository(r) => self.tree[r].site.key.to_owned(),
            NormalizeRow::Register(r, g) | NormalizeRow::Citation(r, g, _) => {
                self.tree[r].registers[g].register.clone()
            }
        };
        if !self.excluded.remove(&key) {
            self.excluded.insert(key);
        }
        self.refresh();
    }

    /// Whether a row is ticked: a register is unticked with its repository.
    pub fn ticked(&self, row: NormalizeRow) -> bool {
        let site = |r: usize| !self.excluded.contains(self.tree[r].site.key);
        match row {
            NormalizeRow::Repository(r) => site(r),
            NormalizeRow::Register(r, g) | NormalizeRow::Citation(r, g, _) => {
                site(r) && !self.excluded.contains(&self.tree[r].registers[g].register)
            }
        }
    }

    /// Whether a citation is in the plan Apply writes: its register is ticked, and so is every other register its original source has a link to.
    pub fn applied(&self, row: NormalizeRow) -> bool {
        match row {
            NormalizeRow::Citation(r, g, c) => self
                .moved
                .contains(&self.tree[r].registers[g].citations[c].from.handle),
            _ => self.ticked(row),
        }
    }

    /// The lines of a list tab: the original source (to open it) and its text. The preview tab has none: it lists [`Self::rows`].
    pub fn lines(&self, tab: NormalizeTab) -> Vec<(Handle, String)> {
        let plan = &self.current;
        match tab {
            NormalizeTab::Preview => Vec::new(),
            NormalizeTab::Removed => plan
                .moves
                .iter()
                .filter(|m| m.kept_because.is_none())
                .map(|m| {
                    (
                        m.source.handle.clone(),
                        format!("{} · {}", m.source.saga_id, m.title),
                    )
                })
                .collect(),
            NormalizeTab::Kept => plan
                .moves
                .iter()
                .filter_map(|m| {
                    m.kept_because.as_ref().map(|why| {
                        (
                            m.source.handle.clone(),
                            format!("{} · {} ({why})", m.source.saga_id, m.title),
                        )
                    })
                })
                .collect(),
            NormalizeTab::Unrecognised => {
                let mut lines: Vec<(Handle, String)> = self
                    .plan
                    .unrecognised
                    .iter()
                    .map(|u| {
                        (
                            u.source.handle.clone(),
                            format!("{} · {}", u.source.saga_id, u.url),
                        )
                    })
                    .collect();
                for m in &plan.moves {
                    lines.extend(m.unrecognised.iter().map(|u| {
                        (
                            m.source.handle.clone(),
                            format!("{} · {u}", m.source.saga_id),
                        )
                    }));
                }
                lines
            }
        }
    }

    /// The rows of the preview, citations under their register.
    pub fn rows(&self) -> Vec<NormalizeRow> {
        let mut rows = Vec::new();
        for (r, repo) in self.tree.iter().enumerate() {
            rows.push(NormalizeRow::Repository(r));
            for (g, register) in repo.registers.iter().enumerate() {
                rows.push(NormalizeRow::Register(r, g));
                rows.extend((0..register.citations.len()).map(|c| NormalizeRow::Citation(r, g, c)));
            }
        }
        rows
    }
}
