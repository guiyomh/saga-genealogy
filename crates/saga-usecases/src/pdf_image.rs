//! The scans in a PDF: a Saga addition (`port/notes.md`, M7). Some archives do not let a reader download the image of a record, only print it to a PDF, which holds the scan as an image object. Two forms are read, neither of which loses anything:
//!
//! - a JPEG file, whole, with the filter `DCTDecode`: it is taken as it is;
//! - the pixels themselves, in 8-bit gray or RGB, with the filter `FlateDecode`, as the printing of the archives of the Vendée makes them: they become a PNG file.
//!
//! The transparency of an image (its `SMask`) is left out: a scan has none, and the mask is not a scan. An encrypted file, or an image stored in another way, gives nothing.

use std::collections::HashSet;
use std::io::Read;

/// An image of a PDF, as a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scan {
    /// The extension of its file name: "jpg" or "png".
    pub extension: &'static str,
    pub bytes: Vec<u8>,
}

/// Where `needle` first is in `bytes`, from `from`.
fn find(bytes: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|at| from + at)
}

/// The number after `key` in an object's dictionary; none when it is a reference to another object ("12 0 R").
fn number(dictionary: &str, key: &str) -> Option<usize> {
    let mut rest = dictionary;
    while let Some(at) = rest.find(key) {
        rest = &rest[at + key.len()..];
        // "/Length" is not "/Length1".
        if !rest.starts_with(|c: char| c.is_whitespace()) {
            continue;
        }
        let mut words = rest.split(|c: char| c.is_whitespace() || matches!(c, '/' | '>'));
        let value = words.by_ref().find(|w| !w.is_empty())?.parse().ok()?;
        let reference = rest
            .trim_start()
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .split_whitespace()
            .take(2)
            .collect::<Vec<_>>();
        let is_reference = reference.len() == 2
            && reference[0].bytes().all(|b| b.is_ascii_digit())
            && reference[1].starts_with('R');
        return (!is_reference).then_some(value);
    }
    None
}

/// The bytes of a stream whose data starts at `start`: as long as its dictionary says, or up to its end mark.
fn stream(pdf: &[u8], start: usize, length: Option<usize>) -> Option<&[u8]> {
    if let Some(end) = length.and_then(|l| start.checked_add(l))
        && let Some(data) = pdf.get(start..end)
        && pdf[end..].trim_ascii_start().starts_with(b"endstream")
    {
        return Some(data);
    }
    let end = find(pdf, b"endstream", start)?;
    let data = &pdf[start..end];
    let data = data.strip_suffix(b"\n").unwrap_or(data);
    Some(data.strip_suffix(b"\r").unwrap_or(data))
}

/// The text after `key` in an object's dictionary, up to the next space or delimiter: "DeviceRGB" for "/ColorSpace /DeviceRGB"; none when it is not a name.
fn name<'a>(dictionary: &'a str, key: &str) -> Option<&'a str> {
    let (_, rest) = dictionary.split_once(key)?;
    let rest = rest.trim_start().strip_prefix('/')?;
    rest.split(|c: char| c.is_whitespace() || matches!(c, '/' | '>' | '[' | ']' | '<'))
        .next()
}

/// The object that `key` refers to in a dictionary: 19 for "/SMask 19 0 R".
fn reference(dictionary: &str, key: &str) -> Option<usize> {
    let (_, rest) = dictionary.split_once(key)?;
    rest.split_whitespace().next()?.parse().ok()
}

/// A PNG file of the pixels of an image compressed by `FlateDecode`; none when they are not in a form read here, or not as many as the image has.
fn png_of(dictionary: &str, data: &[u8]) -> Option<Vec<u8>> {
    let (color, channels) = match name(dictionary, "/ColorSpace")? {
        "DeviceRGB" => (png::ColorType::Rgb, 3),
        "DeviceGray" => (png::ColorType::Grayscale, 1),
        _ => return None,
    };
    // `DecodeParms` tells of a predictor, `Decode` of other values for the colors.
    if number(dictionary, "/BitsPerComponent") != Some(8) || dictionary.contains("/Decode") {
        return None;
    }
    let width = u32::try_from(number(dictionary, "/Width")?).ok()?;
    let height = u32::try_from(number(dictionary, "/Height")?).ok()?;
    let size = u64::from(width)
        .checked_mul(u64::from(height))?
        .checked_mul(channels)?;
    let mut pixels = Vec::new();
    // One byte more than the image has shows data that is not its pixels, without unpacking all of it.
    flate2::read::ZlibDecoder::new(data)
        .take(size.checked_add(1)?)
        .read_to_end(&mut pixels)
        .ok()?;
    if u64::try_from(pixels.len()) != Ok(size) {
        return None;
    }
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(color);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(&pixels).ok()?;
    writer.finish().ok()?;
    Some(file)
}

