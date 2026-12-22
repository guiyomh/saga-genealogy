//! Port of gramps/plugins/lib/libhtmlbackend.py.

use std::path::Path;

use saga_model::styledtexttagtype::StyleValue;

use super::libhtml::{Html, xml_lang};
use crate::docgen::docbackend::{
    BOLD, Backend, DocBackend, DocBackendError, FONTCOLOR, FONTFACE, FONTSIZE, HIGHLIGHT, ITALIC,
    LINK, Markup, STRIKETHROUGH, SUBSCRIPT, SUPERSCRIPT, UNDERLINE,
};
use crate::tr;

/// `process_spaces(intext, format)`: for preformatted text (`format == 1`), the leading spaces become alternating non-breaking and ordinary spaces, and so do runs of spaces after the first significant character; flowed text is unchanged. Returns the text and the number of its significant characters (outside XML tags, not spaces).
pub fn process_spaces(intext: &str, format: i64) -> (String, usize) {
    #[derive(PartialEq)]
    enum State {
        Normal,
        Space,
        Nbsp,
        Xml,
        SpaceHold,
    }
    let mut sigcount = 0;
    let mut state = State::Normal;
    let mut outtext = String::new();
    if format == 1 {
        for ch in intext.chars() {
            match state {
                State::Normal => {
                    if ch == ' ' {
                        if sigcount == 0 {
                            state = State::Nbsp;
                            outtext.push_str("&nbsp;");
                        } else {
                            state = State::SpaceHold;
                        }
                    } else if ch == '<' {
                        state = State::Xml;
                        outtext.push(ch);
                    } else {
                        sigcount += 1;
                        outtext.push(ch);
                    }
                }
                State::Space => {
                    if ch == ' ' {
                        state = State::Nbsp;
                        outtext.push_str("&nbsp;");
                    } else if ch == '<' {
                        state = State::Xml;
                        outtext.push(ch);
                    } else {
                        sigcount += 1;
                        state = State::Normal;
                        outtext.push(ch);
                    }
                }
                State::Nbsp => {
                    if ch == ' ' {
                        state = State::Space;
                    } else if ch == '<' {
                        state = State::Xml;
                    } else {
                        sigcount += 1;
                        state = State::Normal;
                    }
                    outtext.push(ch);
                }
                State::Xml => {
                    if ch == '>' {
                        state = State::Normal;
                    }
                    outtext.push(ch);
                }
                State::SpaceHold => {
                    if ch == ' ' {
                        outtext.push_str(" &nbsp;");
                        state = State::Normal;
                    } else if ch == '<' {
                        outtext.push(' ');
                        outtext.push(ch);
                        state = State::Xml;
                    } else {
                        outtext.push(' ');
                        outtext.push(ch);
                        sigcount += 1;
                        state = State::Normal;
                    }
                }
            }
        }
    } else {
        for ch in intext.chars() {
            if ch == '<' && state == State::Normal {
                state = State::Xml;
                outtext.push(ch);
            } else if ch == '>' && state == State::Xml {
                state = State::Normal;
                outtext.push(ch);
            } else if state == State::Xml {
                outtext.push(ch);
            } else {
                sigcount += 1;
                outtext.push(ch);
            }
        }
    }
    (outtext, sigcount)
}

/// `escape` of `xml.sax.saxutils`: `&`, `<` and `>`.
pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('>', "&gt;")
        .replace('<', "&lt;")
}

/// `HtmlBackend.SUPPORTED_MARKUP`.
const SUPPORTED_MARKUP: [i32; 11] = [
    BOLD,
    ITALIC,
    UNDERLINE,
    FONTFACE,
    FONTSIZE,
    FONTCOLOR,
    HIGHLIGHT,
    SUPERSCRIPT,
    LINK,
    STRIKETHROUGH,
    SUBSCRIPT,
];

/// `STYLETAG_TO_PROPERTY`.
fn styletag_to_property(tagtype: i32, value: &str) -> Option<String> {
    Some(match tagtype {
        FONTCOLOR => format!("color:{value};"),
        HIGHLIGHT => format!("background-color:{value};"),
        FONTFACE => format!("font-family:'{value}';"),
        FONTSIZE => format!("font-size:{value}px;"),
        _ => return None,
    })
}

