//! "Duplicate media": the images, and the other files, that the tree has several times, put together in one media object. A Saga addition (`port/notes.md`, M9), over the port of Gramps' merge of two media.
//!
//! The media is the image, and the citation is the record: only the images are put together. Each record keeps its citation, with its page, its number, its frame and its transcription, even when two records are on one view.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use saga_calc::merge::MergeError;
use saga_calc::merge::mergemediaquery::MergeMediaQuery;
use saga_calc::remotemedia::is_remote;
use saga_db::generic::{DbError, DbGeneric, DbObject};
use saga_db::txn::DbTxn;
use saga_model::baseobj::Handle;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::path;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::sagatype::SagaType;
use saga_model::secondaryobj::SecondaryObject;
use saga_model::src::Source;
use serde_json::Value;

use crate::edit::{SaveError, gid};
use crate::i18n::tr;
use crate::media::{MediaPaths, valid_rectangle};
use crate::tidy_media_files;
use crate::tidy_transcriptions::{move_texts, notes_of};
use crate::transcription::records_on;

/// The metadata of the tree that lists the pairs of images that look alike and that the user says are different.
const DIFFERENT_KEY: &str = "saga_different_media";

/// What makes two media the same: the content of their files, or their address on the web.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Content {
    File(String),
    Address(String),
}

/// The media with the same content, whatever the names of their files: each group in the order of the IDs, the groups in that of their first.
///
/// The files are read, since a checksum of the tree can be empty after an import, or that of a file changed since; only those of the same length as another are. A file that is not on this computer counts by its checksum.
pub fn same(db: &DbGeneric) -> Vec<Vec<Handle>> {
    let paths = MediaPaths::of(db);
    let mut found: Vec<(Media, PathBuf, u64)> = Vec::new();
    let mut contents: Vec<(Content, Media)> = Vec::new();
    let mut absent: HashSet<String> = HashSet::new();
    for media in db.iter_media().filter_map(Result::ok) {
        if is_remote(&media.path) {
            contents.push((Content::Address(media.path.clone()), media));
            continue;
        }
        let full = paths.full_path(&media.path).ok().map(PathBuf::from);
        let length = full.as_deref().and_then(|full| {
            let data = std::fs::metadata(full).ok()?;
            data.is_file().then_some(data.len())
        });
        match (full, length) {
            // Two empty files are not the same image.
            (Some(_), Some(0)) => {}
            (Some(full), Some(length)) => found.push((media, full, length)),
            _ if media.checksum.is_empty() => {}
            _ => {
                absent.insert(media.checksum.clone());
                contents.push((Content::File(media.checksum.clone()), media));
            }
        }
    }
    let mut lengths: HashMap<u64, usize> = HashMap::new();
    for (_, _, length) in &found {
        *lengths.entry(*length).or_default() += 1;
    }
    for (media, full, length) in found {
        if lengths[&length] > 1 || absent.contains(&media.checksum) {
            let checksum = saga_db::file::create_checksum(&path::text(&full));
            if !checksum.is_empty() {
                contents.push((Content::File(checksum), media));
            }
        }
    }
    let mut groups: BTreeMap<Content, Vec<(String, Handle)>> = BTreeMap::new();
    for (content, media) in contents {
        let id = gid(&media);
        let group = groups.entry(content).or_default();
        group.extend(media.handle.map(|handle| (id, handle)));
    }
    let mut groups: Vec<_> = groups.into_values().filter(|g| g.len() > 1).collect();
    for group in &mut groups {
        group.sort();
    }
    groups.sort();
    let handles = |group: Vec<(String, Handle)>| group.into_iter().map(|(_, h)| h).collect();
    groups.into_iter().map(handles).collect()
}

/// The pairs of images the user says are different, each in the order of their handles.
pub fn different(db: &DbGeneric) -> HashSet<(Handle, Handle)> {
    let pairs = db.get_metadata(DIFFERENT_KEY, Value::Null);
    let pairs = pairs.as_array().into_iter().flatten();
    pairs
        .filter_map(|pair| Some(pair_of(pair.get(0)?.as_str()?, pair.get(1)?.as_str()?)))
        .collect()
}

/// Two media as [`different`] has them.
pub fn pair_of(one: &str, other: &str) -> (Handle, Handle) {
    let (one, other) = if one <= other {
        (one, other)
    } else {
        (other, one)
    };
    (one.to_owned(), other.to_owned())
}

/// These images look alike and are different: they are not proposed again.
pub fn set_different(db: &mut DbGeneric, media: &[Handle]) {
    let mut pairs: Vec<_> = different(db).into_iter().collect();
    for (i, one) in media.iter().enumerate() {
        for other in &media[i + 1..] {
            let pair = pair_of(one, other);
            if !pairs.contains(&pair) {
                pairs.push(pair);
            }
        }
    }
    pairs.sort();
    let pairs = pairs.into_iter().map(|(a, b)| Value::from(vec![a, b]));
    db.set_metadata(DIFFERENT_KEY, pairs.collect());
}

