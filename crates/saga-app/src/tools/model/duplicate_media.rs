//! The groups of "Duplicate media": the images the tree has several times, and those that look alike, which the user has to look at.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use saga_calc::remotemedia::is_remote;
use saga_calc::tool::duplicaterecords::subjects;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::{MediaRef, Rect};
use saga_usecases::duplicate_media::{different, pair_of, same};
use saga_usecases::labels::record_title;
use saga_usecases::media::{MediaPaths, valid_rectangle};
use saga_usecases::transcription::records_on;

use crate::i18n::tr;
use crate::media::document::{make_thumbs, sheet_thumb, thumb};
use crate::media::thumbnails::{SIZE_NORMAL, SIZE_SHEET, Thumbnails};
use crate::records::lines::{MediaLine, is_image, media_line};
use crate::records::list::texts::object_line;

/// How sure it is that the media of a group are one image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupKind {
    /// Their files are identical.
    Same,
    /// They look alike, and their files differ: the user says.
    Alike,
}

/// A media object of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub line: MediaLine,
    pub saga_id: String,
    /// The records it shows, each with its citation: "Birth of Jean Martin", "page 3, record no. 6".
    pub records: Vec<(Handle, String, String)>,
    /// What else uses it, and that none of its records names.
    pub others: Vec<String>,
    /// The frames drawn on it.
    pub frames: Vec<Rect>,
}

impl Item {
    /// The name of its file, or its address.
    pub fn file(&self) -> &str {
        if is_remote(&self.line.path) {
            &self.line.path
        } else {
            saga_model::path::basename(&self.line.path)
        }
    }

    /// What it is used for, a line each.
    pub fn uses(&self) -> Vec<String> {
        let records = self.records.iter().map(|(_, title, page)| match page {
            page if page.is_empty() => title.clone(),
            page => format!("{title} · {page}"),
        });
        let uses: Vec<String> = records.chain(self.others.iter().cloned()).collect();
        if uses.is_empty() {
            vec![tr("Used by nothing")]
        } else {
            uses
        }
    }
}

/// Media that are one image, or may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub kind: GroupKind,
    pub items: Vec<Item>,
    /// The one that stays.
    pub kept: usize,
    pub ticked: bool,
}

impl Group {
    /// The title of the one that stays, or its file.
    pub fn title(&self) -> String {
        let kept = &self.items[self.kept];
        let mut titles = std::iter::once(kept).chain(&self.items);
        titles
            .find(|item| !item.line.title.trim().is_empty())
            .map_or_else(|| kept.file().to_owned(), |item| item.line.title.clone())
    }

    /// Whether the titles differ: only that of the one kept stays.
    pub fn titles_differ(&self) -> bool {
        let first = &self.items[0].line.title;
        self.items.iter().any(|item| item.line.title != *first)
    }

    /// The media, the one that stays first.
    pub fn list(&self) -> Vec<Handle> {
        let kept = &self.items[self.kept].line.handle;
        let others = self.items.iter().map(|item| &item.line.handle);
        std::iter::once(kept)
            .chain(others.filter(|h| *h != kept))
            .cloned()
            .collect()
    }

    /// What the one that stays will be used for: its records, which stay apart, and the rest.
    pub fn after(&self) -> String {
        let id = &self.items[self.kept].saga_id;
        let mut seen = HashSet::new();
        let records: Vec<&str> = self
            .items
            .iter()
            .flat_map(|item| &item.records)
            .filter(|(handle, ..)| seen.insert(handle))
            .map(|(_, title, _)| title.as_str())
            .collect();
        let mut others: Vec<&str> = Vec::new();
        for other in self.items.iter().flat_map(|item| &item.others) {
            if !others.contains(&other.as_str()) {
                others.push(other);
            }
        }
        let mut texts = match records.as_slice() {
            [] => Vec::new(),
            [one] => vec![
                tr("%(id)s shows this record: %(record)s.")
                    .replace("%(id)s", id)
                    .replace("%(record)s", one),
            ],
            all => vec![
                tr("%(id)s shows %(count)d records, which stay apart, each with its page, its number, its frame and its transcription: %(records)s.")
                    .replace("%(id)s", id)
                    .replace("%(count)d", &all.len().to_string())
                    .replace("%(records)s", &all.join(" ; ")),
            ],
        };
        if !others.is_empty() {
            let text = if texts.is_empty() {
                tr("%(id)s is used by: %(others)s.").replace("%(id)s", id)
            } else {
                tr("Also used by: %(others)s.")
            };
            texts.push(text.replace("%(others)s", &others.join(" ; ")));
        }
        if texts.is_empty() {
            texts.push(tr("%(id)s stays alone.").replace("%(id)s", id));
        }
        texts.join(" ")
    }
}

