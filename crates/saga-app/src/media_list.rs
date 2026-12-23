//! The media list (D15): port of the columns, texts and sort keys of gramps/gui/views/treemodels/mediamodel.py (`MediaModel`), of the columns, default columns and actions of gramps/plugins/view/mediaview.py (`MediaView`), and of the fields of gramps/gui/filters/sidebar/_mediasidebarfilter.py (`MediaSidebarFilter.get_filter`). "+ Add files" makes one media object per file as `MediaView.drag_data_received` does for dropped files (and `AddMedia.save` of gramps/gui/editors/addmedia.py for one): the MIME type from the name, the checksum, the path relative to the media base path when that directory exists, the title from the file name without its extension; all the files in one transaction.
//!
//! Saga additions (`port/notes.md`, M7, batch 10): the thumbnail grid as the first tab (thumbnails from the cache of gramps/gen/utils/thumbnails.py, `crate::thumbnails`, made on a background thread when missing), the list as the second; the quick filters (images, other documents, not attached, file not found) and the detail panel (the people framed, what else uses it).

use std::path::{Path, PathBuf};

use saga_calc::filters::{GenericFilter, Namespace};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::primaryobj::BasicPrimaryObject;

use crate::document::MediaPaths;
use crate::edit::Saved;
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

/// `is_valid_type` of gramps/gen/mime: not a directory or a special file.
pub fn is_valid_type(mime: &str) -> bool {
    let base = mime.split('/').next().unwrap_or_default();
    !matches!(base, "x-directory" | "x-special")
}

/// A media object for a file, as `MediaView.drag_data_received` makes it: checksum, path relative to the media base path when that directory exists, MIME type, and the file name without its extension as title. `None` for a type Gramps does not take.
pub fn media_for_file(paths: &MediaPaths, file: &Path) -> Option<Media> {
    let name = file.to_string_lossy().into_owned();
    let mime = saga_xml::mime::get_type(&name);
    if !is_valid_type(&mime) {
        return None;
    }
    let mut media = Media::new();
    media.checksum = saga_db::file::create_checksum(&name);
    let mut path = name.clone();
    if let Ok(base) = saga_db::file::expand_media_path(
        paths.mediapath.as_deref(),
        paths.save_path.as_deref(),
        &paths.env,
    ) && Path::new(&base).exists()
    {
        path = saga_db::file::relative_path(&name, &base);
    }
    let basename = path.rsplit('/').next().unwrap_or(&path).to_owned();
    // `os.path.splitext`: the extension starts at the last dot that is not the first character.
    let root = match basename.rfind('.') {
        Some(i) if i > 0 => basename[..i].to_owned(),
        _ => basename.clone(),
    };
    media.path = path;
    media.mime = mime;
    media.desc = root;
    Some(media)
}

/// "+ Add files": one media object per file, all in one transaction; "Add Media Object (title)" for one file. Files of a type Gramps does not take are skipped.
pub fn add_files(db: &mut DbGeneric, files: &[PathBuf]) -> Saved {
    let paths = MediaPaths::of(db);
    let mut media: Vec<Media> = files
        .iter()
        .filter_map(|f| media_for_file(&paths, f))
        .collect();
    if media.is_empty() {
        return Ok(None);
    }
    let msg = if media.len() == 1 {
        tr("Add Media Object (%s)").replace("%s", &media[0].desc)
    } else {
        tr("Add %d media objects").replace("%d", &media.len().to_string())
    };
    let mut trans = db.transaction_begin(&msg, false);
    for m in &mut media {
        db.add_media(m, &mut trans, true)?;
    }
    db.transaction_commit(&mut trans)?;
    Ok(Some(msg))
}

/// Add files to a person's gallery: one media object per file, as `AddMedia` makes it, and a reference to each on the person (the person editor's gallery tab, `GalleryTab.add_button_clicked` of gramps/gui/editors/displaytabs/gallerytab.py), all in one transaction, "Add Media Object (title)" for one file.
pub fn add_person_files(db: &mut DbGeneric, person: &str, files: &[PathBuf]) -> Saved {
    use saga_model::mediabase::MediaBase;
    let paths = MediaPaths::of(db);
    let mut media: Vec<Media> = files
        .iter()
        .filter_map(|f| media_for_file(&paths, f))
        .collect();
    if media.is_empty() {
        return Ok(None);
    }
    let Ok(mut owner) = db.get_person_from_handle(person) else {
        return Ok(None);
    };
    let msg = if media.len() == 1 {
        tr("Add Media Object (%s)").replace("%s", &media[0].desc)
    } else {
        tr("Add %d media objects").replace("%d", &media.len().to_string())
    };
    let mut trans = db.transaction_begin(&msg, false);
    for m in &mut media {
        db.add_media(m, &mut trans, true)?;
        let mut media_ref = saga_model::mediaref::MediaRef::new();
        media_ref.r#ref = m.handle.clone();
        owner.add_media_reference(media_ref);
    }
    db.commit_person(&mut owner, &mut trans, None);
    db.transaction_commit(&mut trans)?;
    Ok(Some(msg))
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
                        media.get_gramps_id().cloned().unwrap_or_default(),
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
                            note: if crate::selection::valid_rectangle(media_ref.get_rectangle())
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
            map: None,
            links: Vec::new(),
            download: None,
            image: None,
            kind: gramps("Media"),
            id: media.get_gramps_id().cloned().unwrap_or_default(),
            title: media.desc.clone(),
            subtitle: media.path.clone(),
            fields,
            sections,
        })
    }

    fn new_label(&self) -> Option<String> {
        Some(tr("+ Add files"))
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