/// The image of an object, from its dictionary and its stream; none when it is not an image, or not in a form read here.
fn scan(dictionary: &str, data: &[u8]) -> Option<Scan> {
    if !dictionary.contains("/Image") {
        return None;
    }
    // The filters, among the keys "/Decode" and "/DecodeParms".
    let filters = dictionary.matches("Decode").count() - dictionary.matches("/Decode").count();
    if filters != 1 {
        return None;
    }
    if dictionary.contains("/DCTDecode") && data.starts_with(&[0xff, 0xd8]) {
        return Some(Scan {
            extension: "jpg",
            bytes: data.to_vec(),
        });
    }
    if dictionary.contains("/FlateDecode") {
        return png_of(dictionary, data).map(|bytes| Scan {
            extension: "png",
            bytes,
        });
    }
    None
}

/// The scans of a PDF, in the order of the file. The small images beside a scan, such as the logo of the archive, are left out.
pub fn scans(pdf: &[u8]) -> Vec<Scan> {
    if find(pdf, b"/Encrypt", 0).is_some() {
        return Vec::new();
    }
    // The number of each image's object, its size in pixels, and the image.
    let mut found: Vec<(Option<usize>, usize, Scan)> = Vec::new();
    let mut masks = HashSet::new();
    let mut from = 0;
    let mut object = 0;
    while let Some(at) = find(pdf, b"stream", from) {
        from = at + b"stream".len();
        // The dictionary is between the start of the object and its stream.
        let head = &pdf[object..at];
        if !head.trim_ascii_end().ends_with(b">>") {
            continue;
        }
        let (before, head) = match head.windows(4).rposition(|w| w == b" obj") {
            Some(start) => head.split_at(start),
            None => (&head[..0], head),
        };
        let start = match &pdf[from..] {
            [b'\r', b'\n', ..] => from + 2,
            [b'\n' | b'\r', ..] => from + 1,
            _ => continue,
        };
        let dictionary = String::from_utf8_lossy(head);
        let Some(data) = stream(pdf, start, number(&dictionary, "/Length")) else {
            continue;
        };
        from = start + data.len();
        object = from;
        masks.extend(reference(&dictionary, "/SMask"));
        if let Some(scan) = scan(&dictionary, data) {
            let side = |key| number(&dictionary, key).unwrap_or_default();
            let size = side("/Width").saturating_mul(side("/Height"));
            found.push((object_number(before), size, scan));
        }
    }
    found.retain(|(object, _, _)| object.is_none_or(|o| !masks.contains(&o)));
    let largest = found.iter().map(|(_, size, _)| *size).max();
    let smallest = largest.unwrap_or_default() / 4;
    found
        .into_iter()
        .filter(|(_, size, _)| *size >= smallest)
        .map(|(_, _, scan)| scan)
        .collect()
}

