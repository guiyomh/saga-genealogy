//! The media list (D15): port of the columns, texts and sort keys of gramps/gui/views/treemodels/mediamodel.py (`MediaModel`), of the columns, default columns and actions of gramps/plugins/view/mediaview.py (`MediaView`), and of the fields of gramps/gui/filters/sidebar/_mediasidebarfilter.py (`MediaSidebarFilter.get_filter`). "+ Add files" is `saga_usecases::media::add_files`.
//!
//! Saga additions (`port/notes.md`, M7, batch 10): the thumbnail grid as the first tab (thumbnails from the cache of gramps/gen/utils/thumbnails.py, `crate::thumbnails`, made on a background thread when missing), the list as the second; the quick filters (images, other documents, not attached, file not found) and the detail panel (the people framed, what else uses it).

use std::path::Path;

use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::tool::recordimagebatch::is_archive;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::media::MediaPaths;

use crate::empty_state::EmptyState;
use crate::i18n::{gramps, tr};
use crate::list_view::{
    self, Column, Detail, DetailLine, DetailSection, ListModel, Row, ThumbJob, change_key,
    change_text, field_text, private_text, tag_map, tag_names,
};
use crate::remote_media;
use crate::thumbnails::{SIZE_NORMAL, Thumbnails};

/// The tabs: the thumbnail grid and the list.
pub const GRID: usize = 0;
pub const LIST: usize = 1;

/// The model of the media list.
pub struct MediaList {
    tab: usize,
    thumbs: Thumbnails,
    /// The media of the last load whose thumbnail is missing: handle, full path, MIME type.
    missing: Vec<(Handle, String, String)>,
    /// The counts of the last load: not attached, file not found.
    unattached: usize,
    not_found: usize,
    /// The media of the last load with an image on the web.
    web: usize,
    /// The media of records of the last load without the tag "Record".
    to_tag: usize,
}

impl MediaList {
    /// The media list, with thumbnails in this cache.
    pub fn new(thumbs: Thumbnails) -> Self {
        MediaList {
            tab: GRID,
            thumbs,
            missing: Vec::new(),
            unattached: 0,
            not_found: 0,
            web: 0,
            to_tag: 0,
        }
    }
}

/// The model of this list: the rail entry is enabled.
pub fn model() -> Option<Box<dyn ListModel>> {
    Some(Box::new(MediaList::new(Thumbnails::from_config())))
}

/// `MediaModel.column_mime`: the MIME type, or "Note" for none.
fn mime_text(media: &Media) -> String {
    if media.mime.is_empty() {
        gramps("Note")
    } else {
        media.mime.clone()
    }
}

impl ListModel for MediaList {
    fn title(&self) -> String {
        gramps("Media")
    }

    fn tabs(&self) -> Vec<String> {
        vec![tr("Thumbnails"), tr("List")]
    }

    fn tab(&self) -> usize {
        self.tab
    }

    fn set_tab(&mut self, tab: usize) {
        self.tab = tab.min(LIST);
    }

    fn key(&self) -> ObjKey {
        ObjKey::Media
    }

    fn grid(&self) -> bool {
        self.tab == GRID
    }

    /// `MediaView.COLUMNS` in the order of `columns.rank`, with `columns.visible` and `columns.size`.
    fn columns(&self) -> Vec<Column> {
        vec![
            Column::new(gramps("Title"), None),
            Column::new(gramps("ID"), Some(75.)),
            Column::new(gramps("Type"), Some(100.)),
            Column::new(gramps("Path"), Some(220.)),
            Column::new(gramps("Date"), Some(150.)),
            Column::hidden(gramps("Private"), Some(40.)),
            Column::hidden(gramps("Tags"), Some(100.)),
            Column::hidden(tr("Last Changed"), Some(150.)),
        ]
    }

