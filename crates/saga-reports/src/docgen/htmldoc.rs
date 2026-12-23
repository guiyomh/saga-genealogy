//! Port of gramps/plugins/docgen/htmldoc.py.
//!
//! The HTML file is Gramps' own: the same head, the same elements, classes and ids for paragraphs, headings, tables, cells, notes, links and images, and the same style sheet built from the report's (`sagatextdoc.css`, Gramps' `grampstextdoc.css`). Saga differs in what it writes beside it and in what names the program (`port/notes.md`, M8):
//! - the style sheet chosen with the `css` option is Saga's own ([`SAGA_CSS`], `data/saga-report.css`), written as `sagahtml.css` for any non-empty value (Gramps copies the chosen file of its data directory, when it exists); an empty value links no style sheet, as in Gramps;
//! - no `favicon.ico` is written (Gramps copies its own icon); the link to it stays;
//! - the generator meta names Saga and its version, and the files and ids Gramps names after itself are named after Saga (`grampstextdoc`, `grampshtml.css`, `grampsheading`, `grampsstylednote`);
//! - an image is copied as is under the name Gramps gives it, unless the caller gives an image writer ([`HtmlDoc::set_image_writer`]) that resizes it to JPEG as Gramps' `resize_to_jpeg` does.

use std::path::Path;

use saga_model::styledtext::StyledText;
use saga_model::styledtexttag::StyledTextTag;

use super::basedoc::{BaseDoc, Doc};
use super::docbackend::Backend;
use super::paperstyle::PaperStyle;
use super::paragraphstyle::ParagraphStyle;
use super::stylesheet::StyleSheet;
use super::tablestyle::TableStyle;
use super::textdoc::{Crop, IndexMark, TextDoc};
use crate::libs::libhtml::{Html, Item, Kw};
use crate::libs::libhtmlbackend::{HtmlBackend, basename, join, process_spaces};
use crate::tr;

/// `_TEXTDOCSCREEN`: the style sheet built from the report's styles.
pub const TEXTDOCSCREEN: &str = "sagatextdoc.css";
/// `_HTMLSCREEN`: the style sheet chosen with the `css` option.
pub const HTMLSCREEN: &str = "sagahtml.css";

/// Saga's style sheet for HTML reports, written as [`HTMLSCREEN`].
pub const SAGA_CSS: &str = include_str!("../../data/saga-report.css");

/// The program the generator meta names (Gramps' `PROGRAM_NAME`).
pub const PROGRAM_NAME: &str = "Saga";
/// Its version (Gramps' `VERSION`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Writes an image for the report: `(source, destination, width, height, crop)`, as Gramps' `resize_to_jpeg`.
pub type ImageWriter = Box<dyn Fn(&Path, &Path, u32, u32, Option<Crop>) -> std::io::Result<()>>;

/// `re.sub(URL_PATTERN, _CLICKABLE, text)`: every URL of `text` made a link. `URL_PATTERN` (`textdoc.py`) is matched by hand: a scheme `http:`, `https:` or `mailto:`, an optional `//` and host, a path, an optional query and an optional fragment.
pub fn make_clickable(text: &str) -> String {
    let b = text.as_bytes();
    let n = b.len();
    let span = |mut j: usize, stop: &[u8]| {
        while j < n && !stop.contains(&b[j]) {
            j += 1;
        }
        j
    };
    let mut out = String::new();
    let mut i = 0;
    let mut last = 0;
    while i < n {
        let rest = &b[i..];
        let scheme = if rest.starts_with(b"https:") {
            6
        } else if rest.starts_with(b"http:") {
            5
        } else if rest.starts_with(b"mailto:") {
            7
        } else {
            0
        };
        if scheme == 0 {
            i += 1;
            continue;
        }
        let mut j = i + scheme;
        if b[j..].starts_with(b"//") {
            j = span(j + 2, b" /?#\"");
        }
        j = span(j, b" ?#\"");
        if j < n && b[j] == b'?' {
            j = span(j + 1, b" #\"");
        }
        if j < n && b[j] == b'#' {
            j = span(j + 1, b" \"");
        }
        let url = &text[i..j];
        out.push_str(&text[last..i]);
        out.push_str(&format!("<a href=\"{url}\">{url}</a>"));
        i = j;
        last = j;
    }
    out.push_str(&text[last..]);
    out
}

