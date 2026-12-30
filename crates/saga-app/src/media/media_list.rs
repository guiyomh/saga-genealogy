//! The media list (D15): port of the columns, texts and sort keys of gramps/gui/views/treemodels/mediamodel.py (`MediaModel`), of the columns, default columns and actions of gramps/plugins/view/mediaview.py (`MediaView`), and of the fields of gramps/gui/filters/sidebar/_mediasidebarfilter.py (`MediaSidebarFilter.get_filter`). "+ Add files" is `saga_usecases::media::add_files`.
//!
//! Saga additions (`port/notes.md`, M7, batch 10, and M9): the thumbnail grid as the first tab (thumbnails from the cache of gramps/gen/utils/thumbnails.py, `crate::media::thumbnails`, made on a background thread when missing), the list as the second; the names that say who and what a media is of (`saga_usecases::media_names`); the quick filters (photos, records, other documents, to fetch, not attached, file not found), the tags, the groups of the grid (surname, decade, date added) and the detail panel (the image, what can be done with it, its tags, who it illustrates).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use saga_calc::filters::{GenericFilter, Namespace};
use saga_calc::tool::recordimagebatch::is_archive;
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::datebase::DateBase;
use saga_model::media::Media;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::media::MediaPaths;
use saga_usecases::media_names::{self, Kind, MediaName, MediaNames};

use crate::i18n::{gramps, tr};
use crate::media::remote_media;
use crate::media::thumbnails::{SIZE_NORMAL, Thumbnails};
use crate::records::list::model::{
    Card, Column, Detail, Group, ListModel, MediaPanel, Row, TagChoice, ThumbJob,
};
use crate::records::list::texts::{
    change_key, change_text, citation_section, field_text, flags, note_section, private_text,
    tag_map, tag_names,
};
use crate::ui::colors::parse_color;
use crate::ui::empty_state::EmptyState;

/// The tabs: the thumbnail grid and the list.
pub const GRID: usize = 0;
pub const LIST: usize = 1;

/// The quick filters, after "All".
pub const PHOTOS: usize = 1;
pub const RECORDS: usize = 2;
pub const DOCUMENTS: usize = 3;
pub const TO_FETCH: usize = 4;
pub const NOT_ATTACHED: usize = 5;
pub const NOT_FOUND: usize = 6;
const FILTERS: usize = 7;

/// The orders of the grid.
pub const BY_SURNAME: usize = 0;
pub const BY_YEAR: usize = 1;
pub const BY_DATE_ADDED: usize = 2;

/// The model of the media list.
pub struct MediaList {
    tab: usize,
    thumbs: Thumbnails,
    /// The media of the last load whose thumbnail is missing: handle, full path, MIME type.
    missing: Vec<(Handle, String, String)>,
    /// How many media of the last load each quick filter keeps.
    counts: [usize; FILTERS],
    /// The tags of the tree, by name, with how many media have each, and how many have none.
    tags: Vec<TagChoice>,
    untagged: usize,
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
            counts: [0; FILTERS],
            tags: Vec::new(),
            untagged: 0,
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

/// The group of a media in each order of the grid; `now` in seconds, for the date added.
fn groups(name: &MediaName, added: i64, now: i64) -> Vec<Group> {
    let sort_key = |text: &str| saga_calc::sagalocale::saga_locale().sort_key(text);
    // The media of someone follow each other from the oldest to the newest.
    let year = name.year.unwrap_or(i64::MAX);
    let surname = if name.surname.is_empty() {
        Group {
            key: "1".to_owned(),
            within: String::new(),
            title: tr("Without a surname"),
        }
    } else {
        Group {
            key: format!("0{}", sort_key(&name.surname)),
            within: format!("{}\u{0}{year:020}", sort_key(&name.name)),
            title: name.surname.clone(),
        }
    };
    let decade = match name.year.map(|year| year.div_euclid(10) * 10) {
        Some(decade) => Group {
            key: format!("0{decade:05}"),
            within: format!("{year:020}"),
            title: tr("%(from)d to %(to)d")
                .replace("%(from)d", &decade.to_string())
                .replace("%(to)d", &(decade + 9).to_string()),
        },
        None => Group {
            key: "1".to_owned(),
            within: String::new(),
            title: tr("Undated"),
        },
    };
    let day = |time: i64| time.div_euclid(86_400);
    let (key, title) = match day(now) - day(added) {
        ..=0 => ("0", tr("Today")),
        1..=6 => ("1", tr("The last 7 days")),
        _ => ("2", tr("Older")),
    };
    let added = Group {
        key: key.to_owned(),
        // The newest first.
        within: format!("{:020}", i64::MAX - added.max(0)),
        title,
    };
    vec![surname, decade, added]
}

/// Whether a media has an image to show, here or on the web.
fn is_image(media: &Media) -> bool {
    media.mime.starts_with("image") || remote_media::wants_image(&media.path, &media.mime)
}

impl MediaList {
    /// The picture of a media that is an image: its file, or the copy of its address in the cache.
    fn picture(&self, paths: &MediaPaths, media: &Media) -> Option<PathBuf> {
        if !is_image(media) {
            return None;
        }
        if remote_media::is_remote(&media.path) {
            return remote_media::cached(&self.thumbs.thumb_dir, &media.path);
        }
        let file = PathBuf::from(paths.full_path(&media.path).ok()?);
        file.is_file().then_some(file)
    }