/// `build_link(prop, handle, obj_class)`: a link to an object of the database, or none.
pub type BuildLink = Box<dyn Fn(&str, &str, &str) -> Option<String>>;

/// `HtmlBackend`: a backend for HTML pages. Contrary to other backends it writes to an [`Html`] page, written out on close.
pub struct HtmlBackend {
    base: DocBackend,
    /// `html_page`; its head and body are reached with [`HtmlBackend::html_header`] and [`HtmlBackend::html_body`].
    pub html_page: Option<Html>,
    subdir: Option<String>,
    pub title: Option<String>,
    pub build_link: Option<BuildLink>,
    /// The locale name `xml_lang` reads, such as `en_US.UTF-8` (Gramps' `GRAMPS_LOCALE.lang`).
    pub lang: String,
}

impl std::fmt::Debug for HtmlBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HtmlBackend")
            .field("filename", &self.base.filename)
            .field("subdir", &self.subdir)
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl HtmlBackend {
    /// `HtmlBackend(filename=None)`.
    pub fn new(filename: Option<&str>) -> Self {
        HtmlBackend {
            base: DocBackend::new(filename),
            html_page: None,
            subdir: None,
            title: None,
            build_link: None,
            lang: "en_US.UTF-8".to_owned(),
        }
    }

    /// `set_title`.
    pub fn set_title(&mut self, title: &str) {
        self.title = Some(title.to_owned());
    }

    /// `getf`.
    pub fn getf(&self) -> String {
        self.base.filename.clone().unwrap_or_default()
    }

    /// `html_header`.
    pub fn html_header(&mut self) -> Option<&mut Html> {
        self.html_page.as_mut()?.child_mut("head")
    }

    /// `html_body`.
    pub fn html_body(&mut self) -> Option<&mut Html> {
        self.html_page.as_mut()?.child_mut("body")
    }

    /// `open()`: the file, the data directory beside it, and the page.
    pub fn open(&mut self) -> Result<(), DocBackendError> {
        // Gramps catches the `DocBackendError` with a bare `except:` and raises a `ReportError` with this message only.
        if Backend::open(self).is_err() {
            return Err(DocBackendError(tr("Could not create %s").replacen(
                "%s",
                &self.getf(),
                1,
            )));
        }
        let datadir = self.datadirfull();
        if !Path::new(&datadir).is_dir()
            && let Err(msg) = std::fs::create_dir(&datadir)
        {
            return Err(DocBackendError(format!(
                "{}\n{msg}",
                tr("Could not create %s").replacen("%s", &datadir, 1)
            )));
        }
        self.html_page = Some(Html::page(
            self.title.as_deref(),
            "utf-8",
            &xml_lang(&self.lang),
            true,
            false,
            None,
        ));
        Ok(())
    }

    /// `write(obj)`: an item added to the body.
    pub fn write(&mut self, obj: impl Into<super::libhtml::Item>) {
        if let Some(body) = self.html_body() {
            body.add(obj);
        }
    }

    /// `close()`: the page written out, one line per string, indented by two spaces.
    pub fn close(&mut self) -> std::io::Result<()> {
        let mut lines = Vec::new();
        if let Some(page) = &self.html_page {
            page.write(&mut |s: &str| lines.push(format!("{s}\n")), "  ", "");
        }
        for line in &lines {
            self.write_str(line)?;
        }
        Backend::close(self)
    }

    /// `datadir()`: the directory of the extra files, named after the file.
    pub fn datadir(&self) -> String {
        self.subdir.clone().unwrap_or_default()
    }

    /// `datadirfull()`: its full path.
    pub fn datadirfull(&self) -> String {
        let filename = self.getf();
        let dir = Path::new(&filename)
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        join(&dir, &self.datadir())
    }
}

/// `os.path.join(a, b)` for two relative-or-absolute parts.
pub fn join(a: &str, b: &str) -> String {
    if a.is_empty() || b.starts_with('/') {
        b.to_owned()
    } else if a.ends_with('/') {
        format!("{a}{b}")
    } else {
        format!("{a}/{b}")
    }
}

