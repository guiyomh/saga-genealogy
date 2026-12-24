//! The scans in a PDF: a Saga addition (`port/notes.md`, M7). Some archives do not let a reader download the image of a record, only print it to a PDF, which holds the scan as the archive serves it: a JPEG file, whole, as an image object with the filter `DCTDecode`.
//!
//! Only these JPEG images are read. Nothing is decoded, so nothing is lost; an encrypted file, or an image stored in another way, gives nothing.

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

/// The JPEG images of a PDF, in the order of the file, each a whole JPEG file. The small ones beside a scan, such as the logo of the archive, are left out.
pub fn jpeg_images(pdf: &[u8]) -> Vec<Vec<u8>> {
    if find(pdf, b"/Encrypt", 0).is_some() {
        return Vec::new();
    }
    let mut found: Vec<(usize, &[u8])> = Vec::new();
    let mut from = 0;
    let mut object = 0;
    while let Some(at) = find(pdf, b"stream", from) {
        from = at + b"stream".len();
        // The dictionary is between the start of the object and its stream.
        let head = &pdf[object..at];
        if !head.trim_ascii_end().ends_with(b">>") {
            continue;
        }
        let head = match head.windows(4).rposition(|w| w == b" obj") {
            Some(start) => &head[start..],
            None => head,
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
        let filters = dictionary.matches("Decode").count()
            - dictionary.matches("DecodeParms").count()
            - dictionary.matches("/Decode ").count()
            - dictionary.matches("/Decode[").count();
        if dictionary.contains("/Image")
            && dictionary.contains("/DCTDecode")
            && filters == 1
            && data.starts_with(&[0xff, 0xd8])
        {
            let side = |key| number(&dictionary, key).unwrap_or_default();
            found.push((side("/Width").saturating_mul(side("/Height")), data));
        }
    }
    let largest = found
        .iter()
        .map(|(size, _)| *size)
        .max()
        .unwrap_or_default();
    found
        .into_iter()
        .filter(|(size, _)| *size >= largest / 4)
        .map(|(_, data)| data.to_vec())
        .collect()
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
        assert_eq!(jpeg_images(&pdf), [scan.to_vec(), second.to_vec()]);
    }

    #[test]
    fn nothing_without_a_jpeg_or_when_encrypted() {
        assert!(jpeg_images(b"").is_empty());
        assert!(jpeg_images(b"%PDF-1.7\nstream\n\xff\xd8").is_empty());
        let mut pdf = image(300, "/DCTDecode", "4", b"\xff\xd8\xff\xd9");
        assert_eq!(jpeg_images(&pdf).len(), 1);
        pdf.extend(b"trailer <</Encrypt 9 0 R>>");
        assert!(jpeg_images(&pdf).is_empty());
    }
}
