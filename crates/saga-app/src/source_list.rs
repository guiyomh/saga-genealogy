//! The sources list (D14), with its citations and repositories as tabs: port of the columns, texts and sort keys of gramps/gui/views/treemodels/sourcemodel.py (`SourceModel`), citationbasemodel.py and citationlistmodel.py (`CitationListModel`), and repomodel.py (`RepositoryModel`); of the columns, default columns and actions of gramps/plugins/view/sourceview.py, citationlistview.py and repoview.py; and of the fields of gramps/gui/filters/sidebar/_sourcesidebarfilter.py, _citationsidebarfilter.py and _reposidebarfilter.py.
//!
//! Saga additions (`port/notes.md`, M7, batch 10): citations and repositories are tabs of the sources screen rather than views of their own; the quick filter "Without citation"; the detail panels (a source's repositories, citations and notes; a citation's source and what cites it; a repository's sources).

use std::collections::{HashMap, HashSet};

use saga_calc::filters::{GenericFilter, Namespace};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::grampstype::GrampsType;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::repotype::RepositoryType;
use saga_model::src::Source;
use saga_model::urltype::UrlType;

use crate::empty_state::EmptyState;
use crate::i18n::{gramps, tr};
use crate::list_view::{
    self, Column, Detail, DetailLine, DetailSection, ListModel, Row, change_key, change_text,
    date_cells, field_text, private_text, tag_map, tag_names,
};
use crate::note_list::type_xml;

/// The tabs: sources, citations, repositories.
pub const SOURCES: usize = 0;
pub const CITATIONS: usize = 1;
pub const REPOSITORIES: usize = 2;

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

impl SourceList {
    fn source_rows(db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let cited: HashSet<Handle> = db
            .iter_raw_data(ObjKey::Citation)
            .filter_map(|(_, v)| v.get("source_handle")?.as_str().map(str::to_owned))
            .collect();
        db.iter_sources()
            .filter_map(Result::ok)
            .filter_map(|source| {
                let handle = source.handle.clone()?;
                let flags = list_view::flags(&[!cited.contains(&handle)]);
                Some(Row {
                    cells: vec![
                        title_text(&source),
                        source.get_gramps_id().cloned().unwrap_or_default(),
                        source.author.clone(),
                        source.abbrev.clone(),
                        source.pubinfo.clone(),
                        private_text(source.private),
                        tag_names(&tags, &source.tag_list),
                        change_text(source.change),
                    ],
                    keys: vec![
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        change_key(source.change),
                    ],
                    flags,
                    handle,
                    ..Row::default()
                })
            })
            .collect()
    }

    fn citation_rows(db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let sources: HashMap<Handle, Source> = db
            .iter_sources()
            .filter_map(Result::ok)
            .filter_map(|s| Some((s.handle.clone()?, s)))
            .collect();
        db.iter_citations()
            .filter_map(Result::ok)
            .filter_map(|citation| {
                let handle = citation.handle.clone()?;
                let source = citation
                    .source_handle
                    .as_deref()
                    .and_then(|h| sources.get(h));
                let src = |f: &dyn Fn(&Source) -> String| source.map(f).unwrap_or_default();
                let (date, date_key) = date_cells(citation.get_date_object());
                Some(Row {
                    cells: vec![
                        citation.page.clone(),
                        citation.get_gramps_id().cloned().unwrap_or_default(),
                        date,
                        confidence_text(citation.confidence),
                        private_text(citation.private),
                        tag_names(&tags, &citation.tag_list),
                        change_text(citation.change),
                        src(&|s| s.title.clone()),
                        src(&|s| s.get_gramps_id().cloned().unwrap_or_default()),
                        src(&|s| s.author.clone()),
                        src(&|s| s.abbrev.clone()),
                        src(&|s| s.pubinfo.clone()),
                        src(&|s| private_text(s.private)),
                        src(&|s| change_text(s.change)),
                    ],
                    keys: vec![
                        String::new(),
                        String::new(),
                        date_key,
                        // `citation_sort_confidence`: the level, "" for 0, which sorts first as "0" does.
                        citation.confidence.to_string(),
                        String::new(),
                        String::new(),
                        change_key(citation.change),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        src(&|s| change_key(s.change)),
                    ],
                    flags: 1,
                    handle,
                    ..Row::default()
                })
            })
            .collect()
    }

    fn repository_rows(db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        db.iter_repositories()
            .filter_map(Result::ok)
            .filter_map(|repo| {
                let handle = repo.handle.clone()?;
                let address = repo.address_list.first();
                let addr = |f: &dyn Fn(&saga_model::address::Address) -> String| {
                    address.map(f).unwrap_or_default()
                };
                let mut keys = vec![String::new(); 15];
                keys[14] = change_key(repo.change);
                Some(Row {
                    cells: vec![
                        repo.name.clone(),
                        repo.get_gramps_id().cloned().unwrap_or_default(),
                        repo.r#type.to_string(),
                        url_of(&repo, UrlType::WEB_HOME),
                        addr(&|a| a.street.clone()),
                        addr(&|a| a.locality.clone()),
                        addr(&|a| a.city.clone()),
                        addr(&|a| a.state.clone()),
                        addr(&|a| a.country.clone()),
                        addr(&|a| a.postal.clone()),
                        url_of(&repo, UrlType::EMAIL),
                        url_of(&repo, UrlType::WEB_SEARCH),
                        private_text(repo.private),
                        tag_names(&tags, &repo.tag_list),
                        change_text(repo.change),
                    ],
                    keys,
                    flags: 1,
                    handle,
                    ..Row::default()
                })
            })
            .collect()
    }

