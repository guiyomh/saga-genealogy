//! Port of gramps/gen/utils/thumbnails.py
//!
//! The thumbnails of media files: their path in the thumbnail cache (the MD5 of the source path and region, under `normal` or `large`), their creation when missing or older than the source, and the image thumbnailer of gramps/plugins/thumbnailer/imagethumb.py (`ImageThumb`), the only one Saga has. The cache is Saga's `THUMB_DIR` (`saga_calc::config::UserDirs::thumb_dir`, under Saga's cache directory), not Gramps'.
//!
//! Deviations (`port/notes.md`, M7): the external thumbnailers of `get_thumbnailers` are not ported: Gramps' `GnomeThumb` (gramps/plugins/thumbnailer/gnomethumb.py) runs the desktop's thumbnailer programs for video, PDF and other documents through GTK, and the thumbnailer plugins of the plugin manager do not exist in Saga; only images get a thumbnail. Where Gramps returns the path of an icon of its image directory (`gramps-url.png`, `image-missing.png`, `document.png`) or a GTK icon of the MIME type (`get_thumbnail_image`, `find_mime_type_pixbuf`), Saga returns a [`Thumb`] that says which, and the view draws it. The cache directory is created when a thumbnail is written, where Gramps creates it at start. The thumbnail directory is a field of [`Thumbnails`], not a constant of gramps/gen/const.py, so that tests can choose it.

use std::path::{Path, PathBuf};

use image::ImageFormat;
use image::imageops::FilterType;
use saga_db::file::md5_hex;

use crate::media::imageutil;

/// `SIZE_NORMAL`.
pub const SIZE_NORMAL: i32 = 0;
/// `SIZE_LARGE`.
pub const SIZE_LARGE: i32 = 1;
/// The size of the person sheet's pictures, under `sheet` (a Saga addition): Gramps' sizes are blurred at the size the sheet draws them.
pub const SIZE_SHEET: i32 = 2;
/// `THUMBSCALE`: the longest side of a normal thumbnail, in pixels.
pub const THUMBSCALE: f64 = 96.0;
/// `THUMBSCALE_LARGE`.
pub const THUMBSCALE_LARGE: f64 = 180.0;
/// The longest side of a picture of the person sheet: twice its size there, for a Retina screen.
pub const THUMBSCALE_SHEET: f64 = 480.0;
/// The folder of the copies of the media files of another computer (`crate::sharing::shared_media`).
pub(crate) const SHARED_DIR: &str = "shared-media";
/// `REMOTE_MIME`.
pub use saga_xml::mime::REMOTE_MIME;

/// A region of an image, in percent: (x1, y1, x2, y2), as `MediaRef.rect`.
pub type Rectangle = [i32; 4];

/// What `get_thumbnail_path` gives: a thumbnail file, or the icon Gramps would show instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thumb {
    /// The thumbnail file.
    File(PathBuf),
    /// A web address with no thumbnail (`gramps-url.png`).
    Url,
    /// The source file does not exist (`image-missing.png`).
    Missing,
    /// No thumbnailer could make one (`document.png`).
    Document,
}

impl Thumb {
    /// The thumbnail file, if there is one.
    pub fn file(&self) -> Option<&Path> {
        match self {
            Thumb::File(path) => Some(path),
            _ => None,
        }
    }
}

/// The thumbnail cache: `THUMB_DIR` of gramps/gen/const.py, with its `normal` and `large` directories (`THUMB_NORMAL`, `THUMB_LARGE`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thumbnails {
    pub thumb_dir: PathBuf,
}

/// Python's `str` of a rectangle tuple: `(15, 27, 25, 43)`.
fn rectangle_str(rectangle: &Rectangle) -> String {
    format!(
        "({}, {}, {}, {})",
        rectangle[0], rectangle[1], rectangle[2], rectangle[3]
    )
}

impl Thumbnails {
    /// The cache of the user's directories (`saga_calc::config::user_dirs`).
    pub fn from_config() -> Self {
        Self::new(&saga_calc::config::user_dirs().thumb_dir)
    }

    pub fn new(thumb_dir: impl Into<PathBuf>) -> Self {
        Thumbnails {
            thumb_dir: thumb_dir.into(),
        }
    }

    /// `THUMB_NORMAL` or `THUMB_LARGE`; `sheet` for Saga's own size.
    pub fn size_dir(&self, size: i32) -> PathBuf {
        self.thumb_dir.join(match size {
            SIZE_LARGE => "large",
            SIZE_SHEET => "sheet",
            _ => "normal",
        })
    }

    /// `__build_thumb_path`: the thumbnail's path, the MD5 of the source path (with `?` and the rectangle when there is one) with `.png`, in the directory of the size.
    pub fn build_thumb_path(
        &self,
        path: &str,
        rectangle: Option<&Rectangle>,
        size: i32,
    ) -> PathBuf {
        let extra = rectangle
            .map(|r| format!("?{}", rectangle_str(r)))
            .unwrap_or_default();
        let prehash = format!("{path}{extra}");
        // A Saga addition: the thumbnails of a tree that is on another computer go with the copies of its files, at the end of the visit.
        let copies = Path::new(path).parent();
        let copies = copies.filter(|dir| dir.file_name().is_some_and(|n| n == SHARED_DIR));
        let thumbs = copies.map(|dir| Thumbnails::new(dir.join("thumbnails")));
        thumbs
            .as_ref()
            .unwrap_or(self)
            .size_dir(size)
            .join(format!("{}.png", md5_hex(prehash.as_bytes())))
    }