    fn filters(&self) -> Vec<String> {
        vec![
            tr("All"),
            tr("Images"),
            tr("Other documents"),
            format!("{} · {}", tr("Not attached"), self.unattached),
            format!("{} · {}", tr("File not found"), self.not_found),
        ]
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let paths = MediaPaths::of(db);
        self.missing.clear();
        self.unattached = 0;
        self.not_found = 0;
        self.web = 0;
        self.to_tag = saga_usecases::record_image::untagged_records(db).len();
        let rows: Vec<Row> = db
            .iter_media()
            .filter_map(Result::ok)
            .filter_map(|media| {
                let handle = media.handle.clone()?;
                let full = paths.full_path(&media.path).ok();
                let url = media.path.starts_with("http://") || media.path.starts_with("https://");
                let found = url || full.as_deref().is_some_and(|f| Path::new(f).is_file());
                let attached = !db.find_backlink_handles(&handle, None).is_empty();
                // A URL of type "unknown" or `REMOTE_MIME` is shown as an image (`remote_media::wants_image`): the "Images" filter takes it too.
                let image = media.mime.starts_with("image")
                    || remote_media::wants_image(&media.path, &media.mime);
                self.unattached += usize::from(!attached);
                self.not_found += usize::from(!found);
                let mut thumb = None;
                if remote_media::wants_image(&media.path, &media.mime) {
                    self.web += 1;
                    // A Saga addition: the image of a URL, from its downloaded copy (`crate::remote_media`).
                    match remote_media::cached(&self.thumbs.thumb_dir, &media.path) {
                        Some(local) => {
                            let local = local.to_string_lossy().into_owned();
                            thumb = self.thumbs.cached(&local, None, SIZE_NORMAL);
                            if thumb.is_none() {
                                self.missing
                                    .push((handle.clone(), local, "image/".to_owned()));
                            }
                        }
                        // The archives are asked by "Download the web images" only, at its pace.
                        None if is_archive(&media.path) => {}
                        None if !remote_media::failed(&media.path) => self.missing.push((
                            handle.clone(),
                            media.path.clone(),
                            "image/".to_owned(),
                        )),
                        None => {}
                    }
                } else if let Some(full) = &full
                    && image
                    && found
                {
                    thumb = self.thumbs.cached(full, None, SIZE_NORMAL);
                    if thumb.is_none() {
                        self.missing
                            .push((handle.clone(), full.clone(), media.mime.clone()));
                    }
                }
                let date = media.get_date_object();
                Some(Row {
                    cells: vec![
                        media.desc.clone(),
                        media.get_saga_id().cloned().unwrap_or_default(),
                        mime_text(&media),
                        media.path.clone(),
                        saga_date::datehandler::display(date),
                        private_text(media.private),
                        tag_names(&tags, &media.tag_list),
                        change_text(media.change),
                    ],
                    keys: vec![
                        String::new(),
                        String::new(),
                        String::new(),
                        String::new(),
                        format!("{:09}", date.get_sort_value()),
                        String::new(),
                        String::new(),
                        change_key(media.change),
                    ],
                    flags: list_view::flags(&[image, !image, !attached, !found]),
                    thumb,
                    handle,
                    ..Row::default()
                })
            })
            .collect();
        rows
    }

    fn missing_thumbs(&mut self) -> Option<ThumbJob> {
        if self.missing.is_empty() {
            return None;
        }
        let missing = std::mem::take(&mut self.missing);
        let thumbs = self.thumbs.clone();
        Some(Box::new(move || {
            missing
                .into_iter()
                .filter_map(|(handle, full, mime)| {
                    let full = if remote_media::is_remote(&full) {
                        remote_media::fetch(&thumbs.thumb_dir, &full)
                            .ok()?
                            .to_string_lossy()
                            .into_owned()
                    } else {
                        full
                    };
                    let thumb = thumbs.get_thumbnail_path(&full, Some(&mime), None, SIZE_NORMAL);
                    thumb.file().map(|p| (handle, p.to_path_buf()))
                })
                .collect()
        }))
    }

