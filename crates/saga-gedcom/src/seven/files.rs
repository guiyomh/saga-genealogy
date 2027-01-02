//! The files of the images: their address as GEDCOM 7.0 writes it, and how big they are.

use std::fmt::Write as _;
use std::io::{Read as _, Seek as _, SeekFrom};

/// Whether the path is the address of a site.
fn is_web(path: &str) -> bool {
    path.contains("://")
}

/// The path of a file as 7.0 writes it: the address of a file of this computer, or a relative one.
pub(super) fn to_address(path: &str) -> String {
    if is_web(path) {
        return path.to_owned();
    }
    let bytes = path.as_bytes();
    let has_drive = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let windows = has_drive || path.starts_with("\\\\");
    let path = if windows {
        path.replace('\\', "/")
    } else {
        path.to_owned()
    };
    let mut address = match path.as_bytes() {
        [b'/', b'/', ..] if windows => "file:".to_owned(),
        [b'/', ..] => "file://".to_owned(),
        _ if has_drive => "file:///".to_owned(),
        _ => String::new(),
    };
    let is_relative = address.is_empty();
    for byte in path.bytes() {
        let is_plain = byte.is_ascii_alphanumeric() || b"/-._~!$&'()*+,;=@".contains(&byte);
        if is_plain || (byte == b':' && !is_relative) {
            address.push(char::from(byte));
        } else {
            let _ = write!(address, "%{byte:02X}");
        }
    }
    address
}

/// The path that an address of a file says; that of a site stays as it is.
pub(super) fn from_address(address: &str) -> String {
    // "file:/a" is the short form of "file:///a".
    let short = address.strip_prefix("file:");
    let short = short.filter(|path| path.starts_with('/') && !path.starts_with("//"));
    let path = match address.strip_prefix("file://").or(short) {
        Some(path) => path
            .strip_prefix("localhost/")
            .map_or_else(|| path.to_owned(), |path| format!("/{path}")),
        None if is_web(address) => return address.to_owned(),
        None => address.to_owned(),
    };
    let path = decoded(&path).unwrap_or(path);
    let bytes = path.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        return path[1..].to_owned();
    }
    // The name of a computer of the network comes first.
    if address.starts_with("file://") && !path.starts_with('/') {
        return format!("//{path}");
    }
    path
}

fn decoded(text: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut rest = text.bytes();
    while let Some(byte) = rest.next() {
        if byte == b'%' {
            let digit = |b: Option<u8>| char::from(b?).to_digit(16);
            let (high, low) = (digit(rest.next())?, digit(rest.next())?);
            bytes.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            bytes.push(byte);
        }
    }
    String::from_utf8(bytes).ok()
}

/// How big an image is, in pixels, read from the start of its file: PNG, GIF, BMP, WebP and JPEG.
pub(crate) fn size_of(path: &str) -> Option<(u32, u32)> {
    if is_web(path) {
        return None;
    }
    // Opening a pipe would wait for someone to write in it.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut file = std::fs::File::open(path).ok()?;
    let mut head = Vec::new();
    file.by_ref().take(32).read_to_end(&mut head).ok()?;
    let small = |at: usize| {
        Some(u32::from(u16::from_le_bytes([
            *head.get(at)?,
            *head.get(at + 1)?,
        ])))
    };
    let four = |at: usize| head.get(at..at + 4)?.try_into().ok();
    let size = if head.starts_with(b"\x89PNG") {
        (u32::from_be_bytes(four(16)?), u32::from_be_bytes(four(20)?))
    } else if head.starts_with(b"GIF8") {
        (small(6)?, small(8)?)
    } else if head.starts_with(b"BM") {
        let height = i32::from_le_bytes(four(22)?);
        (u32::from_le_bytes(four(18)?), height.unsigned_abs())
    } else if head.starts_with(b"RIFF") && head.get(8..12)? == b"WEBP" {
        match head.get(12..16)? {
            b"VP8X" => {
                let three = |at: usize| Some(u32::from_le_bytes(four(at)?) & 0x00FF_FFFF);
                let low = three(24)? + 1;
                (
                    low,
                    u32::from_le_bytes([*head.get(27)?, *head.get(28)?, *head.get(29)?, 0]) + 1,
                )
            }
            b"VP8L" => {
                let bits = u32::from_le_bytes(four(21)?);
                ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1)
            }
            _ => (small(26)? & 0x3FFF, small(28)? & 0x3FFF),
        }
    } else if head.starts_with(b"\xFF\xD8") {
        jpeg_size(&mut file)?
    } else {
        return None;
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}

/// The size of a JPEG image: in the first of its parts that describes a frame.
fn jpeg_size(file: &mut std::fs::File) -> Option<(u32, u32)> {
    let mut at = 2;
    loop {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut part = [0_u8; 9];
        file.read_exact(&mut part).ok()?;
        if part[0] != 0xFF {
            return None;
        }
        let two = |i: usize| u32::from(u16::from_be_bytes([part[i], part[i + 1]]));
        match part[1] {
            0xFF => at += 1,
            0xC4 | 0xC8 | 0xCC => at += 2 + u64::from(two(2)),
            0xC0..=0xCF => return Some((two(7), two(5))),
            0xD8 | 0x01 => at += 2,
            _ => at += 2 + u64::from(two(2)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_goes_to_an_address_and_back() {
        for (path, address) in [
            ("/home/a b/é.jpg", "file:///home/a%20b/%C3%A9.jpg"),
            ("C:/a/b.png", "file:///C:/a/b.png"),
            ("images/100%.png", "images/100%25.png"),
            ("https://a.example/x?y=1", "https://a.example/x?y=1"),
        ] {
            assert_eq!(to_address(path), address);
            assert_eq!(from_address(address), path);
        }
        assert_eq!(to_address("C:\\a\\b.png"), "file:///C:/a/b.png");
        assert_eq!(to_address("\\\\nas\\b.png"), "file://nas/b.png");
        assert_eq!(from_address("file://nas/b.png"), "//nas/b.png");
        assert_eq!(from_address("file:/srv/a%20b.jpg"), "/srv/a b.jpg");
        assert_eq!(from_address("file:/C:/a/b.png"), "C:/a/b.png");
    }

    /// Without its check, this test does not end.
    #[cfg(unix)]
    #[test]
    fn a_pipe_is_not_an_image() {
        let pipe = std::env::temp_dir().join(format!("saga-pipe-{}", std::process::id()));
        let made = std::process::Command::new("mkfifo").arg(&pipe).status();
        assert!(made.unwrap().success());
        let size = size_of(&saga_model::path::text(&pipe));
        std::fs::remove_file(&pipe).unwrap();
        assert_eq!(size, None);
    }
}