/// `HtmlDoc`: the text document written in HTML, on an [`HtmlBackend`].
///
/// The ids of the `div`s it writes: `sagatextdoc` (the whole report), `sagaheading` (a heading of low level), `sagastylednote` (a styled note, in paragraphs). The report's styles become CSS classes, without their colour and font face.
pub struct HtmlDoc {
    base: BaseDoc,
    pub style_declaration: String,
    /// `htmllist`: the elements being written, the body first.
    htmllist: Vec<Html>,
    backend: Option<HtmlBackend>,
    pub css_filename: String,
    pub warn_dir: bool,
    col: usize,
    tbl: Option<TableStyle>,
    empty: i32,
    pub title: String,
    /// -1: not written, 0: being written, 1: written.
    title_written: i32,
    link_attrs: Vec<(String, String)>,
    /// `th` for the cells of the first row of a table.
    pub use_table_headers: bool,
    first_row: bool,
    /// The locale name the page's language is taken from (`GRAMPS_LOCALE.lang`).
    lang: String,
    image_writer: Option<ImageWriter>,
    /// What Gramps logs as warnings: the images that could not be written.
    pub warnings: Vec<String>,
}

impl std::fmt::Debug for HtmlDoc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HtmlDoc")
            .field("backend", &self.backend)
            .field("css_filename", &self.css_filename)
            .finish_non_exhaustive()
    }
}

impl HtmlDoc {
    /// `HtmlDoc(styles, paper_style)`: the paper is not kept.
    pub fn new(styles: &StyleSheet, _paper_style: Option<PaperStyle>) -> Self {
        HtmlDoc {
            base: BaseDoc::new(styles, None),
            style_declaration: String::new(),
            htmllist: Vec::new(),
            backend: None,
            css_filename: String::new(),
            warn_dir: true,
            col: 0,
            tbl: None,
            empty: 1,
            title: String::new(),
            title_written: -1,
            link_attrs: Vec::new(),
            use_table_headers: false,
            first_row: true,
            lang: "en_US.UTF-8".to_owned(),
            image_writer: None,
            warnings: Vec::new(),
        }
    }

    /// `set_css_filename`: kept when it names a file.
    pub fn set_css_filename(&mut self, css_filename: &str) {
        self.css_filename = if !css_filename.is_empty() && !basename(css_filename).is_empty() {
            css_filename.to_owned()
        } else {
            String::new()
        };
    }

    /// The locale name of the page's language, such as `fr_FR.UTF-8`; `en_US.UTF-8` by default.
    pub fn set_lang(&mut self, lang: &str) {
        self.lang = lang.to_owned();
    }

    /// The function that writes the report's copy of an image, resized to JPEG in Gramps; by default the file is copied as is.
    pub fn set_image_writer(&mut self, writer: ImageWriter) {
        self.image_writer = Some(writer);
    }

    /// `set_link_attrs`: attributes added to the links of `start_link`, such as `[("class", "…")]`.
    pub fn set_link_attrs(&mut self, attrs: &[(&str, &str)]) {
        self.link_attrs = attrs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
    }

    /// The backend, once the document is open.
    pub fn backend(&self) -> Option<&HtmlBackend> {
        self.backend.as_ref()
    }

    fn backend_mut(&mut self) -> &mut HtmlBackend {
        self.backend.as_mut().expect("the document is open")
    }

    /// `htmllist[-1] += value`.
    fn add_to_top(&mut self, value: impl Into<Item>) {
        if let Some(top) = self.htmllist.last_mut() {
            top.add(value);
        }
    }

