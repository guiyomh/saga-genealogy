//! Port of gramps/gen/utils/image.py
//!
//! Image manipulation routines: the size and resolution of an image file, the conversion of Gramps' crop rectangles (percent of the image) to pixels, and the resizing of an image (cropped or not) into a JPEG file or a buffer. Gramps reads the images with GdkPixbuf and PIL; Saga reads them with the `image` crate, which decodes BMP, GIF, JPEG, PNG, TIFF and WebP (`port/notes.md`, M7).
//!
//! Deviations (`port/notes.md`, M7): the module is named `imageutil` because `image` is the crate it uses. A failure to read or write an image is an [`image::ImageError`] where GdkPixbuf raises `GLib.GError`. `image_dpi` reads the resolution PIL gives for JPEG (the JFIF density, in dots per inch or per centimetre) and PNG (the `pHYs` chunk in dots per metre), not the EXIF resolution PIL reads when JFIF has none, nor the resolution of other formats; where Gramps then asks GDK for the primary monitor's resolution, Saga returns Gramps' last fallback, 96 dpi. `resize_to_buffer` returns the decoded image (`image::DynamicImage`) where Gramps returns a `GdkPixbuf.Pixbuf`. A scaled size that truncates to zero is one pixel, where GdkPixbuf would fail.

use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::Path;

use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, ImageReader, ImageResult};

/// `MM_PER_INCH`.
pub const MM_PER_INCH: f64 = 25.4;

/// The resolution Gramps assumes when it finds none (`image_dpi`'s last fallback, LibreOffice's assumption).
pub const DEFAULT_DPI: (f64, f64) = (96.0, 96.0);

/// `crop_percentage_to_subpixel`: Gramps' crop coordinates (0 to 100) in pixels of an image of `width` × `height`, not rounded.
pub fn crop_percentage_to_subpixel(width: u32, height: u32, crop: [i32; 4]) -> [f64; 4] {
    let (w, h) = (f64::from(width), f64::from(height));
    [
        f64::from(crop[0]) / 100.0 * w,
        f64::from(crop[1]) / 100.0 * h,
        f64::from(crop[2]) / 100.0 * w,
        f64::from(crop[3]) / 100.0 * h,
    ]
}

/// `crop_percentage_to_pixel`: [`crop_percentage_to_subpixel`] truncated to whole pixels, as Python's `int`.
pub fn crop_percentage_to_pixel(width: u32, height: u32, crop: [i32; 4]) -> [i64; 4] {
    crop_percentage_to_subpixel(width, height, crop).map(|v| v.trunc() as i64)
}

/// `image_actual_size`: the width and height to draw an image of `x` × `y` pixels in a box of `x_cm` × `y_cm`, keeping its proportions.
pub fn image_actual_size(x_cm: f64, y_cm: f64, x: f64, y: f64) -> (f64, f64) {
    let ratio = x_cm * y / (y_cm * x);
    if ratio < 1.0 {
        (x_cm, y_cm * ratio)
    } else {
        (x_cm / ratio, y_cm)
    }
}

/// Open an image, its format guessed from its content, as `GdkPixbuf.Pixbuf.new_from_file` does.
pub fn open(source: &Path) -> ImageResult<DynamicImage> {
    ImageReader::open(source)?.with_guessed_format()?.decode()
}

/// The crop of `resize_to_jpeg` and `resize_to_buffer`: the sub-image of the rectangle, when it has an area (`new_subpixbuf`).
pub(crate) fn crop_image(img: DynamicImage, crop: Option<[i32; 4]>) -> DynamicImage {
    let Some(crop) = crop else {
        return img;
    };
    let [start_x, start_y, end_x, end_y] =
        crop_percentage_to_pixel(img.width(), img.height(), crop);
    if end_x - start_x > 0 && end_y - start_y > 0 && start_x >= 0 && start_y >= 0 {
        // `new_subpixbuf` refuses a rectangle outside the image; `crop_imm` clips it.
        img.crop_imm(
            start_x as u32,
            start_y as u32,
            (end_x - start_x) as u32,
            (end_y - start_y) as u32,
        )
    } else {
        img
    }
}

/// The source image, cropped, scaled to fit `width` × `height` with its proportions kept, bilinear (`scale_simple` with `InterpType.BILINEAR`).
fn crop_and_scale(
    source: &Path,
    width: f64,
    height: f64,
    crop: Option<[i32; 4]>,
) -> ImageResult<DynamicImage> {
    let img = crop_image(open(source)?, crop);
    let (width, height) = image_actual_size(
        width,
        height,
        f64::from(img.width()),
        f64::from(img.height()),
    );
    let width = (width.trunc() as u32).max(1);
    let height = (height.trunc() as u32).max(1);
    Ok(img.resize_exact(width, height, FilterType::Triangle))
}

