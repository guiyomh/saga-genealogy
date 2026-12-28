//! What the editor of a media says of its file, and of the people framed on it.

use std::path::Path;

use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;
use saga_model::mediabase::MediaBase;
use saga_model::mediaref::Rect;
use saga_usecases::media::MediaPaths;

use crate::records::editor::choices::back_references;

/// A reference that frames a region of the media: the referring object's class, handle and label, and the region.
#[derive(Debug, Clone, PartialEq)]
pub struct Framed {
    pub class: String,
    pub handle: Handle,
    pub label: String,
    pub rect: Rect,
}

/// The references to `media` that frame a region of it, in the order of the back references.
pub fn framed(db: &DbGeneric, media: &str) -> Vec<Framed> {
    let mut out = Vec::new();
    for (class, handle, label) in back_references(db, media) {
        let list = match class.as_str() {
            "Person" => db
                .get_person_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Family" => db
                .get_family_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Event" => db
                .get_event_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Place" => db
                .get_place_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Source" => db
                .get_source_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            "Citation" => db
                .get_citation_from_handle(&handle)
                .ok()
                .map(|o| o.get_media_list().clone()),
            _ => None,
        };
        for media_ref in list.unwrap_or_default() {
            if media_ref.r#ref.as_deref() == Some(media)
                && let Some(rect) = media_ref.get_rectangle()
                && rect != [0, 0, 100, 100]
            {
                out.push(Framed {
                    class: class.clone(),
                    handle: handle.clone(),
                    label: label.clone(),
                    rect,
                });
            }
        }
    }
    out
}

/// A region in percent: "x1 %, y1 % → x2 %, y2 %".
pub fn region_text(rect: Rect) -> String {
    format!(
        "{} %, {} % → {} %, {} %",
        rect[0], rect[1], rect[2], rect[3]
    )
}

/// What the editor knows of the file: its full path, whether it is found, its size in pixels and bytes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FileInfo {
    pub full: String,
    pub found: bool,
    pub pixels: Option<(u32, u32)>,
    pub bytes: Option<u64>,
}

/// The file of a media path.
pub fn file_info(paths: &MediaPaths, path: &str) -> FileInfo {
    let full = paths.full_path(path).unwrap_or_default();
    let file = Path::new(&full);
    let found = file.is_file();
    let bytes = found
        .then(|| std::fs::metadata(file).map(|m| m.len()).ok())
        .flatten();
    let pixels = found
        .then(|| crate::media::imageutil::image_size(file))
        .filter(|(w, h)| *w > 0 && *h > 0);
    FileInfo {
        full,
        found,
        pixels,
        bytes,
    }
}