/// What is read of the files, away from the window.
#[derive(Debug, Clone, Default)]
pub struct Looked {
    pub thumbs: HashMap<Handle, PathBuf>,
    /// The width and the height in pixels, (0, 0) for what is not an image, and the length of the file.
    pub sizes: HashMap<Handle, (u32, u32, u64)>,
    /// The images that look alike.
    pub alike: Vec<Vec<Handle>>,
}

/// A group put together, as the result shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    pub media: Handle,
    pub title: String,
    pub after: String,
}

/// What the last run did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Done {
    pub groups: Vec<Merged>,
    /// How many media went.
    pub count: usize,
    /// The copy of the tree made before.
    pub copy: PathBuf,
}

/// The groups found.
#[derive(Clone)]
pub struct DuplicateMediaModel {
    pub groups: Vec<Group>,
    /// The kind shown.
    pub kind: GroupKind,
    pub looked: Looked,
    /// The images are being compared.
    pub looking: bool,
    /// The group shown large.
    pub compared: Option<usize>,
    pub paths: MediaPaths,
    /// One image of each content.
    pub images: Vec<MediaLine>,
    different: HashSet<(Handle, Handle)>,
}

impl DuplicateMediaModel {
    /// The media whose files are identical, ticked; the others are to be compared with [`look`].
    pub fn new(db: &DbGeneric) -> Self {
        let same = same(db);
        let twins: HashSet<&Handle> = same.iter().flat_map(|group| &group[1..]).collect();
        let images = db
            .iter_media()
            .filter_map(Result::ok)
            .filter_map(|media| media.handle)
            .filter(|handle| !twins.contains(handle))
            .filter_map(|handle| line(db, &handle))
            .filter(|line| is_image(line) && !is_remote(&line.path))
            .collect();
        let groups = same
            .iter()
            .filter_map(|group| group_of(db, GroupKind::Same, group))
            .collect();
        DuplicateMediaModel {
            groups,
            kind: GroupKind::Same,
            looked: Looked::default(),
            looking: true,
            compared: None,
            paths: MediaPaths::of(db),
            images,
            different: different(db),
        }
    }

    /// The lines whose files [`look`] reads.
    pub fn lines(&self) -> Vec<MediaLine> {
        let shown = self.groups.iter().flat_map(|g| &g.items);
        let mut lines: Vec<MediaLine> = shown
            .map(|item| item.line.clone())
            .filter(|line| !is_remote(&line.path))
            .collect();
        let more = self.images.iter();
        let more: Vec<_> = more.filter(|l| !lines.contains(l)).cloned().collect();
        lines.extend(more);
        lines
    }

    /// The files were read: the images that look alike come, not ticked; the largest is the one proposed to stay.
    pub fn show(&mut self, db: &DbGeneric, looked: Looked) {
        self.looking = false;
        for handles in &looked.alike {
            for mut handles in apart(handles, &self.different) {
                let pixels =
                    |h: &Handle| looked.sizes.get(h).map_or(0, |s| s.0 as u64 * s.1 as u64);
                handles.sort_by_key(|h| std::cmp::Reverse(pixels(h)));
                self.groups.extend(group_of(db, GroupKind::Alike, &handles));
            }
        }
        self.looked = looked;
        if self.count(GroupKind::Same) == 0 && self.count(GroupKind::Alike) > 0 {
            self.kind = GroupKind::Alike;
        }
    }