/// `os.path.basename`.
pub fn basename(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Backend for HtmlBackend {
    fn backend(&self) -> &DocBackend {
        &self.base
    }
    fn backend_mut(&mut self) -> &mut DocBackend {
        &mut self.base
    }

    fn supported_markup(&self) -> &'static [i32] {
        &SUPPORTED_MARKUP
    }

    fn styletag_markup(&self, tag: i32) -> Option<Markup> {
        let (a, b) = match tag {
            BOLD => ("<strong>", "</strong>"),
            ITALIC => ("<em>", "</em>"),
            UNDERLINE => ("<span style=\"text-decoration:underline;\">", "</span>"),
            SUPERSCRIPT => ("<sup>", "</sup>"),
            STRIKETHROUGH => ("<s>", "</s>"),
            SUBSCRIPT => ("<sub>", "</sub>"),
            _ => return None,
        };
        Some((a.to_owned(), b.to_owned()))
    }

    fn escape_func(&self) -> fn(&str) -> String {
        escape
    }

    /// `_create_xmltag`: the `span` of the styles with a value.
    fn create_xmltag(&self, tagtype: i32, value: Option<&StyleValue>) -> Option<Markup> {
        if !SUPPORTED_MARKUP.contains(&tagtype) {
            return None;
        }
        let text = match value {
            Some(StyleValue::Str(s)) => s.clone(),
            Some(StyleValue::Int(i)) => i.to_string(),
            Some(StyleValue::Bool(b)) => if *b { "True" } else { "False" }.to_owned(),
            None => "None".to_owned(),
        };
        let value = match tagtype {
            LINK => return self.format_link(&text),
            // Fonts can have strange symbols in them: ' is escaped.
            FONTFACE => match value {
                Some(StyleValue::Str(s)) if !s.is_empty() => s.replace('\'', "\\'"),
                _ => String::new(),
            },
            _ => text,
        };
        Some((
            format!(
                "<span style=\"{}\">",
                styletag_to_property(tagtype, &value)?
            ),
            "</span>".to_owned(),
        ))
    }

    /// `_checkfilename`: `.htm` added to a name without extension; the data directory is the name without its extension.
    fn checkfilename(&mut self) {
        let filename = self.getf();
        let fparts: Vec<&str> = basename(&filename).split('.').collect();
        let last = fparts.last().copied().unwrap_or("");
        if fparts.len() < 2 && !(last == "html" || last == "htm" || last == "php") {
            self.base.filename = Some(format!("{filename}.htm"));
        }
        let filename = self.getf();
        let fparts: Vec<&str> = basename(&filename).split('.').collect();
        self.subdir = Some(fparts[..fparts.len() - 1].join("."));
    }

    /// `format_link`: a link, or the underline of a `gramps://` link that cannot be built.
    fn format_link(&self, value: &str) -> Option<Markup> {
        let mut value = value.to_owned();
        if let Some(rest) = value.strip_prefix("gramps://") {
            let Some(build_link) = &self.build_link else {
                return self.styletag_markup(UNDERLINE);
            };
            let parts: Vec<&str> = rest.splitn(3, '/').collect();
            let [obj_class, prop, handle] = parts[..] else {
                return self.styletag_markup(UNDERLINE);
            };
            if prop == "handle" || prop == "gramps_id" {
                match build_link(prop, handle, obj_class) {
                    Some(link) if !link.is_empty() => value = link,
                    _ => return self.styletag_markup(UNDERLINE),
                }
            } else {
                return self.styletag_markup(UNDERLINE);
            }
        }
        Some((
            format!("<a href=\"{}\">", escape(&value)),
            "</a>".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_spaces_preformatted() {
        assert_eq!(
            process_spaces("  a  b", 1),
            ("&nbsp; a &nbsp;b".to_owned(), 2)
        );
        assert_eq!(process_spaces("  a  b", 0), ("  a  b".to_owned(), 6));
    }

    #[test]
    fn a_name_without_extension_gets_htm() {
        let mut b = HtmlBackend::new(Some("/tmp/x/report"));
        b.checkfilename();
        assert_eq!(b.getf(), "/tmp/x/report.htm");
        assert_eq!(b.datadirfull(), "/tmp/x/report");
    }
}