    /// `build_header`: the generator meta and the links of the icon and the style sheets.
    fn build_header(&mut self) {
        let meta1 = format!("name=\"generator\" content=\"{PROGRAM_NAME} {VERSION}\"");
        let meta = Html::new("meta", Vec::new(), &[("attr", meta1.into())]);
        self.build_style_declaration("sagatextdoc");
        let datadir = self.backend_mut().datadir();
        let fname1 = format!("{datadir}/favicon.ico");
        let fname2 = format!("{datadir}/{TEXTDOCSCREEN}");
        let fname3 = format!("{datadir}/{HTMLSCREEN}");
        let mut links = Html::el(
            "link",
            &[
                ("rel", "shortcut icon"),
                ("href", &fname1),
                ("type", "image/x-icon"),
            ],
        );
        let stylesheet = |href: &str| {
            Html::new(
                "link",
                Vec::new(),
                &[
                    ("rel", "stylesheet".into()),
                    ("href", href.into()),
                    ("type", "text/css".into()),
                    ("media", "screen".into()),
                    ("indent", false.into()),
                ],
            )
        };
        links.add(stylesheet(&fname2));
        if !self.css_filename.is_empty() {
            links.add(stylesheet(&fname3));
        }
        if let Some(header) = self.backend_mut().html_header() {
            header.add_all(vec![meta.into(), links.into()]);
        }
    }

    /// `build_style_declaration(id)`: the report's cell and paragraph styles as CSS rules of the element `id`.
    pub fn build_style_declaration(&mut self, id: &str) {
        let styles = self.get_style_sheet();
        let border = |on: i64| {
            if on != 0 {
                "thin solid #000000"
            } else {
                "none"
            }
        };
        let mut text = Vec::new();
        let mut names = styles.get_cell_style_names();
        names.sort();
        for sname in names {
            let style = styles.get_cell_style(&sname).unwrap_or_default();
            let pad = format!("{:.3}cm", style.get_padding());
            text.push(format!(
                "#{id} .{sname} {{\n\tpadding: {pad} {pad} {pad} {pad};\n\tborder-top:{}; border-bottom:{};\n\tborder-left:{}; border-right:{};\n}}",
                border(style.get_top_border()),
                border(style.get_bottom_border()),
                border(style.get_left_border()),
                border(style.get_right_border()),
            ));
        }
        let mut names = styles.get_paragraph_style_names();
        names.sort();
        for style_name in names {
            let style = styles.get_paragraph_style(&style_name).unwrap_or_default();
            let font = style.get_font();
            let italic = if font.get_italic() != 0 {
                "font-style:italic; "
            } else {
                ""
            };
            let bold = if font.get_bold() != 0 {
                "font-weight:bold; "
            } else {
                ""
            };
            text.push(format!(
                "#{id} .{style_name} {{\n\tfont-size: {}pt;\n\ttext-align: {}; text-indent: {:.2}cm;\n\tmargin-right: {:.2}cm; margin-left: {:.2}cm;\n\tmargin-top: {:.2}cm; margin-bottom: {:.2}cm;\n\tborder-top:{}; border-bottom:{};\n\tborder-left:{}; border-right:{};\n\t{italic}{bold}\n}}",
                font.get_size().trunc() as i64,
                style.get_alignment_text(),
                style.get_first_indent(),
                style.get_right_margin(),
                style.get_left_margin(),
                style.get_top_margin(),
                style.get_bottom_margin(),
                border(style.get_top_border()),
                border(style.get_bottom_border()),
                border(style.get_left_border()),
                border(style.get_right_border()),
            ));
        }
        self.style_declaration = text.join("\n");
    }

    /// `copy_file(from_fname, to_fname, to_dir)`: a file copied into the data directory.
    pub fn copy_file(
        &mut self,
        from_fname: &str,
        to_fname: &str,
        to_dir: &str,
    ) -> std::io::Result<()> {
        let dest = join(&join(&self.backend_mut().datadirfull(), to_dir), to_fname);
        if let Some(destdir) = Path::new(&dest).parent()
            && !destdir.is_dir()
        {
            std::fs::create_dir_all(destdir)?;
        }
        if from_fname != dest {
            std::fs::copy(from_fname, &dest)?;
        } else if self.warn_dir {
            self.warn_dir = false;
            return Err(std::io::Error::other(format!(
                "{}\n{}",
                tr("Possible destination error"),
                tr(
                    "You appear to have set your target directory to a directory used for data storage. This could create problems with file management. It is recommended that you consider using a different directory to store your generated web pages."
                )
            )));
        }
        Ok(())
    }