    /// Why a media has no picture, on its card.
    fn missing_text(media: &Media, found: bool) -> String {
        if remote_media::wants_image(&media.path, &media.mime) {
            return match remote_media::failure(&media.path) {
                Some(failure) if failure.refused => tr("Refused by the site"),
                Some(_) => tr("Not received"),
                None => tr("To download"),
            };
        }
        if !found {
            return tr("File not found");
        }
        match Path::new(&media.path).extension() {
            Some(extension) if !remote_media::is_remote(&media.path) => {
                extension.to_string_lossy().to_uppercase()
            }
            _ => mime_text(media),
        }
    }

    /// The same in the panel, with what to do about it.
    fn missing_panel(media: &Media, found: bool) -> (String, String) {
        let hint = if remote_media::wants_image(&media.path, &media.mime) {
            match remote_media::failure(&media.path) {
                Some(failure) if failure.refused => tr(
                    "The site did not give this image to Saga. Open the page in your browser and save the image, then click Edit and choose that file.",
                ),
                Some(failure) => failure.reason,
                None => tr("The tree has only its web address."),
            }
        } else if !found {
            tr("It was moved, renamed or deleted. Click Edit to choose the file again.")
        } else {
            String::new()
        };
        (Self::missing_text(media, found), hint)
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

    /// Those that say something is missing are there only while it is.
    fn filters(&self) -> Vec<String> {
        [
            tr("All"),
            tr("Photos"),
            tr("Records"),
            tr("Other documents"),
            tr("To fetch"),
            tr("Not attached"),
            tr("File not found"),
        ]
        .into_iter()
        .zip(self.counts)
        .enumerate()
        .map(|(filter, (label, count))| {
            if filter >= TO_FETCH && count == 0 {
                String::new()
            } else {
                format!("{label} · {count}")
            }
        })
        .collect()
    }

    fn tags(&self) -> &[TagChoice] {
        &self.tags
    }

    fn untagged(&self) -> usize {
        self.untagged
    }

    fn orders(&self) -> Vec<String> {
        if !self.grid() {
            return Vec::new();
        }
        vec![tr("Family name"), tr("Year"), tr("Date added")]
    }

    fn placeholder(&self) -> String {
        tr("Name, record, year…")
    }

    fn checkable(&self) -> bool {
        true
    }

    fn load(&mut self, db: &DbGeneric) -> Vec<Row> {
        let tags = tag_map(db);
        let paths = MediaPaths::of(db);
        let names = MediaNames::of(db);
        let now = saga_db::clock::time() as i64;
        self.missing.clear();
        self.counts = [0; FILTERS];
        self.untagged = 0;
        self.to_tag = saga_usecases::record_image::untagged_records(db).len();
        let mut tagged: HashMap<Handle, usize> = HashMap::new();
        let rows: Vec<Row> = db
            .iter_media()
            .filter_map(Result::ok)
            .filter_map(|media| {
                let handle = media.handle.clone()?;
                let full = paths.full_path(&media.path).ok();
                let there = full.as_deref().is_some_and(|f| Path::new(f).is_file());
                let found =
                    remote_media::is_remote(&media.path) || there || paths.coming(&media.path);
                let attached = !db.find_backlink_handles(&handle, None).is_empty();
                // A URL of type "unknown" or `REMOTE_MIME` is shown as an image (`remote_media::wants_image`).
                let web = remote_media::wants_image(&media.path, &media.mime);
                let mut thumb = None;
                // Its thumbnail is being made, or its file is on its way.
                let mut waiting = is_image(&media) && !web && found;
                if web {
                    // A Saga addition: the image of a URL, from its downloaded copy (`crate::media::remote_media`).
                    match remote_media::cached(&self.thumbs.thumb_dir, &media.path) {
                        Some(local) => {
                            let local = saga_model::path::text(&local);
                            thumb = self.thumbs.cached(&local, None, SIZE_NORMAL);
                            waiting = true;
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
                    && is_image(&media)
                    && there
                {
                    thumb = self.thumbs.cached(full, None, SIZE_NORMAL);
                    if thumb.is_none() {
                        self.missing
                            .push((handle.clone(), full.clone(), media.mime.clone()));
                    }
                }
                let name = names.name(&media);
                let kept = [
                    true,
                    name.kind == Kind::Photo,
                    name.kind == Kind::Record,
                    name.kind == Kind::Other,
                    web,
                    !attached,
                    !found,
                ];
                for (count, kept) in self.counts.iter_mut().zip(kept) {
                    *count += usize::from(kept);
                }
                self.untagged += usize::from(media.tag_list.is_empty());
                for tag in &media.tag_list {
                    *tagged.entry(tag.clone()).or_default() += 1;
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
                    label: Some(format!("{} · {}", name.name, name.note)),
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
                    flags: flags(&kept[1..]),
                    card: Some(Box::new(Card {
                        groups: groups(&name, media_names::added(&media), now),
                        name: name.name,
                        note: name.note,
                        missing: (thumb.is_none() && !waiting)
                            .then(|| Self::missing_text(&media, found)),
                        tags: media.tag_list.clone(),
                    })),
                    thumb,
                    handle,
                    ..Row::default()
                })
            })
            .collect();
        self.tags = db
            .iter_tags()
            .filter_map(Result::ok)
            .filter_map(|tag| {
                let handle = tag.handle.clone()?;
                Some(TagChoice {
                    count: tagged.get(&handle).copied().unwrap_or(0),
                    name: tag.name.clone(),
                    color: parse_color(tag.get_color()),
                    handle,
                })
            })
            .collect();
        self.tags.sort_by_key(|tag| tag.name.to_lowercase());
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
                        saga_model::path::text(&remote_media::fetch(&thumbs.thumb_dir, &full).ok()?)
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
        let name = MediaNames::of(db).name(&media);
        let url = remote_media::is_remote(&media.path);
        let web = remote_media::wants_image(&media.path, &media.mime);
        let picture = self.picture(&paths, &media);
        let file = paths.full_path(&media.path).ok().map(PathBuf::from);
        let file = file.filter(|file| !url && file.is_file());
        let mut fields = Vec::new();
        // The title, when the names do not say it.
        let title = media.desc.trim();
        if !title.is_empty()
            && title != media.path
            && !format!("{} {}", name.name, name.note).contains(title)
        {
            fields.push((gramps("Title"), title.to_owned()));
        }
        let date = saga_date::datehandler::display(media.get_date_object());
        if !date.is_empty() {
            fields.push((gramps("Date"), date));
        }
        let place = if url { tr("Address") } else { tr("File") };
        fields.push((place, media.path.clone()));
        let sections = [
            citation_section(db, &media.citation_list),
            note_section(db, &media.note_list),
        ];
        let panel = MediaPanel {
            missing: picture
                .is_none()
                .then(|| Self::missing_panel(&media, url || paths.found(&media.path))),
            picture,
            file,
            web: web.then(|| remote_media::failed(&media.path)),
            page: media_names::page(db, &media),
            tags: media.tag_list.clone(),
            uses: media_names::uses(db, handle),
            name: name.name.clone(),
            note: name.note.clone(),
        };
        Some(Detail {
            record: None,
            media: Some(panel),
            map: None,
            links: Vec::new(),
            download: None,
            image: None,
            kind: gramps("Media"),
            id: media.get_saga_id().cloned().unwrap_or_default(),
            title: name.name,
            subtitle: name.note,
            fields,
            sections: sections.into_iter().flatten().collect(),
        })
    }

    fn new_label(&self) -> Option<String> {
        Some(tr("+ Add files"))
    }

    fn web_images(&self) -> usize {
        self.counts[TO_FETCH]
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The groups of a media by surname, by decade and by date added, on the day `NOW`.
    #[test]
    fn a_media_has_a_group_in_each_order() {
        const DAY: i64 = 86_400;
        const NOW: i64 = 20_000 * DAY + 3_600;
        let name = |surname: &str, year| MediaName {
            name: format!("Louis {surname}"),
            surname: surname.to_owned(),
            year,
            ..MediaName::default()
        };
        let titles = |name: &MediaName, added| -> Vec<String> {
            let groups = groups(name, added, NOW).into_iter();
            groups.map(|g| g.title).collect()
        };
        assert_eq!(
            titles(&name("MOREAU", Some(1871)), NOW - 7_200),
            ["MOREAU", "1870 to 1879", "The last 7 days"]
        );
        assert_eq!(
            titles(&name("", None), NOW - 60),
            ["Without a surname", "Undated", "Today"]
        );
        let of = |surname, year, added, order: usize| {
            let group = groups(&name(surname, year), added, NOW).swap_remove(order);
            (group.key, group.within)
        };
        // The surnames in their order, those without one last; the newest first.
        assert!(of("ALBRAN", None, NOW, BY_SURNAME) < of("MOREAU", None, NOW, BY_SURNAME));
        assert!(of("ZOLA", None, NOW, BY_SURNAME) < of("", None, NOW, BY_SURNAME));
        assert!(of("A", Some(1799), NOW, BY_YEAR) < of("A", Some(1800), NOW, BY_YEAR));
        assert!(of("A", Some(1999), NOW, BY_YEAR) < of("A", None, NOW, BY_YEAR));
        assert!(of("A", None, NOW, BY_DATE_ADDED) < of("A", None, NOW - 60, BY_DATE_ADDED));
        assert_eq!(of("A", None, NOW - 7 * DAY, BY_DATE_ADDED).0, "2");
    }
}
