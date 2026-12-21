//! Port of gramps/gen/mime/_pythonmime.py, as far as the Gramps XML import uses it
//!
//! `get_type`, for the media of the old `<img>` element. Python's `mimetypes.guess_type` reads a built-in table and the system's `mime.types` files; Saga keeps the built-in entries for the media files a family tree holds, so a system file can give Gramps an answer Saga does not have (`port/notes.md`, M3).

use saga_i18n::glocale;

/// `REMOTE_MIME` of gramps/gen/const.py.
pub const REMOTE_MIME: &str = "application/http";

/// Extensions of Python's `mimetypes.types_map`, for images, documents, audio and video.
const TYPES: &[(&str, &str)] = &[
    ("bmp", "image/bmp"),
    ("gif", "image/gif"),
    ("ico", "image/vnd.microsoft.icon"),
    ("jpe", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("png", "image/png"),
    ("svg", "image/svg+xml"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("webp", "image/webp"),
    ("pdf", "application/pdf"),
    ("txt", "text/plain"),
    ("htm", "text/html"),
    ("html", "text/html"),
    ("xml", "text/xml"),
    ("mp3", "audio/mpeg"),
    ("wav", "audio/x-wav"),
    ("mp4", "video/mp4"),
    ("mpeg", "video/mpeg"),
    ("mpg", "video/mpeg"),
    ("avi", "video/x-msvideo"),
    ("mov", "video/quicktime"),
];

/// `get_type`: the MIME type of a file name, by extension, or the translated "unknown".
pub fn get_type(filename: &str) -> String {
    if filename.starts_with("http://") || filename.starts_with("https://") {
        return REMOTE_MIME.to_owned();
    }
    let base = filename.rsplit('/').next().unwrap_or(filename);
    let ext = match base.rfind('.') {
        Some(i) if i > 0 || !base.starts_with('.') => &base[i + 1..],
        _ => "",
    };
    let found = TYPES
        .iter()
        .find(|(e, _)| *e == ext)
        .or_else(|| TYPES.iter().find(|(e, _)| *e == ext.to_lowercase()));
    match found {
        Some((_, mime)) => (*mime).to_owned(),
        None => glocale().gettext("unknown", ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_by_extension() {
        assert_eq!(get_type("a/b/photo.JPG"), "image/jpeg");
        assert_eq!(get_type("scan.png"), "image/png");
        assert_eq!(get_type("noext"), "unknown");
        assert_eq!(get_type("https://x/y.png"), REMOTE_MIME);
    }
}