    fn detail(&self, db: &DbGeneric, handle: &str) -> Option<Detail> {
        let media = db.get_media_from_handle(handle).ok()?;
        let paths = MediaPaths::of(db);
        let mut fields = vec![
            (gramps("Path"), media.path.clone()),
            (gramps("Type"), mime_text(&media)),
        ];
        let date = saga_date::datehandler::display(media.get_date_object());
        if !date.is_empty() {
            fields.push((gramps("Date"), date));
        }
        let found = paths
            .full_path(&media.path)
            .is_ok_and(|f| Path::new(&f).is_file());
        if !found && !media.path.starts_with("http") {
            fields.push((tr("File"), tr("File not found")));
        }
        let mut people = Vec::new();
        {
            let displayer = saga_calc::display_name::displayer();
            for (_, h) in db.find_backlink_handles(handle, Some(&["Person"])) {
                let Ok(person) = db.get_person_from_handle(&h) else {
                    continue;
                };
                for media_ref in &person.media_list {
                    if media_ref.r#ref.as_deref() == Some(handle) {
                        people.push(DetailLine {
                            links: Vec::new(),
                            text: displayer.display(&person).unwrap_or_default(),
                            note: if saga_usecases::media::valid_rectangle(
                                media_ref.get_rectangle(),
                            )
                            .is_some()
                            {
                                tr("region")
                            } else {
                                String::new()
                            },
                            target: Some((ObjKey::Person, h.clone())),
                        });
                    }
                }
            }
        }
        let mut sections = Vec::new();
        if !people.is_empty() {
            sections.push(DetailSection {
                title: tr("People"),
                count: Some(people.len()),
                lines: people,
            });
        }
        sections.push(list_view::backlink_section(
            db,
            tr("Used by"),
            handle,
            Some(&[
                "Family",
                "Event",
                "Place",
                "Source",
                "Citation",
                "Repository",
                "Note",
            ]),
        ));
        sections.extend(list_view::citation_section(db, &media.citation_list));
        sections.extend(list_view::note_section(db, &media.note_list));
        Some(Detail {
            record: None,
            map: None,
            links: Vec::new(),
            download: None,
            image: None,
            kind: gramps("Media"),
            id: media.get_saga_id().cloned().unwrap_or_default(),
            title: media.desc.clone(),
            subtitle: media.path.clone(),
            fields,
            sections,
        })
    }

    fn new_label(&self) -> Option<String> {
        Some(tr("+ Add files"))
    }

    fn web_images(&self) -> usize {
        self.web
    }

    fn records_to_tag(&self) -> usize {
        self.to_tag
    }

    fn adds_files(&self) -> bool {
        true
    }

    fn empty(&self) -> EmptyState {
        EmptyState {
            title: tr("No media yet"),
            text: tr("Photographs, scanned records and other files of the tree appear here."),
            action: Some(tr("+ Add files")),
            steps: Vec::new(),
        }
    }

    /// `MediaSidebarFilter`'s fields: ID, Title, Type, Path, Date, Note, Tag, Custom filter.
    fn rule_fields(&self) -> Vec<String> {
        vec![
            gramps("ID"),
            gramps("Title"),
            gramps("Type"),
            gramps("Path"),
            gramps("Date"),
            gramps("Note"),
            gramps("Tag"),
            tr("Custom filter"),
        ]
    }

    /// `MediaSidebarFilter.get_filter`: `RegExpIdOf`, `HasMedia([title, type, path, date])`, `HasNoteRegexp`, `HasTag`, `MatchesFilter`.
    fn rule_filter(&self, rules: &[(usize, String)]) -> Option<GenericFilter> {
        use saga_calc::filters::rules::media;
        if rules.is_empty() {
            return None;
        }
        let v = |f| field_text(rules, f);
        let mut filter = GenericFilter::new(Namespace::Media);
        if !v(0).is_empty() {
            filter.add_rule(media::REG_EXP_ID_OF.new_rule(vec![v(0)], false, false));
        }
        filter.add_rule(media::hasmedia::CLASS.new_rule(
            vec![v(1), v(2), v(3), v(4)],
            false,
            false,
        ));
        if !v(5).is_empty() {
            filter.add_rule(media::HAS_NOTE_REGEXP.new_rule(vec![v(5)], false, false));
        }
        if !v(6).is_empty() {
            filter.add_rule(media::HAS_TAG.new_rule(vec![v(6)], false, false));
        }
        if !v(7).is_empty() {
            filter.add_rule(media::MATCHES_FILTER.new_rule(vec![v(7)], false, false));
        }
        Some(filter)
    }
}
