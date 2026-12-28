//! The sources list (D14), with its citations and repositories as tabs: port of the columns, texts and sort keys of gramps/gui/views/treemodels/sourcemodel.py (`SourceModel`), citationbasemodel.py and citationlistmodel.py (`CitationListModel`), and repomodel.py (`RepositoryModel`); of the columns, default columns and actions of gramps/plugins/view/sourceview.py, citationlistview.py and repoview.py; and of the fields of gramps/gui/filters/sidebar/_sourcesidebarfilter.py, _citationsidebarfilter.py and _reposidebarfilter.py.
//!
//! Saga additions (`port/notes.md`, M7, batch 10): citations and repositories are tabs of the sources screen rather than views of their own; the quick filter "Without citation"; the detail panels (a source's repositories, citations and notes; a citation's source and what cites it; a repository's sources).
//!
//! The first tab, the hierarchy, ports gramps/gui/views/treemodels/citationtreemodel.py (`CitationTreeModel`: each source at the top, `add_row`, each citation under its source, `add_row2`) and the columns of gramps/plugins/view/citationtreeview.py (`CitationTreeView`, with its "Add citation", `share`, and its rules, the citation sidebar filter). Saga additions (`port/notes.md`, M7, sources hierarchy): a level of repositories above the sources, each source under the repository of its first reference, those without one under a last group "No repository"; the title of a source shown without the repository's name it starts with; a count of citations; the contextual "+ New" buttons; the web links of a citation and a repository in the detail panel. A citation shows the number of its record, taken from its page, and who the record is about (`saga_calc::recordnumber`, `saga_calc::tool::duplicaterecords::subjects`).

mod detail;
mod rows;

use std::collections::HashMap;

use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::recordnumber::{self, Page};
use saga_calc::tool::duplicaterecords::Subject;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::repo::Repository;
use saga_model::repotype::RepositoryType;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_usecases::labels::{people_names, record_number};

use crate::i18n::{gramps, tr};
use crate::records::list::model::{Column, Detail, ListModel, NewAction, RecordLink, Row};
use crate::records::list::texts::field_text;
use crate::records::note_list::type_xml;
use crate::ui::empty_state::EmptyState;

/// The tabs: the hierarchy, then the flat lists of sources, citations and repositories.
pub const HIERARCHY: usize = 0;
pub const SOURCES: usize = 1;
pub const CITATIONS: usize = 2;
pub const REPOSITORIES: usize = 3;

/// The handle of the hierarchy's group of the sources without a repository: no object has it.
pub const NO_REPOSITORY: &str = "saga:no-repository";

/// The model of the sources screen.
#[derive(Default)]
pub struct SourceList {
    tab: usize,
}

/// The model of this list: the rail entry is enabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    Some(Box::new(SourceList::default()))
}

/// `SourceModel.column_title`: the title on one line.
fn title_text(source: &Source) -> String {
    source.title.replace('\n', " ")
}

/// What the page column shows for a citation that has no volume or page, so that its row can be read; the page stays empty.
fn page_label(page: &str) -> Option<String> {
    page.trim().is_empty().then(|| tr("Without volume/page"))
}

/// The number of the record first, then where it is: "Acte n° 3 · vue 122"; `None` without a number.
fn record_label(page: &Page) -> Option<String> {
    let number = record_number(page.number.as_deref()?);
    Some(if page.place.is_empty() {
        number
    } else {
        format!("{number} · {}", page.place)
    })
}

/// Offer to number the records of a source that share a view with another and have no number: nothing else tells them apart.
fn hint_same_view(rows: &mut [Row]) {
    let pages: Vec<Page> = rows
        .iter()
        .map(|r| recordnumber::split(&r.cells[0]))
        .collect();
    let mut views: HashMap<String, usize> = HashMap::new();
    for page in &pages {
        *views.entry(page.place.to_lowercase()).or_default() += 1;
    }
    for (row, page) in rows.iter_mut().zip(&pages) {
        if page.number.is_none() && !page.place.is_empty() && views[&page.place.to_lowercase()] > 1
        {
            row.hint = Some(tr("+ record no."));
        }
    }
}