    /// `__create_thumbnail_image`: make the thumbnail of a file; the MIME type is guessed from its name when not given.
    pub fn create_thumbnail_image(
        &self,
        src_file: &str,
        mtype: Option<&str>,
        rectangle: Option<&Rectangle>,
        size: i32,
    ) -> bool {
        let mtype = mtype
            .map(str::to_owned)
            .unwrap_or_else(|| saga_xml::mime::get_type(src_file));
        let filename = self.build_thumb_path(src_file, rectangle, size);
        run_thumbnailer(&mtype, src_file, &filename, size, rectangle)
    }

    /// `get_thumbnail_path`: the thumbnail of a file, made when it is missing or older than the file.
    pub fn get_thumbnail_path(
        &self,
        src_file: &str,
        mtype: Option<&str>,
        rectangle: Option<&Rectangle>,
        size: i32,
    ) -> Thumb {
        let filename = self.build_thumb_path(src_file, rectangle, size);
        if src_file.starts_with("http://") || src_file.starts_with("https://") {
            if !filename.is_file()
                && !self.create_thumbnail_image(src_file, Some(REMOTE_MIME), rectangle, size)
            {
                return Thumb::Url;
            }
            return Thumb::File(filename);
        }
        let source = Path::new(src_file);
        if !source.is_file() {
            return Thumb::Missing;
        }
        let modified = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
        let stale = !filename.is_file() || modified(source) > modified(&filename);
        if stale && !self.create_thumbnail_image(src_file, mtype, rectangle, size) {
            return Thumb::Document;
        }
        Thumb::File(filename)
    }

    /// The thumbnail of a file if it is in the cache and not older than the file, without making it: what a view can draw at once.
    pub fn cached(
        &self,
        src_file: &str,
        rectangle: Option<&Rectangle>,
        size: i32,
    ) -> Option<PathBuf> {
        let filename = self.build_thumb_path(src_file, rectangle, size);
        let modified = |p: &Path| p.metadata().and_then(|m| m.modified()).ok();
        let thumb = modified(&filename)?;
        (modified(Path::new(src_file)).is_some_and(|source| source <= thumb)).then_some(filename)
    }
}

/// `run_thumbnailer`: run the first thumbnailer that takes the MIME type. Saga has only the image thumbnailer.
pub fn run_thumbnailer(
    mime_type: &str,
    src_file: &str,
    dest_file: &Path,
    size: i32,
    rectangle: Option<&Rectangle>,
) -> bool {
    let thumbnailer = ImageThumb;
    thumbnailer.is_supported(mime_type)
        && thumbnailer.run(mime_type, src_file, dest_file, size, rectangle)
}

/// `ImageThumb` of gramps/plugins/thumbnailer/imagethumb.py: a thumbnail for images and regions of images.
pub struct ImageThumb;

impl ImageThumb {
    /// `is_supported`: the `image` MIME types.
    pub fn is_supported(&self, mime_type: &str) -> bool {
        mime_type.starts_with("image")
    }

    /// `run`: scale the image (or its region) so that its longest side is the thumbnail size, and write it in PNG.
    pub fn run(
        &self,
        _mime_type: &str,
        src_file: &str,
        dest_file: &Path,
        size: i32,
        rectangle: Option<&Rectangle>,
    ) -> bool {
        match image_thumb(src_file, dest_file, size, rectangle) {
            Ok(()) => true,
            Err(err) => {
                log::warn!("Error scaling image down: {err}");
                false
            }
        }
    }
}

fn image_thumb(
    src_file: &str,
    dest_file: &Path,
    size: i32,
    rectangle: Option<&Rectangle>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut img = imageutil::open(Path::new(src_file))?;
    let (mut width, mut height) = (img.width(), img.height());
    if let Some(r) = rectangle {
        let upper_x = f64::from(r[0].min(r[2])) / 100.0;
        let lower_x = f64::from(r[0].max(r[2])) / 100.0;
        let upper_y = f64::from(r[1].min(r[3])) / 100.0;
        let lower_y = f64::from(r[1].max(r[3])) / 100.0;
        let sub_x = (upper_x * f64::from(width)) as i64;
        let sub_y = (upper_y * f64::from(height)) as i64;
        let sub_width = ((lower_x - upper_x) * f64::from(width)) as i64;
        let sub_height = ((lower_y - upper_y) * f64::from(height)) as i64;
        if sub_width > 0 && sub_height > 0 {
            if sub_x < 0 || sub_y < 0 {
                return Err("region outside the image".into());
            }
            img = img.crop_imm(
                sub_x as u32,
                sub_y as u32,
                sub_width as u32,
                sub_height as u32,
            );
            width = img.width();
            height = img.height();
        }
    }
    let longest = f64::from(width.max(height));
    let thumbscale = match size {
        SIZE_LARGE => THUMBSCALE_LARGE,
        // A picture smaller than that is not enlarged.
        SIZE_SHEET => THUMBSCALE_SHEET.min(longest),
        _ => THUMBSCALE,
    };
    let scale = thumbscale / longest;
    let scaled_width = ((f64::from(width) * scale) as u32).max(1);
    let scaled_height = ((f64::from(height) * scale) as u32).max(1);
    let scaled = img.resize_exact(scaled_width, scaled_height, FilterType::Triangle);
    if let Some(dir) = dest_file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    scaled.save_with_format(dest_file, ImageFormat::Png)?;
    Ok(())
}