/// Put each list of media together in its first one, all in one transaction: its name, and how many media went. `None` when nothing was to do.
///
/// Everything that referred to the others refers to the one kept, which gets their notes, attributes, citations and tags, and the title and the date it lacks. No file is touched; those of the media that went, when Saga wrote them, can be put aside with "Tidy the files".
pub fn merge(
    db: &mut DbGeneric,
    lists: &[Vec<Handle>],
) -> Result<Option<(String, usize)>, SaveError> {
    let paths = MediaPaths::of(db);
    let msg = tr("Merge duplicate media");
    let (mut files, mut ids) = (Vec::new(), Vec::new());
    let merged = db.with_txn(&msg, |db, trans| {
        // A media can be in two lists, as identical to one and like another: once gone, the one kept stands for it.
        let mut gone: HashMap<Handle, Handle> = HashMap::new();
        for list in lists {
            let mut left: Vec<Handle> = Vec::new();
            for handle in list {
                let mut handle = handle;
                while let Some(kept) = gone.get(handle) {
                    handle = kept;
                }
                if db.has_media_handle(handle) && !left.contains(handle) {
                    left.push(handle.clone());
                }
            }
            let Some((kept, others)) = left.split_first() else {
                continue;
            };
            for other in others {
                let went = db.get_media_from_handle(other)?;
                ids.push(gid(&went));
                files.extend(paths.full_path(&went.path).ok().map(PathBuf::from));
                merge_two(db, trans, kept, other)?;
                gone.insert(other.clone(), kept.clone());
            }
        }
        Ok::<_, MergeError>(gone.len())
    });
    let merged = merged.map_err(|err| match err {
        MergeError::Db(err) => SaveError::Db(err),
        err => crate::edit::dialog(tr("Cannot merge the media"), err.to_string()),
    })?;
    if merged == 0 {
        return Ok(None);
    }
    let files = files
        .iter()
        .map(|f| PathBuf::from(path::normpath(&path::text(f))));
    tidy_media_files::remember(db, &paths, files.collect::<Vec<_>>(), &ids);
    Ok(Some((msg, merged)))
}

fn merge_two(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    kept: &str,
    other: &str,
) -> Result<(), MergeError> {
    // A transcription still kept with an image is of its only record: it goes there before the image has several, when nothing would tell which one it is of.
    for media in [kept, other] {
        if let [record] = records_on(db, media).as_slice()
            && !notes_of(db, media).is_empty()
        {
            move_texts(db, trans, record, &[media.to_owned()])?;
        }
    }
    let mut phoenix = db.get_media_from_handle(kept)?;
    let mut titanic = db.get_media_from_handle(other)?;
    if phoenix.date().is_empty() && phoenix.date().text.is_empty() {
        *phoenix.date_mut() = titanic.date().clone();
    }
    if phoenix.desc.trim().is_empty() {
        phoenix.desc = titanic.desc.clone();
    }
    // A note both have, word for word, stays once.
    let words = |note: &Handle| {
        let note = db.get_note_from_handle(note).ok()?;
        Some((note.get(), note.r#type.value(), note.private))
    };
    let own: Vec<_> = phoenix.note_list.iter().filter_map(words).collect();
    let (twice, notes): (Vec<Handle>, Vec<Handle>) = std::mem::take(&mut titanic.note_list)
        .into_iter()
        .partition(|note| words(note).is_some_and(|words| own.contains(&words)));
    titanic.note_list = notes;
    let users = db.find_backlink_handles(other, None);
    MergeMediaQuery::new(db, phoenix, titanic).execute_in(trans)?;
    for note in twice {
        if db.find_backlink_handles(&note, None).is_empty() {
            db.remove_note(&note, trans);
        }
    }
    for (class, handle) in users {
        match class.as_str() {
            "Person" => once::<Person>(db, trans, &handle, kept)?,
            "Family" => once::<Family>(db, trans, &handle, kept)?,
            "Event" => once::<Event>(db, trans, &handle, kept)?,
            "Citation" => once::<Citation>(db, trans, &handle, kept)?,
            "Source" => once::<Source>(db, trans, &handle, kept)?,
            "Place" => once::<Place>(db, trans, &handle, kept)?,
            _ => {}
        }
    }
    Ok(())
}

/// An object that referred to both images shows the one kept once for each frame. A reference without a frame adds nothing beside one with a frame: Gramps' merge keeps both.
fn once<T: DbObject + BasicPrimaryObject>(
    db: &mut DbGeneric,
    trans: &mut DbTxn,
    handle: &str,
    media: &str,
) -> Result<(), DbError> {
    let mut object: T = db.get_from_handle(handle)?;
    let Some(list) = object.as_media_base_mut().map(|o| o.media_list_mut()) else {
        return Ok(());
    };
    if fold(list, media) {
        db.commit(&mut object, trans, None);
    }
    Ok(())
}

fn fold(list: &mut Vec<MediaRef>, media: &str) -> bool {
    let before = list.len();
    let mut kept: Vec<MediaRef> = Vec::new();
    for one in list.drain(..) {
        let frame = valid_rectangle(one.rect);
        let twin = (one.r#ref.as_deref() == Some(media))
            .then(|| {
                kept.iter_mut().find(|k| {
                    let other = valid_rectangle(k.rect);
                    k.r#ref == one.r#ref && (other == frame || other.is_none() || frame.is_none())
                })
            })
            .flatten();
        match twin {
            Some(twin) => {
                if valid_rectangle(twin.rect).is_none() {
                    twin.rect = one.rect;
                }
                twin.merge(&one);
            }
            None => kept.push(one),
        }
    }
    *list = kept;
    list.len() != before
}
