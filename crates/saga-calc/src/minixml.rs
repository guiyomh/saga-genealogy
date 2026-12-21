//! A small XML reader for the preference files of `saga-calc` (`place_formats.xml`, `custom_filters.xml`): the start and end tags of a document with their attributes, as the SAX parser Gramps uses gives them to its handlers. Text, comments, processing instructions and the document type declaration are skipped. It is not a port of a Gramps file: Gramps uses Python's `xml.sax` and `xml.dom.minidom`.

/// An error of a document that is not well formed, as `SAXParseException`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlError(pub String);

impl std::fmt::Display for XmlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for XmlError {}

/// A tag of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// `startElement(tag, attrs)`; an empty element gives a start and an end.
    Start(String, Vec<(String, String)>),
    /// `endElement(tag)`.
    End(String),
}

/// The tags of `text` in document order, up to the first error: the events before it, then the error, as a SAX handler receives them before the parser raises.
pub fn events(text: &str) -> (Vec<Event>, Option<XmlError>) {
    let mut out = Vec::new();
    let mut stack: Vec<String> = Vec::new();
    let mut rest = text;
    let mut seen_root = false;
    loop {
        let Some(pos) = rest.find('<') else {
            if !rest.trim().is_empty() && stack.is_empty() {
                return (
                    out,
                    Some(XmlError("junk after document element".to_owned())),
                );
            }
            break;
        };
        if stack.is_empty() && !rest[..pos].trim().is_empty() {
            return (out, Some(XmlError("syntax error".to_owned())));
        }
        let after = &rest[pos + 1..];
        if let Some(body) = after.strip_prefix("!--") {
            let Some(end) = body.find("-->") else {
                return (out, Some(XmlError("unclosed comment".to_owned())));
            };
            rest = &body[end + 3..];
            continue;
        }
        if after.starts_with('?') {
            let Some(end) = after.find("?>") else {
                return (
                    out,
                    Some(XmlError("unclosed processing instruction".to_owned())),
                );
            };
            rest = &after[end + 2..];
            continue;
        }
        if let Some(body) = after.strip_prefix("![CDATA[") {
            let Some(end) = body.find("]]>") else {
                return (out, Some(XmlError("unclosed CDATA section".to_owned())));
            };
            rest = &body[end + 3..];
            continue;
        }
        if after.starts_with('!') {
            let Some(end) = after.find('>') else {
                return (out, Some(XmlError("unclosed declaration".to_owned())));
            };
            rest = &after[end + 1..];
            continue;
        }
        let Some(end) = tag_end(after) else {
            return (out, Some(XmlError("unclosed token".to_owned())));
        };
        let inner = &after[..end];
        rest = &after[end + 1..];
        if let Some(name) = inner.strip_prefix('/') {
            let name = name.trim();
            match stack.pop() {
                Some(open) if open == name => out.push(Event::End(name.to_owned())),
                _ => return (out, Some(XmlError("mismatched tag".to_owned()))),
            }
            continue;
        }
        let empty = inner.ends_with('/');
        let inner = inner.trim_end_matches('/');
        let name_end = inner
            .find(|c: char| c.is_whitespace())
            .unwrap_or(inner.len());
        let name = &inner[..name_end];
        if name.is_empty() {
            return (
                out,
                Some(XmlError("not well-formed (invalid token)".to_owned())),
            );
        }
        if stack.is_empty() && seen_root {
            return (
                out,
                Some(XmlError("junk after document element".to_owned())),
            );
        }
        let attrs = match parse_attrs(&inner[name_end..]) {
            Ok(attrs) => attrs,
            Err(err) => return (out, Some(err)),
        };
        seen_root = true;
        out.push(Event::Start(name.to_owned(), attrs));
        if empty {
            out.push(Event::End(name.to_owned()));
        } else {
            stack.push(name.to_owned());
        }
    }
    if !stack.is_empty() || !seen_root {
        let msg = if seen_root {
            "unclosed token"
        } else {
            "no element found"
        };
        return (out, Some(XmlError(msg.to_owned())));
    }
    (out, None)
}

/// The position of the `>` that ends a tag, past quoted attribute values.
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, '>') => return Some(i),
            _ => {}
        }
    }
    None
}

/// `name="value"` pairs, the values unescaped and their white space normalised as an XML parser does.
pub fn parse_attrs(text: &str) -> Result<Vec<(String, String)>, XmlError> {
    let bad = || XmlError(format!("not well-formed: {text}"));
    let mut attrs: Vec<(String, String)> = Vec::new();
    let mut rest = text.trim_start();
    while !rest.is_empty() {
        let eq = rest.find('=').ok_or_else(bad)?;
        let name = rest[..eq].trim().to_owned();
        let value_part = rest[eq + 1..].trim_start();
        let quote = value_part.chars().next().ok_or_else(bad)?;
        if quote != '"' && quote != '\'' {
            return Err(bad());
        }
        let close = value_part[1..].find(quote).ok_or_else(bad)?;
        let raw = &value_part[1..1 + close];
        if name.is_empty() || attrs.iter().any(|(n, _)| *n == name) {
            return Err(bad());
        }
        attrs.push((name, unescape(raw).ok_or_else(bad)?));
        rest = value_part[close + 2..].trim_start();
    }
    Ok(attrs)
}

/// Entity and character references; a literal tab or line end is a space.
pub fn unescape(raw: &str) -> Option<String> {
    let raw = raw.replace("\r\n", "\n");
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(c) = chars.next() {
        match c {
            '&' => {
                let mut name = String::new();
                loop {
                    let n = chars.next()?;
                    if n == ';' {
                        break;
                    }
                    name.push(n);
                }
                let ch = match name.as_str() {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    _ => {
                        let code = if let Some(hex) = name.strip_prefix("#x") {
                            u32::from_str_radix(hex, 16).ok()?
                        } else {
                            name.strip_prefix('#')?.parse().ok()?
                        };
                        char::from_u32(code)?
                    }
                };
                out.push(ch);
            }
            '\t' | '\n' | '\r' => out.push(' '),
            '<' => return None,
            _ => out.push(c),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events_of_a_document() {
        let (events, err) = events(
            "<?xml version=\"1.0\"?>\n<!-- c --><a x=\"1 &amp; 2\"><b/><c y='&lt;'></c></a>\n",
        );
        assert_eq!(err, None);
        assert_eq!(
            events,
            vec![
                Event::Start("a".into(), vec![("x".into(), "1 & 2".into())]),
                Event::Start("b".into(), vec![]),
                Event::End("b".into()),
                Event::Start("c".into(), vec![("y".into(), "<".into())]),
                Event::End("c".into()),
                Event::End("a".into()),
            ]
        );
    }

    #[test]
    fn events_stop_at_the_first_error() {
        let (events, err) = events("<a><b></c></a>");
        assert_eq!(events.len(), 2);
        assert!(err.is_some());
        assert!(super::events("").1.is_some());
        assert!(super::events("<a/><b/>").1.is_some());
    }
}