    pub fn count(&self, kind: GroupKind) -> usize {
        self.groups.iter().filter(|g| g.kind == kind).count()
    }

    /// The groups ticked: the media of each, the one that stays first.
    pub fn lists(&self) -> Vec<Vec<Handle>> {
        let ticked = self.groups.iter().filter(|g| g.ticked);
        ticked.map(Group::list).collect()
    }

    /// The groups ticked, as the result shows them.
    pub fn merged(&self) -> Vec<Merged> {
        let ticked = self.groups.iter().filter(|g| g.ticked);
        ticked
            .map(|group| Merged {
                media: group.items[group.kept].line.handle.clone(),
                title: group.title(),
                after: group.after(),
            })
            .collect()
    }

    /// Take a group off the list: its media are different images.
    pub fn take_off(&mut self, group: usize) -> Vec<Handle> {
        self.compared = None;
        if group >= self.groups.len() {
            return Vec::new();
        }
        self.groups.remove(group).list()
    }

    /// "2400 × 1680 · 1.8 MB".
    pub fn size_text(&self, media: &str) -> String {
        let Some((width, height, bytes)) = self.looked.sizes.get(media) else {
            return String::new();
        };
        let mut texts = Vec::new();
        if *width > 0 {
            texts.push(format!("{width} × {height}"));
        }
        let kilo = *bytes as f64 / 1000.;
        texts.push(if kilo < 1000. {
            tr("%s KB").replace("%s", &format!("{:.0}", kilo.max(1.)))
        } else {
            tr("%s MB").replace("%s", &format!("{:.1}", kilo / 1000.))
        });
        texts.join(" · ")
    }

    /// The whole file of an image, when it is here.
    pub fn picture(&self, item: &Item) -> Option<PathBuf> {
        if is_remote(&item.line.path) {
            return self.looked.thumbs.get(&item.line.handle).cloned();
        }
        let full = PathBuf::from(self.paths.full_path(&item.line.path).ok()?);
        (is_image(&item.line) && full.is_file()).then_some(full)
    }
}

fn line(db: &DbGeneric, media: &str) -> Option<MediaLine> {
    let mut media_ref = MediaRef::new();
    media_ref.r#ref = Some(media.to_owned());
    media_line(db, &media_ref)
}

fn group_of(db: &DbGeneric, kind: GroupKind, media: &[Handle]) -> Option<Group> {
    let items: Vec<Item> = media.iter().filter_map(|h| item(db, h)).collect();
    (items.len() > 1).then_some(Group {
        kind,
        items,
        kept: 0,
        ticked: kind == GroupKind::Same,
    })
}

