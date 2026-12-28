//! The sources list (D14), with its citations and repositories as tabs: port of the columns, texts and sort keys of gramps/gui/views/treemodels/sourcemodel.py (`SourceModel`), citationbasemodel.py and citationlistmodel.py (`CitationListModel`), and repomodel.py (`RepositoryModel`); of the columns, default columns and actions of gramps/plugins/view/sourceview.py, citationlistview.py and repoview.py; and of the fields of gramps/gui/filters/sidebar/_sourcesidebarfilter.py, _citationsidebarfilter.py and _reposidebarfilter.py.
//!
//! Saga additions (`port/notes.md`, M7, batch 10): citations and repositories are tabs of the sources screen rather than views of their own; the quick filter "Without citation"; the detail panels (a source's repositories, citations and notes; a citation's source and what cites it; a repository's sources).
//!
//! The first tab, the hierarchy, ports gramps/gui/views/treemodels/citationtreemodel.py (`CitationTreeModel`: each source at the top, `add_row`, each citation under its source, `add_row2`) and the columns of gramps/plugins/view/citationtreeview.py (`CitationTreeView`, with its "Add citation", `share`, and its rules, the citation sidebar filter). Saga additions (`port/notes.md`, M7, sources hierarchy): a level of repositories above the sources, each source under the repository of its first reference, those without one under a last group "No repository"; the title of a source shown without the repository's name it starts with; a count of citations; the contextual "+ New" buttons; the web links of a citation and a repository in the detail panel. A citation shows the number of its record, taken from its page, and who the record is about (`saga_calc::recordnumber`, `saga_calc::tool::duplicaterecords::subjects`).

use std::collections::{HashMap, HashSet};

use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::recordnumber::{self, Page};
use saga_calc::tool::duplicaterecords::{Subject, subjects};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::repotype::RepositoryType;
use saga_model::sagatype::SagaType;
use saga_model::src::Source;
use saga_model::urltype::UrlType;
use saga_usecases::labels::{people_names, record_number, record_title};

use crate::i18n::{gramps, tr};
use crate::records::list_view::{
    self, Column, Detail, DetailLine, DetailSection, ListModel, NewAction, RecordCard, RecordLink,
    Row, change_key, change_text, date_cells, field_text, private_text, tag_map, tag_names,
};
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

