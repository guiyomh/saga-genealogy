//! Port of the file readers of gramps/plugins/lib/libgedcom.py: `BaseReader`, `UTF8Reader`, `UTF16Reader`, `AnsiReader`, `CP1252Reader`, `AnselReader`.
//!
//! Gramps wraps the binary file in a `TextIOWrapper` (`errors="replace"`, universal newlines) and reads it line by line. Here the whole file is decoded at once, with the same replacement characters, then split into lines as universal newlines split them (`\n`, `\r\n` and `\r` end a line and become `\n`).

use std::collections::HashMap;
use std::sync::LazyLock;

use super::tables::{
    ANSEL_ACOMBINERS, ANSEL_ONEBYTE, ANSEL_PRINTABLE_ASCII, ANSEL_TWOBYTE, ANSEL_USE_ASCII,
};

/// Where the readers and the lexer report problems: `GedcomParser.__add_msg(problem)`.
pub type MsgSink<'a> = dyn FnMut(&str) + 'a;

/// Decode UTF-8 as Python's `utf_8` codec does with `errors="replace"`.
pub fn decode_utf8(data: &[u8]) -> String {
    String::from_utf8_lossy(data).into_owned()
}

/// Decode UTF-16 as Python's `utf_16` codec does with `errors="replace"`: a byte order mark chooses the byte order and is dropped, little-endian without one.
pub fn decode_utf16(data: &[u8]) -> String {
    let (big, body) = match data {
        [0xFE, 0xFF, rest @ ..] => (true, rest),
        [0xFF, 0xFE, rest @ ..] => (false, rest),
        _ => (false, data),
    };
    let units = body.chunks_exact(2).map(|pair| {
        if big {
            u16::from_be_bytes([pair[0], pair[1]])
        } else {
            u16::from_le_bytes([pair[0], pair[1]])
        }
    });
    let mut text: String = char::decode_utf16(units)
        .map(|c| c.unwrap_or('\u{FFFD}'))
        .collect();
    if body.len() % 2 == 1 {
        text.push('\u{FFFD}');
    }
    text
}

/// Decode Latin-1.
pub fn decode_latin1(data: &[u8]) -> String {
    data.iter().map(|&b| char::from(b)).collect()
}

/// The characters of Windows code page 1252 from 0x80 to 0x9F; `None` for the five bytes Python's `cp1252` codec leaves undefined.
const CP1252_HIGH: [Option<char>; 32] = [
    Some('\u{20AC}'),
    None,
    Some('\u{201A}'),
    Some('\u{0192}'),
    Some('\u{201E}'),
    Some('\u{2026}'),
    Some('\u{2020}'),
    Some('\u{2021}'),
    Some('\u{02C6}'),
    Some('\u{2030}'),
    Some('\u{0160}'),
    Some('\u{2039}'),
    Some('\u{0152}'),
    None,
    Some('\u{017D}'),
    None,
    None,
    Some('\u{2018}'),
    Some('\u{2019}'),
    Some('\u{201C}'),
    Some('\u{201D}'),
    Some('\u{2022}'),
    Some('\u{2013}'),
    Some('\u{2014}'),
    Some('\u{02DC}'),
    Some('\u{2122}'),
    Some('\u{0161}'),
    Some('\u{203A}'),
    Some('\u{0153}'),
    None,
    Some('\u{017E}'),
    Some('\u{0178}'),
];

/// Decode Windows-1252 as Python's `cp1252` codec does with `errors="replace"`.
pub fn decode_cp1252(data: &[u8]) -> String {
    data.iter()
        .map(|&b| match b {
            0x80..=0x9F => CP1252_HIGH[usize::from(b - 0x80)].unwrap_or('\u{FFFD}'),
            _ => char::from(b),
        })
        .collect()
}