/// The number of an object, from what is before its " obj": 19 for "19 0".
fn object_number(before: &[u8]) -> Option<usize> {
    let mut words = before
        .rsplit(u8::is_ascii_whitespace)
        .filter(|w| !w.is_empty());
    let _generation = words.next()?;
    std::str::from_utf8(words.next()?).ok()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(dictionary: &str, data: &[u8]) -> Vec<u8> {
        let mut bytes = format!("7 0 obj\n<<{dictionary}>>\nstream\n").into_bytes();
        bytes.extend(data);
        bytes.extend(b"\nendstream\nendobj\n");
        bytes
    }

    fn jpeg(bytes: &[u8]) -> Scan {
        Scan {
            extension: "jpg",
            bytes: bytes.to_vec(),
        }
    }

    fn image(size: usize, filter: &str, length: &str, data: &[u8]) -> Vec<u8> {
        object(
            &format!(
                "/Type /XObject /Subtype /Image /Width {size} /Height {size} /ColorSpace /DeviceGray /Filter {filter} /Length {length}"
            ),
            data,
        )
    }

    #[test]
    fn the_scan_is_taken_whole_and_the_logo_left() {
        // The end mark inside the image does not cut it: its length is known.
        let scan = b"\xff\xd8 scan endstream still the scan \xff\xd9";
        let second = b"\xff\xd8 second scan\n\xff\xd9";
        let pdf = [
            b"%PDF-1.7\n".to_vec(),
            object("/Length 8", b"BT ET \r\n"),
            image(40, "/DCTDecode", "9", b"\xff\xd8 logo\xff\xd9"),
            image(3000, "/DCTDecode", &scan.len().to_string(), scan),
            image(3000, "/FlateDecode", "4", b"data"),
            image(3000, "[/DCTDecode]", "12 0 R", second),
        ]
        .concat();
        assert_eq!(scans(&pdf), [jpeg(scan), jpeg(second)]);
    }

    #[test]
    fn nothing_without_a_jpeg_or_when_encrypted() {
        assert!(scans(b"").is_empty());
        assert!(scans(b"%PDF-1.7\nstream\n\xff\xd8").is_empty());
        let mut pdf = image(300, "/DCTDecode", "4", b"\xff\xd8\xff\xd9");
        assert_eq!(scans(&pdf).len(), 1);
        pdf.extend(b"trailer <</Encrypt 9 0 R>>");
        assert!(scans(&pdf).is_empty());
    }

    /// The object `number`, an image of 2 x 2 pixels compressed by `FlateDecode`.
    fn pixels(number: usize, entries: &str, pixels: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), Default::default());
        zlib.write_all(pixels).unwrap();
        let data = zlib.finish().unwrap();
        let mut bytes = format!(
            "{number} 0 obj\n<<\n/Type /XObject\n/Subtype /Image\n/Width 2\n/Height 2\n/Filter /FlateDecode\n{entries}\n/Length {}\n>>\nstream\n",
            data.len()
        )
        .into_bytes();
        bytes.extend(data);
        bytes.extend(b"\nendstream\nendobj\n");
        bytes
    }

    fn decoded(png: &[u8]) -> (png::ColorType, Vec<u8>) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        (info.color_type, pixels)
    }

    #[test]
    fn the_pixels_of_a_scan_become_a_png_without_its_mask() {
        let rgb: Vec<u8> = (0..12).map(|n| n * 20).collect();
        let mask = pixels(
            19,
            "/BitsPerComponent 8\n/ColorSpace /DeviceGray",
            &[255; 4],
        );
        let scan = pixels(
            5,
            "/BitsPerComponent 8\n/ColorSpace /DeviceRGB\n/SMask 19 0 R",
            &rgb,
        );
        // The mask is left out before the scan as after it.
        for pdf in [[mask.clone(), scan.clone()].concat(), [scan, mask].concat()] {
            let found = scans(&pdf);
            assert_eq!(found.len(), 1);
            assert_eq!(found[0].extension, "png");
            assert_eq!(decoded(&found[0].bytes), (png::ColorType::Rgb, rgb.clone()));
        }
        let gray = pixels(
            5,
            "/BitsPerComponent 8\n/ColorSpace /DeviceGray",
            &[0, 90, 180, 255],
        );
        assert_eq!(
            decoded(&scans(&gray)[0].bytes),
            (png::ColorType::Grayscale, vec![0, 90, 180, 255])
        );
    }

    /// Never a wrong image: what is not read here gives nothing.
    #[test]
    fn pixels_in_another_form_give_nothing() {
        let rgb = "/BitsPerComponent 8\n/ColorSpace /DeviceRGB";
        for (entries, data) in [
            (rgb, &[0; 11][..]),
            (rgb, &[0; 13][..]),
            (
                "/BitsPerComponent 8\n/ColorSpace [/Indexed /DeviceRGB 1 8 0 R]",
                &[0; 12][..],
            ),
            ("/BitsPerComponent 1\n/ColorSpace /DeviceGray", &[0; 4][..]),
            (
                "/BitsPerComponent 8\n/ColorSpace /DeviceRGB\n/DecodeParms 9 0 R",
                &[0; 12][..],
            ),
            (
                "/BitsPerComponent 8\n/ColorSpace /DeviceGray\n/Decode [1 0]",
                &[0; 4][..],
            ),
        ] {
            assert!(scans(&pixels(5, entries, data)).is_empty(), "{entries}");
        }
    }
}