fn item(db: &DbGeneric, media: &str) -> Option<Item> {
    let line = line(db, media)?;
    let saga_id = db.get_media_from_handle(media).ok()?.saga_id;
    let mut frames: Vec<Rect> = Vec::new();
    let mut frame = |list: &[MediaRef]| {
        let own = list.iter().filter(|r| r.r#ref.as_deref() == Some(media));
        for rect in own.filter_map(|r| valid_rectangle(r.get_rectangle())) {
            if !frames.contains(&rect) {
                frames.push(rect);
            }
        }
    };
    let cited = records_on(db, media);
    // The people and the events its records name.
    let mut named: HashSet<Handle> = cited.iter().cloned().collect();
    let mut records = Vec::new();
    for citation in cited {
        let subjects = subjects(db, &citation);
        named.extend(subjects.iter().map(|s| s.handle.clone()));
        named.extend(subjects.iter().flat_map(|s| &s.people).map(|p| p.0.clone()));
        let title = record_title(&subjects).unwrap_or_else(|| tr("Record"));
        let read = db.get_citation_from_handle(&citation).ok();
        if let Some(read) = &read {
            frame(read.get_media_list());
        }
        records.push((citation, title, read.map(|c| c.page).unwrap_or_default()));
    }
    let mut links = db.find_backlink_handles(media, None);
    links.sort();
    links.dedup();
    let mut others = Vec::new();
    for (class, handle) in links {
        if class == "Person"
            && let Ok(person) = db.get_person_from_handle(&handle)
        {
            frame(person.get_media_list());
        }
        // A couple named by the record of their union.
        let couple = class == "Family"
            && db.get_family_from_handle(&handle).is_ok_and(|f| {
                let mut spouses = [f.father_handle, f.mother_handle].into_iter().flatten();
                spouses.all(|spouse| named.contains(&spouse))
            });
        if !named.contains(&handle) && !couple {
            others.push(object_line(db, &class, &handle).text);
        }
    }
    Some(Item {
        line,
        saga_id: saga_id.unwrap_or_default(),
        records,
        others,
        frames,
    })
}

/// The images of a group that the user did not say different: one group, or several.
fn apart(media: &[Handle], different: &HashSet<(Handle, Handle)>) -> Vec<Vec<Handle>> {
    let mut groups: Vec<Vec<Handle>> = Vec::new();
    for one in media {
        let fits = |g: &&mut Vec<Handle>| !g.iter().any(|o| different.contains(&pair_of(one, o)));
        match groups.iter_mut().find(fits) {
            Some(group) => group.push(one.clone()),
            None => groups.push(vec![one.clone()]),
        }
    }
    groups.retain(|group| group.len() > 1);
    groups
}

// ---- The images compared --------------------------------------------------

/// The width of the picture two images are compared by, and its height.
const GRID: (u32, u32) = (17, 16);
/// How many of the 256 steps of brightness may differ between two copies of an image. Two pages of one register differ by more than 30, a copy in another size by less than 10.
const STEPS: u32 = 14;
/// How far the brightness of the points may be apart, on average, out of 255.
const BRIGHTNESS: u32 = 12;
/// How far their shapes may be apart, in percent: a cropped image is another one, on which the frames would be shifted.
const SHAPE: f64 = 2.;

/// An image in small: its points in grey, and for each whether the next one on its row is brighter.
struct Print {
    media: Handle,
    points: Vec<u8>,
    steps: Vec<bool>,
    shape: f64,
}

fn print(media: &str, thumb: &Path, size: (u32, u32)) -> Option<Print> {
    let small = image::open(thumb).ok()?.to_luma8();
    let small = image::imageops::resize(&small, GRID.0, GRID.1, FilterType::Triangle);
    let points = small.into_raw();
    let rows = points.chunks(GRID.0 as usize);
    let steps = rows
        .flat_map(|row| row.windows(2).map(|two| two[0] < two[1]))
        .collect();
    (size.1 > 0).then(|| Print {
        media: media.to_owned(),
        points,
        steps,
        shape: size.0 as f64 / size.1 as f64,
    })
}

fn look_alike(one: &Print, other: &Print) -> bool {
    let steps = one.steps.iter().zip(&other.steps);
    let points = one.points.iter().zip(&other.points);
    let apart: u32 = points.map(|(a, b)| a.abs_diff(*b) as u32).sum();
    (one.shape / other.shape - 1.).abs() * 100. <= SHAPE
        && steps.filter(|(a, b)| a != b).count() as u32 <= STEPS
        && apart <= BRIGHTNESS * GRID.0 * GRID.1
}

/// The pictures of the groups at the size of a person sheet's, sharp enough to compare, and the normal thumbnails, which [`print`] reads.
fn sharp_thumbs(
    paths: &MediaPaths,
    thumbs: &Thumbnails,
    lines: &[MediaLine],
) -> HashMap<Handle, PathBuf> {
    make_thumbs(paths, thumbs, lines, SIZE_NORMAL);
    make_thumbs(paths, thumbs, lines, SIZE_SHEET);
    let made = lines.iter();
    made.filter_map(|line| Some((line.handle.clone(), sheet_thumb(paths, thumbs, line)?)))
        .collect()
}

/// Read the files: the thumbnails, the sizes, and which images look alike among `images`; for a background thread.
pub fn look(
    paths: &MediaPaths,
    thumbs: &Thumbnails,
    lines: &[MediaLine],
    images: &[MediaLine],
) -> Looked {
    let mut looked = Looked {
        thumbs: sharp_thumbs(paths, thumbs, lines),
        ..Looked::default()
    };
    for line in lines {
        let Ok(full) = paths.full_path(&line.path) else {
            continue;
        };
        if let Ok(data) = std::fs::metadata(&full) {
            let (width, height) = if is_image(line) {
                image::image_dimensions(&full).unwrap_or_default()
            } else {
                (0, 0)
            };
            let size = (width, height, data.len());
            looked.sizes.insert(line.handle.clone(), size);
        }
    }
    let mut groups: Vec<Vec<Print>> = Vec::new();
    for line in images {
        let Some(print) = thumb(paths, thumbs, line).and_then(|thumb| {
            let size = looked.sizes.get(&line.handle)?;
            print(&line.handle, &thumb, (size.0, size.1))
        }) else {
            continue;
        };
        let alike = |g: &&mut Vec<Print>| g.iter().all(|other| look_alike(&print, other));
        match groups.iter_mut().find(alike) {
            Some(group) => group.push(print),
            None => groups.push(vec![print]),
        }
    }
    looked.alike = groups
        .into_iter()
        .filter(|group| group.len() > 1)
        .map(|group| group.into_iter().map(|print| print.media).collect())
        .collect();
    looked
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, title: &str, records: &[(&str, &str)], others: &[&str]) -> Item {
        let own = |(h, t): &(&str, &str)| ((*h).to_owned(), (*t).to_owned(), String::new());
        Item {
            line: MediaLine {
                handle: id.to_lowercase(),
                title: title.to_owned(),
                path: format!("Records/{id}.jpg"),
                mime: "image/jpeg".to_owned(),
                rect: None,
            },
            saga_id: id.to_owned(),
            records: records.iter().map(own).collect(),
            others: others.iter().map(|o| (*o).to_owned()).collect(),
            frames: Vec::new(),
        }
    }

    /// The records are counted by their citations: two of one view stay two, one on both images is one.
    #[test]
    fn the_records_stay_apart() {
        crate::i18n::init_language("en_US");
        let birth = ("c1", "Birth of Louis Moreau");
        let marriage = ("c2", "Marriage of Rosalie Carpentier");
        let mut group = Group {
            kind: GroupKind::Same,
            items: vec![
                item("O1", "", &[birth], &["Family portrait"]),
                item("O2", "Page 3", &[birth, marriage], &[]),
            ],
            kept: 1,
            ticked: true,
        };
        assert_eq!(group.title(), "Page 3");
        assert_eq!(group.list(), ["o2", "o1"]);
        assert_eq!(
            group.after(),
            "O2 shows 2 records, which stay apart, each with its page, its number, its frame and its transcription: Birth of Louis Moreau ; Marriage of Rosalie Carpentier. Also used by: Family portrait."
        );
        group.kept = 0;
        group.items[1].records.pop();
        assert_eq!(
            group.after(),
            "O1 shows this record: Birth of Louis Moreau. Also used by: Family portrait."
        );
        // The title of the other, when the one kept has none.
        assert_eq!(group.title(), "Page 3");
    }

    #[test]
    fn what_the_user_said_different_is_not_grouped() {
        let all = ["a", "b", "c"].map(str::to_owned);
        let pairs = |pairs: &[(&str, &str)]| pairs.iter().map(|(a, b)| pair_of(a, b)).collect();
        assert_eq!(apart(&all, &pairs(&[])), [all.to_vec()]);
        assert_eq!(apart(&all, &pairs(&[("b", "a")])), [["a", "c"]]);
        assert!(apart(&all[..2], &pairs(&[("a", "b")])).is_empty());
    }
}
