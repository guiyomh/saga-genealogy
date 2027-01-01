//! The images `saga mcp` sends to an assistant. They are turned as their header says, as the assistant would see them elsewhere; the window of Saga draws the file as it is stored, and so are its frames: [`stored`] and [`seen`] go from one to the other.

use std::io::Cursor;

use base64::Engine;
use image::codecs::jpeg::JpegEncoder;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageReader, ImageResult, Rgb, RgbImage};
use saga_model::mediaref::Rect;

/// The longest side of an image sent, in pixels: about what the assistants keep of a larger one.
const IMAGE_SIDE: u32 = 1568;
const JPEG_QUALITY: u8 = 85;
/// The orange of a frame in the window, and how wide it is drawn here, in pixels.
const FRAME: Rgb<u8> = Rgb([234, 88, 12]);
const FRAME_WIDTH: u32 = 3;
/// What is shown around the frames, in percent of the image.
const AROUND: i32 = 8;

fn read(file: &str) -> ImageResult<(DynamicImage, Orientation)> {
    let mut decoder = ImageReader::open(file)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    Ok((DynamicImage::from_decoder(decoder)?, orientation))
}

fn upright(file: &str) -> ImageResult<DynamicImage> {
    let (mut image, orientation) = read(file)?;
    image.apply_orientation(orientation);
    Ok(image)
}

/// How the header of an image says to turn it; only the header is read.
pub(super) fn orientation(file: &str) -> ImageResult<Orientation> {
    ImageReader::open(file)?
        .with_guessed_format()?
        .into_decoder()?
        .orientation()
}

/// A frame of the file as it is stored, where it is on the image once turned.
pub(super) fn seen([x1, y1, x2, y2]: Rect, orientation: Orientation) -> Rect {
    match orientation {
        Orientation::NoTransforms => [x1, y1, x2, y2],
        Orientation::Rotate90 => [100 - y2, x1, 100 - y1, x2],
        Orientation::Rotate180 => [100 - x2, 100 - y2, 100 - x1, 100 - y1],
        Orientation::Rotate270 => [y1, 100 - x2, y2, 100 - x1],
        Orientation::FlipHorizontal => [100 - x2, y1, 100 - x1, y2],
        Orientation::FlipVertical => [x1, 100 - y2, x2, 100 - y1],
        Orientation::Rotate90FlipH => [y1, x1, y2, x2],
        Orientation::Rotate270FlipH => [100 - y2, 100 - x2, 100 - y1, 100 - x1],
    }
}

/// A frame of the image once turned, where it is in the file as it is stored: the way back of [`seen`].
pub(super) fn stored(frame: Rect, orientation: Orientation) -> Rect {
    seen(
        frame,
        match orientation {
            Orientation::Rotate90 => Orientation::Rotate270,
            Orientation::Rotate270 => Orientation::Rotate90,
            // The others undo themselves.
            same => same,
        },
    )
}

/// The image of a file, cut to the region, in percent, and reduced to [`IMAGE_SIDE`], in JPEG and base64.
pub(super) fn part(file: &str, region: Option<[f64; 4]>) -> ImageResult<String> {
    encode(&reduced(cut(upright(file)?, region)).to_rgb8())
}

/// The frames drawn on the image of a file, cut to what is around them.
pub(super) fn framed(file: &str, frames: &[Rect]) -> ImageResult<String> {
    let edge = |side: usize| frames.iter().map(move |f| f[side]);
    let around = [
        edge(0).min().unwrap_or(0) - AROUND,
        edge(1).min().unwrap_or(0) - AROUND,
        edge(2).max().unwrap_or(100) + AROUND,
        edge(3).max().unwrap_or(100) + AROUND,
    ]
    .map(|n| f64::from(n.clamp(0, 100)));
    let mut image = reduced(cut(upright(file)?, Some(around))).to_rgb8();
    for frame in frames {
        draw(&mut image, *frame, around);
    }
    encode(&image)
}

/// Draw a frame on the part `around` of an image.
fn draw(image: &mut RgbImage, frame: Rect, around: [f64; 4]) {
    let (width, height) = image.dimensions();
    let at = |n: i32, from: f64, to: f64, side: u32| {
        let place = (f64::from(n) - from) / (to - from) * f64::from(side);
        // Within the image: the frame is inside what is around it.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let place = place.round().max(0.0) as u32;
        place.min(side - 1)
    };
    let [left, right] = [frame[0], frame[2]].map(|n| at(n, around[0], around[2], width));
    let [top, bottom] = [frame[1], frame[3]].map(|n| at(n, around[1], around[3], height));
    for y in top..=bottom {
        for x in left..=right {
            let inside = [x - left, right - x, y - top, bottom - y];
            if inside.iter().any(|far| *far < FRAME_WIDTH) {
                image.put_pixel(x, y, FRAME);
            }
        }
    }
}

fn cut(image: DynamicImage, region: Option<[f64; 4]>) -> DynamicImage {
    let Some([left, top, right, bottom]) = region else {
        return image;
    };
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    // Within the image, and at least a pixel: the bounds are checked before.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let part = |from: f64, to: f64, side: f64| {
        let start = (from / 100.0 * side).floor().min(side - 1.0);
        let length = (to / 100.0 * side).ceil() - start;
        (start as u32, length.max(1.0) as u32)
    };
    let (x, wide) = part(left, right, width);
    let (y, high) = part(top, bottom, height);
    image.crop_imm(x, y, wide, high)
}

fn reduced(image: DynamicImage) -> DynamicImage {
    if image.width().max(image.height()) <= IMAGE_SIDE {
        return image;
    }
    image.resize(
        IMAGE_SIDE,
        IMAGE_SIDE,
        image::imageops::FilterType::Lanczos3,
    )
}

fn encode(image: &RgbImage) -> ImageResult<String> {
    let mut data = Cursor::new(Vec::new());
    image.write_with_encoder(JpegEncoder::new_with_quality(&mut data, JPEG_QUALITY))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(data.into_inner()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame goes where the pixels go, whatever the header says, and comes back.
    #[test]
    fn a_frame_turns_with_its_image() {
        let mark = [10, 20, 30, 70];
        let mut file = RgbImage::new(100, 100);
        for (x, y, pixel) in file.enumerate_pixels_mut() {
            if (10..30).contains(&x) && (20..70).contains(&y) {
                *pixel = Rgb([255, 255, 255]);
            }
        }
        for exif in 1..=8 {
            let orientation = Orientation::from_exif(exif).unwrap();
            let mut turned = DynamicImage::ImageRgb8(file.clone());
            turned.apply_orientation(orientation);
            let [x1, y1, x2, y2] = seen(mark, orientation);
            for (x, y, pixel) in turned.to_rgb8().enumerate_pixels() {
                let (x, y) = (i32::try_from(x).unwrap(), i32::try_from(y).unwrap());
                let inside = (x1..x2).contains(&x) && (y1..y2).contains(&y);
                assert_eq!(pixel[0] == 255, inside, "{orientation:?} at {x}, {y}");
            }
            assert_eq!(stored(seen(mark, orientation), orientation), mark);
        }
    }
}