    fn source_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
        let source = db.get_source_from_handle(handle).ok()?;
        let mut fields = Vec::new();
        for (label, value) in [
            (gramps("Author"), &source.author),
            (tr("Publication Information"), &source.pubinfo),
            (gramps("Abbreviation"), &source.abbrev),
        ] {
            if !value.is_empty() {
                fields.push((label, value.clone()));
            }
        }
        let repositories: Vec<DetailLine> = source
            .reporef_list
            .iter()
            .filter_map(|r| {
                let repo = db.get_repository_from_handle(r.r#ref.as_deref()?).ok()?;
                Some(DetailLine {
                    links: Vec::new(),
                    text: repo.name.clone(),
                    note: r.call_number.clone(),
                    target: repo.handle.clone().map(|h| (ObjKey::Repository, h)),
                })
            })
            .collect();
        let mut sections = Vec::new();
        if !repositories.is_empty() {
            sections.push(DetailSection {
                title: gramps("Repositories"),
                count: Some(repositories.len()),
                lines: repositories,
            });
        }
        let mut citations: Vec<Handle> = db
            .find_backlink_handles(handle, Some(&["Citation"]))
            .into_iter()
            .map(|(_, h)| h)
            .collect();
        citations.sort();
        let count = citations.len();
        let lines = citations
            .iter()
            .take(list_view::DETAIL_LINES)
            .filter_map(|h| db.get_citation_from_handle(h).ok())
            .map(|c| DetailLine {
                links: Vec::new(),
                text: if c.page.is_empty() {
                    c.get_gramps_id().cloned().unwrap_or_default()
                } else {
                    c.page.clone()
                },
                note: saga_date::datehandler::display(c.get_date_object()),
                target: c.handle.clone().map(|h| (ObjKey::Citation, h)),
            })
            .collect();
        sections.push(DetailSection {
            title: gramps("Citations"),
            count: Some(count),
            lines,
        });
        sections.extend(list_view::note_section(db, &source.note_list));
        Some(Detail {
            map: None,
            kind: gramps("Source"),
            id: source.get_gramps_id().cloned().unwrap_or_default(),
            title: title_text(&source),
            subtitle: source.author.clone(),
            fields,
            sections,
        })
    }

    fn citation_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
        let citation = db.get_citation_from_handle(handle).ok()?;
        let source = citation
            .source_handle
            .as_deref()
            .and_then(|h| db.get_source_from_handle(h).ok());
        let mut fields = Vec::new();
        let date = saga_date::datehandler::display(citation.get_date_object());
        if !date.is_empty() {
            fields.push((gramps("Date"), date));
        }
        fields.push((tr("Confidence"), confidence_text(citation.confidence)));
        let mut sections = Vec::new();
        if let Some(source) = &source {
            sections.push(DetailSection {
                title: gramps("Source"),
                count: None,
                lines: vec![DetailLine {
                    links: Vec::new(),
                    text: title_text(source),
                    note: source.get_gramps_id().cloned().unwrap_or_default(),
                    target: source.handle.clone().map(|h| (ObjKey::Source, h)),
                }],
            });
        }
        sections.push(list_view::backlink_section(db, tr("Used by"), handle, None));
        sections.extend(list_view::note_section(db, &citation.note_list));
        Some(Detail {
            map: None,
            kind: gramps("Citation"),
            id: citation.get_gramps_id().cloned().unwrap_or_default(),
            title: if citation.page.is_empty() {
                source.as_ref().map(title_text).unwrap_or_default()
            } else {
                citation.page.clone()
            },
            subtitle: source.as_ref().map(title_text).unwrap_or_default(),
            fields,
            sections,
        })
    }

    fn repository_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
        let repo = db.get_repository_from_handle(handle).ok()?;
        let mut fields = Vec::new();
        if let Some(a) = repo.address_list.first() {
            let parts: Vec<&str> = [&a.street, &a.locality, &a.city, &a.state, &a.country]
                .into_iter()
                .map(String::as_str)
                .filter(|s| !s.is_empty())
                .collect();
            if !parts.is_empty() {
                fields.push((tr("Address"), parts.join(", ")));
            }
        }
        for url in &repo.urls {
            fields.push((url.r#type.to_string(), url.path.clone()));
        }
        let mut sections = vec![list_view::backlink_section(
            db,
            gramps("Sources"),
            handle,
            Some(&["Source"]),
        )];
        sections.extend(list_view::note_section(db, &repo.note_list));
        Some(Detail {
            map: None,
            kind: gramps("Repository"),
            id: repo.get_gramps_id().cloned().unwrap_or_default(),
            title: repo.name.clone(),
            subtitle: repo.r#type.to_string(),
            fields,
            sections,
        })
    }
}

impl ListModel for SourceList {
    fn title(&self) -> String {
        gramps("Sources")
    }

    fn tabs(&self) -> Vec<String> {
        vec![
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
            _ => ObjKey::Source,
        }
    }

    /// `SourceView.COLUMNS`, `CitationListView.COLUMNS` or `RepositoryView.COLUMNS` in the order of their `columns.rank`, with `columns.visible` and `columns.size`.
    fn columns(&self) -> Vec<Column> {
        match self.tab {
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
            SOURCES => vec![tr("All"), tr("Without citation")],
            _ => Vec::new(),
        }
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        match self.tab {
            CITATIONS => Self::citation_rows(db),
            REPOSITORIES => Self::repository_rows(db),
            _ => Self::source_rows(db),
        }
    }

    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        match self.tab {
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

    /// The fields of `SourceSidebarFilter`, `CitationSidebarFilter` (without "Min. Conf.") or `RepoSidebarFilter`.
    fn rule_fields(&self) -> Vec<String> {
        match self.tab {
            CITATIONS => vec![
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
            CITATIONS => {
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