impl SourceList {
    /// The rows of the hierarchy, in depth-first order: each repository, its sources, each followed by its citations, then the group "No repository" and its sources. The cells of a source and a citation are those of `CitationTreeModel` (`fmap` and `fmap2`, `smap` and `smap2`), plus the count of citations; a repository has its name, ID, private, tags, change and count.
    pub fn hierarchy_rows(db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        // `add_row2`: each citation under its source; a citation whose source is missing has no place in the tree.
        let mut citations: HashMap<Handle, Vec<Row>> = HashMap::new();
        for citation in db.iter_citations().filter_map(Result::ok) {
            let (Some(handle), Some(source)) =
                (citation.handle.clone(), citation.source_handle.clone())
            else {
                continue;
            };
            let (date, date_key) = date_cells(citation.get_date_object());
            let page = recordnumber::split(&citation.page);
            let mut keys = vec![String::new(); 11];
            // The rows stay in the order of the pages, whatever is shown first.
            keys[0] = saga_calc::sagalocale::saga_locale().sort_key(&citation.page);
            keys[2] = date_key;
            keys[3] = citation.confidence.to_string();
            keys[6] = change_key(citation.change);
            let mut cells = vec![
                citation.page.clone(),
                citation.get_saga_id().cloned().unwrap_or_default(),
                date,
                confidence_text(citation.confidence),
                private_text(citation.private),
                tag_names(&tags, &citation.tag_list),
                change_text(citation.change),
            ];
            cells.resize(11, String::new());
            citations.entry(source.clone()).or_default().push(Row {
                label: page_label(&citation.page).or_else(|| record_label(&page)),
                note: record_title(&subjects(db, &handle)).unwrap_or_default(),
                cells,
                keys,
                flags: 1,
                handle,
                depth: 2,
                parent: Some(source),
                kind: Some(ObjKey::Citation),
                ..Row::default()
            });
        }
        // `add_row`: each source; Saga puts it under the repository of its first reference.
        let repositories: HashMap<Handle, Repository> = db
            .iter_repositories()
            .filter_map(Result::ok)
            .filter_map(|r| Some((r.handle.clone()?, r)))
            .collect();
        let mut sources: HashMap<Option<Handle>, Vec<(Row, Vec<Row>)>> = HashMap::new();
        for source in db.iter_sources().filter_map(Result::ok) {
            let Some(handle) = source.handle.clone() else {
                continue;
            };
            let repository = source
                .reporef_list
                .iter()
                .filter_map(|r| r.r#ref.clone())
                .find(|h| repositories.contains_key(h));
            let mut kids = citations.remove(&handle).unwrap_or_default();
            hint_same_view(&mut kids);
            let mut keys = vec![String::new(); 11];
            keys[6] = change_key(source.change);
            keys[10] = count_key(kids.len());
            let label = repository
                .as_ref()
                .and_then(|h| repositories.get(h))
                .and_then(|r| title_under(&source.title, &r.name));
            let row = Row {
                label,
                cells: vec![
                    source.title.clone(),
                    source.get_saga_id().cloned().unwrap_or_default(),
                    String::new(),
                    String::new(),
                    private_text(source.private),
                    tag_names(&tags, &source.tag_list),
                    change_text(source.change),
                    source.author.clone(),
                    source.abbrev.clone(),
                    source.pubinfo.clone(),
                    kids.len().to_string(),
                ],
                keys,
                flags: list_view::flags(&[kids.is_empty()]),
                handle: handle.clone(),
                depth: 1,
                parent: Some(
                    repository
                        .clone()
                        .unwrap_or_else(|| NO_REPOSITORY.to_owned()),
                ),
                has_children: !kids.is_empty(),
                kind: Some(ObjKey::Source),
                ..Row::default()
            };
            sources.entry(repository).or_default().push((row, kids));
        }
        let mut rows = Vec::new();
        let push = |rows: &mut Vec<Row>, mut top: Row, under: Vec<(Row, Vec<Row>)>| {
            let count: usize = under.iter().map(|(_, kids)| kids.len()).sum();
            top.cells[10] = count.to_string();
            top.keys[10] = count_key(count);
            top.has_children = !under.is_empty();
            rows.push(top);
            for (source, kids) in under {
                rows.push(source);
                rows.extend(kids);
            }
        };
        for (handle, repo) in &repositories {
            let mut keys = vec![String::new(); 11];
            keys[6] = change_key(repo.change);
            let mut top = top_row(
                handle.clone(),
                [
                    repo.name.clone(),
                    repo.get_saga_id().cloned().unwrap_or_default(),
                    String::new(),
                    String::new(),
                    private_text(repo.private),
                    tag_names(&tags, &repo.tag_list),
                    change_text(repo.change),
                ],
                keys,
            );
            top.kind = Some(ObjKey::Repository);
            let under = sources.remove(&Some(handle.clone())).unwrap_or_default();
            push(&mut rows, top, under);
        }
        if let Some(under) = sources.remove(&None) {
            let mut top = top_row(
                NO_REPOSITORY.to_owned(),
                [
                    tr("No repository"),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                    String::new(),
                ],
                vec![String::new(); 11],
            );
            top.group = true;
            push(&mut rows, top, under);
        }
        rows
    }

    /// The detail of the group "No repository": its sources, and the tool that can give them one.
    fn group_detail(db: &DbGeneric) -> Detail {
        let mut sources: Vec<Source> = db
            .iter_sources()
            .filter_map(Result::ok)
            .filter(|s| {
                !s.reporef_list.iter().any(|r| {
                    r.r#ref
                        .as_deref()
                        .is_some_and(|h| db.get_repository_from_handle(h).is_ok())
                })
            })
            .collect();
        sources
            .sort_by_cached_key(|s| saga_calc::sagalocale::saga_locale().sort_key(&title_text(s)));
        let lines = sources
            .iter()
            .take(list_view::DETAIL_LINES)
            .map(|s| DetailLine {
                links: Vec::new(),
                text: title_text(s),
                note: s.get_saga_id().cloned().unwrap_or_default(),
                target: s.handle.clone().map(|h| (ObjKey::Source, h)),
            })
            .collect();
        Detail {
            kind: tr("No repository"),
            title: tr("No repository"),
            subtitle: tr(
                "Sources whose repository is not recorded. Tools › Normalise sources from web links groups by archive those that hold web links.",
            ),
            sections: vec![DetailSection {
                title: gramps("Sources"),
                count: Some(sources.len()),
                lines,
            }],
            ..Detail::default()
        }
    }

    fn source_rows(db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let cited: HashSet<Handle> = db
            .iter_raw_data(ObjKey::Citation)
            .filter_map(Result::ok)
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
                        source.get_saga_id().cloned().unwrap_or_default(),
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
                    label: page_label(&citation.page),
                    cells: vec![
                        citation.page.clone(),
                        citation.get_saga_id().cloned().unwrap_or_default(),
                        date,
                        confidence_text(citation.confidence),
                        private_text(citation.private),
                        tag_names(&tags, &citation.tag_list),
                        change_text(citation.change),
                        src(&|s| s.title.clone()),
                        src(&|s| s.get_saga_id().cloned().unwrap_or_default()),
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
                        repo.get_saga_id().cloned().unwrap_or_default(),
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
                    c.get_saga_id().cloned().unwrap_or_default()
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
            record: None,
            map: None,
            kind: gramps("Source"),
            id: source.get_saga_id().cloned().unwrap_or_default(),
            title: title_text(&source),
            subtitle: source.author.clone(),
            fields,
            sections,
            links: Vec::new(),
            download: None,
            image: None,
        })
    }