/// Split a text into lines as universal newlines do: each line keeps one `\n` at its end, whatever ended it.
pub fn universal_lines(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' => {
                current.push('\n');
                lines.push(std::mem::take(&mut current));
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                current.push('\n');
                lines.push(std::mem::take(&mut current));
            }
            other => current.push(other),
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// The same, on bytes.
fn universal_byte_lines(data: &[u8]) -> Vec<Vec<u8>> {
    let mut lines = Vec::new();
    let mut current = Vec::new();
    let mut i = 0;
    while i < data.len() {
        match data[i] {
            b'\n' => {
                current.push(b'\n');
                lines.push(std::mem::take(&mut current));
            }
            b'\r' => {
                if data.get(i + 1) == Some(&b'\n') {
                    i += 1;
                }
                current.push(b'\n');
                lines.push(std::mem::take(&mut current));
            }
            other => current.push(other),
        }
        i += 1;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// `STRIP_DICT`: the control characters the readers drop (all below 32 but tab, line feed and carriage return).
pub fn strip_controls(line: &str) -> String {
    line.chars()
        .filter(|&c| !(c < ' ' && c != '\t' && c != '\n' && c != '\r'))
        .collect()
}

/// `BaseReader.report_error`.
fn report_error(add_msg: &mut MsgSink<'_>, problem: &str, line: &str) {
    let line = line.trim_end_matches(['\n', '\r']);
    let prob_width = 66;
    let problem = ljust_cut(problem, prob_width);
    let text = line.replace('\n', &format!("{:<width$}", "\n", width = prob_width + 22));
    add_msg(&format!("{problem}               {text}"));
}

/// `problem.ljust(66)[0:65]`.
pub fn ljust_cut(problem: &str, width: usize) -> String {
    let padded = format!("{problem:<width$}");
    padded.chars().take(width - 1).collect()
}

/// The encodings `GedcomParser` chooses a reader for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReaderKind {
    Ansel,
    Utf8,
    Utf8Sig,
    Utf16,
    Cp1252,
    Ansi,
}

impl ReaderKind {
    /// The reader `GedcomParser.__init__` picks for the encoding of stage one.
    pub fn for_encoding(enc: &str) -> Self {
        match enc {
            "ANSEL" => ReaderKind::Ansel,
            "UTF_8_SIG" => ReaderKind::Utf8Sig,
            "UTF-8" | "UTF8" => ReaderKind::Utf8,
            "UTF-16LE" | "UTF-16BE" | "UTF16" | "UNICODE" => ReaderKind::Utf16,
            "CP1252" | "WINDOWS-1252" => ReaderKind::Cp1252,
            _ => ReaderKind::Ansi,
        }
    }
}

/// A file reader: the lines of the file, read one at a time.
#[derive(Debug, Clone)]
pub struct Reader {
    kind: ReaderKind,
    text_lines: Vec<String>,
    byte_lines: Vec<Vec<u8>>,
    next: usize,
}

impl Reader {
    /// The reader of `kind` over the whole file.
    pub fn new(kind: ReaderKind, data: &[u8]) -> Self {
        let mut reader = Reader {
            kind,
            text_lines: Vec::new(),
            byte_lines: Vec::new(),
            next: 0,
        };
        match kind {
            ReaderKind::Ansel => reader.byte_lines = universal_byte_lines(data),
            ReaderKind::Utf8 => reader.text_lines = universal_lines(&decode_utf8(data)),
            ReaderKind::Utf8Sig => {
                let body = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
                reader.text_lines = universal_lines(&decode_utf8(body));
            }
            ReaderKind::Utf16 => reader.text_lines = universal_lines(&decode_utf16(data)),
            ReaderKind::Cp1252 => reader.text_lines = universal_lines(&decode_cp1252(data)),
            ReaderKind::Ansi => reader.text_lines = universal_lines(&decode_latin1(data)),
        }
        reader
    }

    /// Every line of the file, whatever was read already. In ANSEL, the letters beyond ASCII are not decoded: this is for the words of the format.
    pub(crate) fn lines(&self) -> impl Iterator<Item = String> + '_ {
        let bytes = self.byte_lines.iter();
        let bytes = bytes.map(|line| strip_controls(&String::from_utf8_lossy(line)));
        bytes.chain(self.text_lines.iter().map(|line| strip_controls(line)))
    }

    /// `readline`: the next line, `""` at the end of the file.
    pub fn readline(&mut self, add_msg: &mut MsgSink<'_>) -> String {
        let i = self.next;
        self.next += 1;
        if self.kind == ReaderKind::Ansel {
            return match self.byte_lines.get(i) {
                Some(bytes) => ansel_to_unicode(bytes, add_msg),
                None => String::new(),
            };
        }
        let Some(line) = self.text_lines.get(i) else {
            return String::new();
        };
        if self.kind == ReaderKind::Ansi && line.chars().any(|c| ('\x7f'..'\u{9f}').contains(&c)) {
            report_error(
                add_msg,
                "DEL or C1 control chars in line did you mean CHAR cp1252??",
                line,
            );
        }
        strip_controls(line)
    }
}