    /// `write_support_files`: the report's styles, and Saga's style sheet when one is chosen.
    fn write_support_files(&mut self) -> std::io::Result<()> {
        let datadir = self.backend_mut().datadirfull();
        std::fs::write(join(&datadir, TEXTDOCSCREEN), &self.style_declaration)?;
        if !self.css_filename.is_empty() {
            std::fs::write(join(&datadir, HTMLSCREEN), SAGA_CSS)?;
        }
        Ok(())
    }

    /// `__reduce_list`: the last element added to the one before it.
    fn reduce_list(&mut self) {
        if self.htmllist.len() >= 2
            && let Some(last) = self.htmllist.pop()
        {
            self.add_to_top(last);
        }
    }

    /// `__write_text(text, mark, markup, links)`.
    fn write_text_inner(&mut self, text: &str, markup: bool, links: bool) {
        let mut text = if markup {
            text.to_owned()
        } else {
            crate::libs::libhtmlbackend::escape(text)
        };
        if self.title_written == 0 {
            self.title.push_str(&text);
        }
        if links {
            text = make_clickable(&text);
        }
        self.add_to_top(text);
    }

    /// `__empty_char`.
    fn empty_char(&mut self) {
        self.write_text_inner("&nbsp;", true, false);
    }

    /// `write_title`.
    fn write_title(&mut self) {
        let title = Html::new(
            "title",
            vec![self.title.clone().into()],
            &[("inline", true.into())],
        );
        if let Some(header) = self.backend_mut().html_header() {
            header.add(title);
        }
    }

    fn paragraph_style(&self, name: &str) -> ParagraphStyle {
        self.base
            .get_style_sheet()
            .get_paragraph_style(name)
            .unwrap_or_default()
    }

    fn image_src(&mut self, refname: &str) -> String {
        format!("{}/{refname}", self.backend_mut().datadirfull())
    }
}

impl Doc for HtmlDoc {
    fn base(&self) -> &BaseDoc {
        &self.base
    }
    fn base_mut(&mut self) -> &mut BaseDoc {
        &mut self.base
    }

    /// `open(filename)`.
    fn open(&mut self, filename: &str) -> std::io::Result<()> {
        let mut backend = HtmlBackend::new(Some(filename));
        backend.lang = self.lang.clone();
        backend.open()?;
        // The body is written in `htmllist` and put back in the page on close.
        let body = backend
            .html_body()
            .map(|b| b.clone())
            .unwrap_or_else(|| Html::new("body", Vec::new(), &[("indent", false.into())]));
        self.backend = Some(backend);
        self.htmllist = vec![body];
        self.htmllist
            .push(Html::el("div", &[("id", "sagatextdoc")]));
        self.build_header();
        Ok(())
    }

    /// `close()`.
    fn close(&mut self) -> std::io::Result<()> {
        while self.htmllist.len() > 1 {
            self.reduce_list();
        }
        let body = self.htmllist.pop();
        let backend = self.backend_mut();
        if let (Some(body), Some(slot)) = (body, backend.html_body()) {
            *slot = body;
        }
        backend.close()?;
        self.write_support_files()
    }
}

impl TextDoc for HtmlDoc {
    /// `page_break`: no effect.
    fn page_break(&mut self) {}

    fn start_bold(&mut self) {
        self.htmllist.push(Html::el("strong", &[]));
    }
    fn end_bold(&mut self) {
        self.reduce_list();
    }
    fn start_superscript(&mut self) {
        self.htmllist.push(Html::el("sup", &[]));
    }
    fn end_superscript(&mut self) {
        self.reduce_list();
    }

    fn start_paragraph(&mut self, style_name: &str, leader: Option<&str>) {
        let level = self.paragraph_style(style_name).get_header_level();
        let class =
            || -> Vec<(&str, Kw)> { vec![("class_", style_name.into()), ("inline", true.into())] };
        if level == 0 {
            self.htmllist.push(Html::new("p", Vec::new(), &class()));
        } else if level == 1 {
            if self.title_written == -1 && style_name.to_uppercase().contains("TITLE") {
                self.title_written = 0;
                self.htmllist.push(Html::el("div", &[("id", "header")]));
                let mut kw = class();
                kw.push(("id", "SiteTitle".into()));
                self.htmllist.push(Html::new("h1", Vec::new(), &kw));
            } else {
                self.htmllist.push(Html::new("h1", Vec::new(), &class()));
            }
        } else if (2..=5).contains(&level) {
            let tag = format!("h{}", level + 1);
            self.htmllist.push(Html::new(&tag, Vec::new(), &class()));
        } else {
            self.htmllist.push(Html::el(
                "div",
                &[("id", "sagaheading"), ("class_", style_name)],
            ));
        }
        if let Some(leader) = leader {
            self.write_text(&format!("{leader} "), None, false);
        }
    }

