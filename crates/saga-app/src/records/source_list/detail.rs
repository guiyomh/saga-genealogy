//! The list of sources: the panel of the row chosen.

use saga_calc::recordnumber;
use saga_calc::tool::duplicaterecords::subjects;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::src::Source;
use saga_usecases::labels::record_title;

use crate::i18n::{gramps, tr};
use crate::records::list::model::{
    DETAIL_LINES, Detail, DetailLine, DetailSection, RecordCard, RecordLink,
};
use crate::records::list::texts::{backlink_section, note_section};
use crate::records::source_list::{
    SourceList, confidence_text, record_label, subject_card, title_text, title_under,
};

impl SourceList {
    /// The detail of the group "No repository": its sources, and the tool that can give them one.
    pub(super) fn group_detail(db: &DbGeneric) -> Detail {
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
            .take(DETAIL_LINES)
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

    pub(super) fn source_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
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
            .take(DETAIL_LINES)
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
        sections.extend(note_section(db, &source.note_list));
        Some(Detail {
            record: None,
            media: None,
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

    pub(super) fn citation_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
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
        sections.push(backlink_section(db, tr("Used by"), handle, None));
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
        sections.extend(note_section(db, &citation.note_list));
        let links = crate::media::record_image::links(db, &citation);
        Some(Detail {
            media: None,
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

    pub(super) fn repository_detail(db: &DbGeneric, handle: &str) -> Option<Detail> {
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
        let mut sections = vec![backlink_section(
            db,
            gramps("Sources"),
            handle,
            Some(&["Source"]),
        )];
        sections.extend(note_section(db, &repo.note_list));
        Some(Detail {
            record: None,
            media: None,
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