struct AnselMaps {
    onebyte: HashMap<u8, &'static str>,
    acombiners: HashMap<u8, &'static str>,
    twobyte: HashMap<[u8; 2], &'static str>,
}

static ANSEL: LazyLock<AnselMaps> = LazyLock::new(|| AnselMaps {
    onebyte: ANSEL_ONEBYTE.iter().map(|(k, v)| (k[0], *v)).collect(),
    acombiners: ANSEL_ACOMBINERS.iter().map(|(k, v)| (k[0], *v)).collect(),
    twobyte: ANSEL_TWOBYTE
        .iter()
        .map(|(k, v)| ([k[0], k[1]], *v))
        .collect(),
});

/// `AnselReader.__ansel_to_unicode`.
fn ansel_to_unicode(mut text: &[u8], add_msg: &mut MsgSink<'_>) -> String {
    let maps = &*ANSEL;
    let mut buff = String::new();
    let mut error = String::new();
    while let Some(&first) = text.first() {
        let head: String;
        if first < 128 {
            if ANSEL_USE_ASCII.contains(&char::from(first)) {
                head = char::from(first).to_string();
            } else {
                error += &format!(" ({first:#X})").replace("0x", "0X");
                head = " ".into();
            }
            text = &text[1..];
        } else if let Some(two) = text.get(0..2).and_then(|t| maps.twobyte.get(&[t[0], t[1]])) {
            head = (*two).to_owned();
            text = &text[2..];
        } else if let Some(one) = maps.onebyte.get(&first) {
            head = (*one).to_owned();
            text = &text[1..];
        } else if let Some(cmb) = maps.acombiners.get(&first) {
            text = &text[1..];
            // `text[0]` on an empty text raises IndexError in Gramps; only a combining mark at the very end of the file, without a line end, reaches it.
            let Some(&next_byte) = text.first() else {
                break;
            };
            if next_byte < 128 && ANSEL_PRINTABLE_ASCII.contains(&char::from(next_byte)) {
                text = &text[1..];
                head = format!("{}{cmb}", char::from(next_byte));
            } else {
                error += &format!(" ({next_byte:#X})").replace("0x", "0X");
                continue;
            }
        } else {
            error += &format!(" ({first:#X})").replace("0x", "0X");
            head = "\u{FFFD}".into();
            text = &text[1..];
        }
        buff.push_str(&head);
    }
    if !error.is_empty() {
        report_error(
            add_msg,
            &crate::tr("Illegal character%s").replacen("%s", &error, 1),
            &buff,
        );
    }
    buff
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn universal_newlines() {
        assert_eq!(
            universal_lines("a\r\nb\rc\nd"),
            vec!["a\n", "b\n", "c\n", "d"]
        );
    }

    #[test]
    fn ansel_combines_after_the_letter() {
        let mut msgs = Vec::new();
        let mut sink = |m: &str| msgs.push(m.to_owned());
        assert_eq!(ansel_to_unicode(b"\xe2e\n", &mut sink), "\u{e9}\n");
        assert_eq!(ansel_to_unicode(b"a\x01b", &mut sink), "a b");
        assert_eq!(msgs.len(), 1);
        assert!(msgs[0].starts_with("Illegal character (0X1)"));
    }

    #[test]
    fn cp1252_undefined_bytes_are_replaced() {
        assert_eq!(decode_cp1252(b"\x80\x81"), "\u{20AC}\u{FFFD}");
    }
}