    fn end_paragraph(&mut self) {
        if self.empty == 1 {
            self.empty_char();
        }
        self.empty = 0;
        self.reduce_list();
        if self.title_written == 0 {
            self.title_written = 1;
            // The `div` of the header.
            self.reduce_list();
            self.write_title();
        }
    }

    fn start_table(&mut self, _name: &str, style_name: &str) {
        self.first_row = true;
        let tbl = self
            .base
            .get_style_sheet()
            .get_table_style(style_name)
            .unwrap_or_default();
        let width = format!("{}%", tbl.get_width());
        self.htmllist.push(Html::el(
            "table",
            &[("width", &width), ("cellspacing", "0")],
        ));
        self.tbl = Some(tbl);
    }
    fn end_table(&mut self) {
        self.reduce_list();
    }

    fn start_row(&mut self) {
        self.htmllist.push(Html::el("tr", &[]));
        self.col = 0;
    }
    fn end_row(&mut self) {
        self.first_row = false;
        self.reduce_list();
    }

    fn start_cell(&mut self, style_name: &str, span: usize) {
        let tag = if self.use_table_headers && self.first_row {
            "th"
        } else {
            "td"
        };
        self.empty = 1;
        let colspan = span.to_string();
        if span > 1 {
            self.htmllist.push(Html::el(
                tag,
                &[("colspan", &colspan), ("class_", style_name)],
            ));
            self.col += span;
        } else {
            let width = format!(
                "{}%",
                self.tbl
                    .as_ref()
                    .map_or(0, |t| t.get_column_width(self.col))
            );
            self.htmllist.push(Html::el(
                tag,
                &[
                    ("colspan", &colspan),
                    ("width", &width),
                    ("class_", style_name),
                ],
            ));
        }
        // As in Gramps, a spanning cell moves the column by its span and one more.
        self.col += 1;
    }
    fn end_cell(&mut self) {
        self.reduce_list();
    }

    fn write_text(&mut self, text: &str, _mark: Option<&IndexMark>, links: bool) {
        if !text.is_empty() {
            self.empty = 0;
        }
        self.write_text_inner(text, false, links);
    }

    /// `write_markup`: the text with the markup of its tags. The mark is not used.
    fn write_markup(&mut self, text: &str, s_tags: &[StyledTextTag], _mark: Option<&IndexMark>) {
        let markuptext = self
            .backend_mut()
            .add_markup_from_styled(text, s_tags, "", true);
        self.write_text_inner(&markuptext, true, false);
    }

    /// `write_styled_note`: the note in paragraphs, one per run of lines, with `<br />` between its lines. With `contains_html`, the note is written as it is, without escaping.
    fn write_styled_note(
        &mut self,
        styledtext: &StyledText,
        format: i64,
        style_name: &str,
        contains_html: bool,
        links: bool,
    ) {
        let text = styledtext.get_string().to_owned();
        self.htmllist
            .push(Html::el("div", &[("id", "sagastylednote")]));
        if contains_html {
            self.start_paragraph(style_name, None);
            self.write_text_inner(&text, true, links);
            self.end_paragraph();
        } else {
            let s_tags = styledtext.get_tags().clone();
            let markuptext = self
                .backend_mut()
                .add_markup_from_styled(&text, &s_tags, "\n", true);
            self.start_paragraph(style_name, None);
            let mut inpara = true;
            self.empty = 1;
            let mut linenb = 1;
            let mut sigcount = 0;
            for line in markuptext.split('\n') {
                let (line, count) = process_spaces(line, format);
                sigcount = count;
                if sigcount == 0 {
                    if !inpara {
                        // For runs of three newlines or more (Gramps also sets `inpara`, at once reset below).
                        self.start_paragraph(style_name, None);
                        self.empty = 1;
                    }
                    self.end_paragraph();
                    inpara = false;
                    linenb = 1;
                } else {
                    if !inpara {
                        self.start_paragraph(style_name, None);
                        inpara = true;
                        self.empty = 1;
                    }
                    if linenb > 1 {
                        self.add_to_top(Html::el("br", &[]));
                    }
                    self.write_text_inner(&line, true, links);
                    self.empty = 0;
                    linenb += 1;
                }
            }
            if inpara {
                self.end_paragraph();
            }
            if sigcount == 0 {
                // After a blank last line, a blank paragraph too.
                self.start_paragraph(style_name, None);
                self.empty = 1;
                self.end_paragraph();
            }
        }
        self.reduce_list();
    }