/// The title of a source without the name of the repository it starts with, for a row under that repository: "Archives du Nord — Lille, 1845" and "Archives du Nord, register 12" give "Lille, 1845" and "register 12". `None` when the title does not start with the name and a separator, or when nothing readable would be left.
fn title_under(title: &str, repository: &str) -> Option<String> {
    let name = repository.trim();
    if name.is_empty() {
        return None;
    }
    let rest = title.trim_start().strip_prefix(name)?;
    let after = rest.trim_start();
    // A dash separates only after a space: "Archives-Nord" is not "Nord" in "Archives".
    let separators: &[char] = if after.len() < rest.len() {
        &[',', ':', '—', '–', '-']
    } else {
        &[',', ':', '—', '–']
    };
    let left = after.strip_prefix(separators)?.trim();
    left.chars()
        .any(char::is_alphanumeric)
        .then(|| left.to_owned())
}

/// The translated name of a confidence level (`_(conf_strings[confidence])`).
pub fn confidence_text(confidence: i64) -> String {
    saga_calc::string::conf_strings()
        .into_iter()
        .find(|(level, _)| *level == confidence)
        .map(|(_, name)| gramps(&name))
        .unwrap_or_default()
}

/// The first URL of a type of a repository (`RepositoryModel.column_email`, `column_home_url`, `column_search_url`).
fn url_of(repo: &Repository, kind: i32) -> String {
    repo.urls
        .iter()
        .find(|u| u.r#type.value() == kind)
        .map(|u| u.path.clone())
        .unwrap_or_default()
}

/// A count as a sort key: zero-padded, so that 9 sorts before 10.
fn count_key(count: usize) -> String {
    format!("{count:010}")
}

/// The card of an event, a person or a family that uses a citation: it opens the person when there is only one. The other objects are in "Used by".
pub(crate) fn subject_card(subject: &Subject) -> Option<RecordLink> {
    let own = ObjKey::from_class_name(&subject.class)?;
    let target = match subject.people.as_slice() {
        [] => return None,
        [(person, _)] => (ObjKey::Person, person.clone()),
        _ => (own, subject.handle.clone()),
    };
    let note = match &subject.event {
        Some((_, event, 0)) => event.clone(),
        Some((_, event, year)) => format!("{event} · {year}"),
        None => saga_usecases::delete::class_label(own),
    };
    Some(RecordLink {
        icon: if target.0 == ObjKey::Person {
            "person"
        } else {
            "family"
        },
        title: people_names(&subject.people),
        note,
        target,
    })
}

/// The row of a repository or of the group at the top of the hierarchy, from its first cells.
fn top_row(handle: Handle, cells: [String; 7], keys: Vec<String>) -> Row {
    let mut cells = cells.to_vec();
    cells.resize(11, String::new());
    Row {
        cells,
        keys,
        flags: 1,
        handle,
        ..Row::default()
    }
}

impl SourceList {}

impl ListModel for SourceList {
    fn title(&self) -> String {
        gramps("Sources")
    }

    fn tabs(&self) -> Vec<String> {
        vec![
            tr("Hierarchy"),
            gramps("Sources"),
            gramps("Citations"),
            gramps("Repositories"),
        ]
    }

    fn tab(&self) -> usize {
        self.tab
    }

    fn set_tab(&mut self, tab: usize) {
        self.tab = tab.min(REPOSITORIES);
    }

    fn key(&self) -> ObjKey {
        match self.tab {
            CITATIONS => ObjKey::Citation,
            REPOSITORIES => ObjKey::Repository,
            // The hierarchy's rows carry their kind; "+ New" of its empty state adds a source.
            _ => ObjKey::Source,
        }
    }

    fn hierarchy(&self) -> bool {
        self.tab == HIERARCHY
    }

    /// The hierarchy, the sources and the citations: a repository of the flat list has no citation of its own.
    fn checkable(&self) -> bool {
        self.tab != REPOSITORIES
    }

    /// The hierarchy: "+ Citation" in the selected source or in the source of the selected citation (`CitationTreeView.share`), "+ Source" in the selected repository, and "+ Source" and "+ Repository" at hand. The flat lists: their one button.
    fn new_actions(&self, selected: Option<&Row>) -> Vec<NewAction> {
        let action = |label: String, key, parent| NewAction { label, key, parent };
        if self.tab != HIERARCHY {
            return self
                .new_label()
                .map(|label| vec![action(label, self.key(), None)])
                .unwrap_or_default();
        }
        let mut actions = Vec::new();
        let source = match selected.and_then(|r| Some((r.kind?, r))) {
            Some((ObjKey::Source, row)) => Some(row.handle.clone()),
            Some((ObjKey::Citation, row)) => row.parent.clone(),
            _ => None,
        };
        if let Some(source) = source {
            actions.push(action(
                tr("+ Citation"),
                ObjKey::Citation,
                Some((ObjKey::Source, source)),
            ));
        }
        let repository = selected
            .filter(|r| r.kind == Some(ObjKey::Repository))
            .map(|r| (ObjKey::Repository, r.handle.clone()));
        actions.push(action(tr("+ Source"), ObjKey::Source, repository));
        actions.push(action(tr("+ Repository"), ObjKey::Repository, None));
        actions
    }

    /// The hierarchy: "9 repositories · 396 sources · 660 citations".
    fn summary(&self, rows: &[Row]) -> Option<String> {
        if self.tab != HIERARCHY {
            return None;
        }
        let count = |key| rows.iter().filter(|r| r.kind == Some(key)).count();
        Some(
            [
                (ObjKey::Repository, gramps("Repositories")),
                (ObjKey::Source, gramps("Sources")),
                (ObjKey::Citation, gramps("Citations")),
            ]
            .into_iter()
            .map(|(key, label)| format!("{} {}", count(key), label.to_lowercase()))
            .collect::<Vec<_>>()
            .join(" · "),
        )
    }

    /// `SourceView.COLUMNS`, `CitationListView.COLUMNS` or `RepositoryView.COLUMNS` in the order of their `columns.rank`, with `columns.visible` and `columns.size`.
    fn columns(&self) -> Vec<Column> {
        match self.tab {
            // `CitationTreeView.COLUMNS` in its `columns.rank`, the first one also holding a repository's name, then the count of citations.
            HIERARCHY => vec![
                Column::new(tr("Name / Title / Volume/Page"), None),
                Column::new(gramps("ID"), Some(75.)),
                Column::hidden(gramps("Date"), Some(100.)),
                Column::hidden(tr("Confidence"), Some(75.)),
                Column::hidden(gramps("Private"), Some(40.)),
                Column::hidden(gramps("Tags"), Some(100.)),
                Column::hidden(tr("Last Changed"), Some(100.)),
                Column::new(tr("Source: Author"), Some(150.)),
                Column::hidden(tr("Source: Abbreviation"), Some(100.)),
                Column::new(tr("Source: Publication Information"), Some(150.)),
                Column::new(gramps("Citations"), Some(80.)),
            ],
            CITATIONS => vec![
                Column::new(tr("Volume/Page"), None),
                Column::new(gramps("ID"), Some(75.)),
                Column::new(gramps("Date"), Some(130.)),
                Column::new(tr("Confidence"), Some(110.)),
                Column::hidden(gramps("Private"), Some(40.)),
                Column::hidden(gramps("Tags"), Some(100.)),
                Column::hidden(tr("Last Changed"), Some(150.)),
                Column::hidden(tr("Source: Title"), Some(200.)),
                Column::hidden(tr("Source: ID"), Some(75.)),
                Column::hidden(tr("Source: Author"), Some(120.)),
                Column::hidden(tr("Source: Abbreviation"), Some(100.)),
                Column::hidden(tr("Source: Publication Information"), Some(150.)),
                Column::hidden(tr("Source: Private"), Some(40.)),
                Column::hidden(tr("Source: Last Changed"), Some(150.)),
            ],
            REPOSITORIES => vec![
                Column::new(gramps("Name"), None),
                Column::new(gramps("ID"), Some(75.)),
                Column::new(gramps("Type"), Some(100.)),
                Column::new(tr("Home URL"), Some(250.)),
                Column::new(gramps("Street"), Some(150.)),
                Column::hidden(gramps("Locality"), Some(100.)),
                Column::hidden(gramps("City"), Some(100.)),
                Column::hidden(tr("State/County"), Some(100.)),
                Column::hidden(gramps("Country"), Some(100.)),
                Column::hidden(tr("ZIP/Postal Code"), Some(100.)),
                Column::hidden(tr("Email"), Some(100.)),
                Column::hidden(tr("Search URL"), Some(100.)),
                Column::hidden(gramps("Private"), Some(40.)),
                Column::hidden(gramps("Tags"), Some(100.)),
                Column::hidden(tr("Last Changed"), Some(150.)),
            ],
            _ => vec![
                Column::new(gramps("Title"), None),
                Column::new(gramps("ID"), Some(75.)),
                Column::new(gramps("Author"), Some(150.)),
                Column::hidden(gramps("Abbreviation"), Some(100.)),
                Column::new(tr("Publication Information"), Some(180.)),
                Column::hidden(gramps("Private"), Some(40.)),
                Column::hidden(gramps("Tags"), Some(100.)),
                Column::hidden(tr("Last Changed"), Some(150.)),
            ],
        }
    }

    fn filters(&self) -> Vec<String> {
        match self.tab {
            HIERARCHY | SOURCES => vec![tr("All"), tr("Without citation")],
            _ => Vec::new(),
        }
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        match self.tab {
            HIERARCHY => Self::hierarchy_rows(db),
            CITATIONS => Self::citation_rows(db),
            REPOSITORIES => Self::repository_rows(db),
            _ => Self::source_rows(db),
        }
    }

    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        match self.tab {
            // `CitationTreeView.get_source_or_citation`, with the repositories and the group.
            HIERARCHY if handle == NO_REPOSITORY => Some(Self::group_detail(db)),
            HIERARCHY => Self::repository_detail(db, handle)
                .or_else(|| Self::source_detail(db, handle))
                .or_else(|| Self::citation_detail(db, handle)),
            CITATIONS => Self::citation_detail(db, handle),
            REPOSITORIES => Self::repository_detail(db, handle),
            _ => Self::source_detail(db, handle),
        }
    }

    fn new_label(&self) -> Option<String> {
        Some(match self.tab {
            CITATIONS => tr("+ Citation"),
            REPOSITORIES => tr("+ Repository"),
            _ => tr("+ Source"),
        })
    }

    fn empty(&self) -> EmptyState {
        let (title, text, action) = match self.tab {
            CITATIONS => (
                tr("No citation yet"),
                tr("A citation points to the page of a source that proves a fact."),
                tr("+ Citation"),
            ),
            REPOSITORIES => (
                tr("No repository yet"),
                tr("Repositories are the archives and libraries that keep the sources."),
                tr("+ Repository"),
            ),
            _ => (
                tr("No source yet"),
                tr("Sources are the registers, books and documents the tree rests on."),
                tr("+ Source"),
            ),
        };
        EmptyState {
            title,
            text,
            action: Some(action),
            steps: Vec::new(),
        }
    }

    /// The fields of `SourceSidebarFilter`, `CitationSidebarFilter` (without "Min. Conf."; also the hierarchy's, as Gramps' tree filters its citations) or `RepoSidebarFilter`.
    fn rule_fields(&self) -> Vec<String> {
        match self.tab {
            HIERARCHY | CITATIONS => vec![
                tr("Source: ID"),
                tr("Source: Title"),
                tr("Source: Author"),
                tr("Source: Abbreviation"),
                tr("Source: Publication"),
                tr("Source: Note"),
                gramps("ID"),
                tr("Volume/Page"),
                gramps("Date"),
                gramps("Note"),
                gramps("Tag"),
                tr("Custom filter"),
            ],
            REPOSITORIES => vec![
                gramps("ID"),
                gramps("Name"),
                gramps("Type"),
                tr("Address"),
                gramps("URL"),
                gramps("Note"),
                gramps("Tag"),
                tr("Custom filter"),
            ],
            _ => vec![
                gramps("ID"),
                gramps("Title"),
                gramps("Author"),
                gramps("Abbreviation"),
                tr("Publication"),
                gramps("Note"),
                gramps("Tag"),
                tr("Custom filter"),
            ],
        }
    }

    /// `SourceSidebarFilter.get_filter`, `CitationSidebarFilter.get_filter` (with the minimum confidence "0", its default, very low) or `RepoSidebarFilter.get_filter`.
    fn rule_filter(&self, rules: &[(usize, String)]) -> Option<GenericFilter> {
        use saga_calc::filters::rules::{citation, repository, source};
        if rules.is_empty() {
            return None;
        }
        let v = |f| field_text(rules, f);
        let filter = match self.tab {
            HIERARCHY | CITATIONS => {
                let mut filter = GenericFilter::new(Namespace::Citation);
                if !v(6).is_empty() {
                    filter.add_rule(citation::REG_EXP_ID_OF.new_rule(vec![v(6)], false, false));
                }
                filter.add_rule(citation::hascitation::CLASS.new_rule(
                    vec![v(7), v(8), "0".to_owned()],
                    false,
                    false,
                ));
                if !v(0).is_empty() {
                    filter.add_rule(citation::regexpsourceidof::CLASS.new_rule(
                        vec![v(0)],
                        false,
                        false,
                    ));
                }
                filter.add_rule(citation::hassource::CLASS.new_rule(
                    vec![v(1), v(2), v(3), v(4)],
                    false,
                    false,
                ));
                if !v(9).is_empty() {
                    filter.add_rule(citation::HAS_NOTE_REGEXP.new_rule(vec![v(9)], false, false));
                }
                if !v(5).is_empty() {
                    filter.add_rule(citation::hassourcenoteregexp::CLASS.new_rule(
                        vec![v(5)],
                        false,
                        false,
                    ));
                }
                if !v(10).is_empty() {
                    filter.add_rule(citation::HAS_TAG.new_rule(vec![v(10)], false, false));
                }
                if !v(11).is_empty() {
                    filter.add_rule(citation::MATCHES_FILTER.new_rule(vec![v(11)], false, false));
                }
                filter
            }
            REPOSITORIES => {
                let mut filter = GenericFilter::new(Namespace::Repository);
                if !v(0).is_empty() {
                    filter.add_rule(repository::REG_EXP_ID_OF.new_rule(vec![v(0)], false, false));
                }
                filter.add_rule(repository::hasrepo::CLASS.new_rule(
                    vec![v(1), type_xml::<RepositoryType>(&v(2)), v(3), v(4)],
                    false,
                    false,
                ));
                if !v(5).is_empty() {
                    filter.add_rule(repository::HAS_NOTE_REGEXP.new_rule(vec![v(5)], false, false));
                }
                if !v(6).is_empty() {
                    filter.add_rule(repository::HAS_TAG.new_rule(vec![v(6)], false, false));
                }
                if !v(7).is_empty() {
                    filter.add_rule(repository::MATCHES_FILTER.new_rule(vec![v(7)], false, false));
                }
                filter
            }
            _ => {
                let mut filter = GenericFilter::new(Namespace::Source);
                if !v(0).is_empty() {
                    filter.add_rule(source::REG_EXP_ID_OF.new_rule(vec![v(0)], false, false));
                }
                filter.add_rule(source::HAS_SOURCE.new_rule(
                    vec![v(1), v(2), v(3), v(4)],
                    false,
                    false,
                ));
                if !v(5).is_empty() {
                    filter.add_rule(source::HAS_NOTE_REGEXP.new_rule(vec![v(5)], false, false));
                }
                if !v(6).is_empty() {
                    filter.add_rule(source::HAS_TAG.new_rule(vec![v(6)], false, false));
                }
                if !v(7).is_empty() {
                    filter.add_rule(source::MATCHES_FILTER.new_rule(vec![v(7)], false, false));
                }
                filter
            }
        };
        Some(filter)
    }
}
