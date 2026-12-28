//! The list of sources: the rows of its four tabs.

use std::collections::{HashMap, HashSet};

use saga_calc::recordnumber;
use saga_calc::tool::duplicaterecords::subjects;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::src::Source;
use saga_model::urltype::UrlType;
use saga_usecases::labels::record_title;

use crate::i18n::tr;
use crate::records::list::model::Row;
use crate::records::list::texts::{
    change_key, change_text, date_cells, flags, private_text, tag_map, tag_names,
};
use crate::records::source_list::{
    NO_REPOSITORY, SourceList, confidence_text, count_key, hint_same_view, page_label,
    record_label, title_text, title_under, top_row, url_of,
};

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
                flags: flags(&[kids.is_empty()]),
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

    pub(super) fn source_rows(db: &DbGeneric) -> Vec<Row> {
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
                let flags = flags(&[!cited.contains(&handle)]);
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

    pub(super) fn citation_rows(db: &DbGeneric) -> Vec<Row> {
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

    pub(super) fn repository_rows(db: &DbGeneric) -> Vec<Row> {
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
}