    /// `add_media`: the image written into the data directory, then an `img`, with its caption when it has an alternative text.
    fn add_media(
        &mut self,
        name: &str,
        pos: &str,
        w_cm: f64,
        h_cm: f64,
        alt: &str,
        _style_name: Option<&str>,
        crop: Option<Crop>,
    ) {
        self.empty = 0;
        let size = (w_cm.max(h_cm) * (150.0 / 2.54)) as i64;
        let refname = match crop {
            Some(c) => format!("is-{}-{}-{}-{}-{}", c[0], c[1], c[2], c[3], basename(name)),
            None => format!("is{}", basename(name)),
        };
        let src = self.image_src(&refname);
        let size = u32::try_from(size.max(0)).unwrap_or(u32::MAX);
        let written = match &self.image_writer {
            Some(writer) => writer(Path::new(name), Path::new(&src), size, size, crop),
            None => std::fs::copy(name, &src).map(|_| ()),
        };
        if written.is_err() {
            self.warnings.push(
                tr("Could not create jpeg version of image %(name)s").replace("%(name)s", name),
            );
            return;
        }
        // Gramps joins the characters of the text.
        let alt: String = alt
            .chars()
            .map(String::from)
            .collect::<Vec<_>>()
            .join("<br />");
        let img = |align: Option<&str>| {
            let mut attrs = vec![
                ("src", src.as_str()),
                ("border", "0"),
                ("alt", alt.as_str()),
            ];
            if let Some(align) = align {
                attrs.push(("align", align));
            }
            Html::el("img", &attrs)
        };
        let caption = || Html::el("p", &[("class_", "DDR-Caption")]).with(alt.clone());
        let element = if pos != "right" && pos != "left" {
            if !alt.is_empty() {
                Html::el("div", &[]).with_all(vec![img(None).into(), caption().into()])
            } else {
                img(None)
            }
        } else if !alt.is_empty() {
            let style = format!("float: {pos}; padding: 5px; margin: 0;");
            Html::el("div", &[("style_", &style)])
                .with_all(vec![img(None).into(), caption().into()])
        } else {
            img(Some(pos))
        };
        self.add_to_top(element);
    }

    /// `start_link(link)`: an `a` element, with the attributes of `set_link_attrs`.
    fn start_link(&mut self, link: &str) {
        let mut kw: Vec<(&str, Kw)> = vec![("href", link.into())];
        for (k, v) in &self.link_attrs {
            kw.push((k.as_str(), v.into()));
        }
        let a = Html::new("a", Vec::new(), &kw);
        self.htmllist.push(a);
    }
    fn stop_link(&mut self) {
        self.reduce_list();
    }
    fn start_underline(&mut self) {
        self.htmllist.push(Html::el("u", &[]));
    }
    fn stop_underline(&mut self) {
        self.reduce_list();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_become_links() {
        assert_eq!(
            make_clickable("see http://a.org/x?y=1#z, mailto:me@x.org"),
            "see <a href=\"http://a.org/x?y=1#z,\">http://a.org/x?y=1#z,</a> <a href=\"mailto:me@x.org\">mailto:me@x.org</a>"
        );
        assert_eq!(make_clickable("no url: ftp://x"), "no url: ftp://x");
    }

    #[test]
    fn a_css_filename_must_name_a_file() {
        let mut doc = HtmlDoc::new(&StyleSheet::new(), None);
        doc.set_css_filename("dir/");
        assert_eq!(doc.css_filename, "");
        doc.set_css_filename("Web_Basic-Ash.css");
        assert_eq!(doc.css_filename, "Web_Basic-Ash.css");
    }
}