    fn citation_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
        let citation = db.get_citation_from_handle(handle).ok()?;
        let source = citation
            .source_handle
            .as_deref()
            .and_then(|h| db.get_source_from_handle(h).ok());
        let page = recordnumber::split(&citation.page);
        let about = subjects(db, handle);
        let tags = [
            page.place.clone(),
            saga_date::datehandler::display(citation.get_date_object()),
            tr("Confidence: %s").replace("%s", &confidence_text(citation.confidence)),
        ];
        let mut cards: Vec<RecordLink> = about.iter().filter_map(subject_card).collect();
        if let Some(source) = &source
            && let Some(source_handle) = source.handle.clone()
        {
            let repository = source
                .reporef_list
                .iter()
                .find_map(|r| db.get_repository_from_handle(r.r#ref.as_deref()?).ok())
                .map(|r| r.name)
                .unwrap_or_default();
            let title = title_text(source);
            cards.push(RecordLink {
                icon: "source",
                title: title_under(&title, &repository).unwrap_or(title),
                note: repository,
                target: (ObjKey::Source, source_handle),
            });
        }
        let mut sections = Vec::new();
        sections.push(list_view::backlink_section(db, tr("Used by"), handle, None));
        let media: Vec<DetailLine> = citation
            .media_list
            .iter()
            .filter_map(|r| db.get_media_from_handle(r.r#ref.as_deref()?).ok())
            .map(|m| DetailLine {
                links: Vec::new(),
                text: if m.desc.is_empty() {
                    m.path.clone()
                } else {
                    m.desc.clone()
                },
                note: m.get_saga_id().cloned().unwrap_or_default(),
                target: m.handle.clone().map(|h| (ObjKey::Media, h)),
            })
            .collect();
        if !media.is_empty() {
            sections.push(DetailSection {
                title: gramps("Media"),
                count: Some(media.len()),
                lines: media,
            });
        }
        sections.extend(list_view::note_section(db, &citation.note_list));
        let links = crate::media::record_image::links(db, &citation);
        Some(Detail {
            record: Some(RecordCard {
                number: page.number.clone(),
                tags: tags.into_iter().filter(|t| !t.is_empty()).collect(),
                cards,
            }),
            map: None,
            download: crate::media::record_image::download_link(&links),
            image: crate::media::record_image::preview(db, &citation),
            links,
            kind: gramps("Citation"),
            id: citation.get_saga_id().cloned().unwrap_or_default(),
            title: record_title(&about)
                .or_else(|| record_label(&page))
                .or_else(|| (!page.place.is_empty()).then(|| page.place.clone()))
                .or_else(|| source.as_ref().map(title_text))
                .unwrap_or_default(),
            subtitle: String::new(),
            fields: Vec::new(),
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
        let mut links = Vec::new();
        for url in &repo.urls {
            if url.path.starts_with("http://") || url.path.starts_with("https://") {
                links.push(url.path.clone());
            } else {
                fields.push((url.r#type.to_string(), url.path.clone()));
            }
        }
        let mut sections = vec![list_view::backlink_section(
            db,
            gramps("Sources"),
            handle,
            Some(&["Source"]),
        )];
        sections.extend(list_view::note_section(db, &repo.note_list));
        Some(Detail {
            record: None,
            map: None,
            links,
            download: None,
            image: None,
            kind: gramps("Repository"),
            id: repo.get_saga_id().cloned().unwrap_or_default(),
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