/// `resize_to_jpeg`: write `destination`, the source image cropped and resized to fit `width` × `height`, in JPEG.
pub fn resize_to_jpeg(
    source: &Path,
    destination: &Path,
    width: u32,
    height: u32,
    crop: Option<[i32; 4]>,
) -> ImageResult<()> {
    let scaled = crop_and_scale(source, f64::from(width), f64::from(height), crop)?;
    // JPEG has no transparency: the pixels are written as RGB, as GdkPixbuf drops the alpha channel.
    DynamicImage::ImageRgb8(scaled.to_rgb8()).save_with_format(destination, ImageFormat::Jpeg)
}

/// `resize_to_buffer`: the source image cropped and resized to fit `size`, in memory.
pub fn resize_to_buffer(
    source: &Path,
    size: [u32; 2],
    crop: Option<[i32; 4]>,
) -> ImageResult<DynamicImage> {
    crop_and_scale(source, f64::from(size[0]), f64::from(size[1]), crop)
}

/// `resize_to_jpeg_buffer`: [`resize_to_buffer`] encoded in JPEG.
pub fn resize_to_jpeg_buffer(
    source: &Path,
    size: [u32; 2],
    crop: Option<[i32; 4]>,
) -> ImageResult<Vec<u8>> {
    let scaled = resize_to_buffer(source, size, crop)?;
    let mut data = Cursor::new(Vec::new());
    DynamicImage::ImageRgb8(scaled.to_rgb8()).write_to(&mut data, ImageFormat::Jpeg)?;
    Ok(data.into_inner())
}

/// `image_size`: the width and height of an image, read from its header; (0, 0) when the file is missing or not an image.
pub fn image_size(source: &Path) -> (u32, u32) {
    ImageReader::open(source)
        .and_then(|r| r.with_guessed_format())
        .ok()
        .and_then(|r| r.into_dimensions().ok())
        .unwrap_or((0, 0))
}

/// `image_dpi`: the resolution in the image header, in dots per inch, else 96 dpi.
pub fn image_dpi(source: &Path) -> (f64, f64) {
    let mut head = Vec::new();
    let read =
        File::open(source).and_then(|f| BufReader::new(f).take(1 << 20).read_to_end(&mut head));
    if read.is_err() {
        return DEFAULT_DPI;
    }
    jfif_dpi(&head)
        .or_else(|| png_dpi(&head))
        .unwrap_or(DEFAULT_DPI)
}

/// PIL's `dpi` of a JPEG: the JFIF density when its unit is the inch (1) or the centimetre (2).
fn jfif_dpi(data: &[u8]) -> Option<(f64, f64)> {
    if !data.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut pos = 2;
    while pos + 4 <= data.len() && data[pos] == 0xff {
        let marker = data[pos + 1];
        let len = usize::from(u16::from_be_bytes([data[pos + 2], data[pos + 3]]));
        let segment = data.get(pos + 4..pos + 2 + len)?;
        if marker == 0xe0 && segment.starts_with(b"JFIF\0") && segment.len() >= 12 {
            let unit = segment[7];
            let x = f64::from(u16::from_be_bytes([segment[8], segment[9]]));
            let y = f64::from(u16::from_be_bytes([segment[10], segment[11]]));
            return match unit {
                1 => Some((x, y)),
                2 => Some((x * 2.54, y * 2.54)),
                _ => None,
            };
        }
        if marker == 0xda {
            return None;
        }
        pos += 2 + len;
    }
    None
}

/// PIL's `dpi` of a PNG: the `pHYs` chunk when its unit is the metre.
fn png_dpi(data: &[u8]) -> Option<(f64, f64)> {
    if !data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut pos = 8;
    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into().ok()?) as usize;
        let kind = &data[pos + 4..pos + 8];
        let body = data.get(pos + 8..pos + 8 + len)?;
        if kind == b"pHYs" && body.len() >= 9 {
            let x = f64::from(u32::from_be_bytes(body[0..4].try_into().ok()?));
            let y = f64::from(u32::from_be_bytes(body[4..8].try_into().ok()?));
            return (body[8] == 1).then_some((x * 0.0254, y * 0.0254));
        }
        if kind == b"IDAT" || kind == b"IEND" {
            return None;
        }
        pos += 12 + len;
    }
    None
}
