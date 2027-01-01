//! The images built into the binary: the icons of the rail's sections, of the fold buttons and of the sheet, drawn with `gpui::svg` (a Saga addition; Gramps draws its own icon theme), and the small pictures of the pages of a book in each theme, made from the book of `example.gramps`.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("icons/sections/", $name, ".svg"), include_bytes!(concat!("../../assets/icons/sections/", $name, ".svg")))),*]
    };
}

macro_rules! book_pages {
    ($($name:literal),* $(,)?) => {
        &[$(
            (concat!("book-pages/album/", $name, ".png"), include_bytes!(concat!("../../assets/book-pages/album/", $name, ".png"))),
            (concat!("book-pages/recit/", $name, ".png"), include_bytes!(concat!("../../assets/book-pages/recit/", $name, ".png"))),
            (concat!("book-pages/lignees/", $name, ".png"), include_bytes!(concat!("../../assets/book-pages/lignees/", $name, ".png"))),
        )*]
    };
}

/// The pages of a book, by the report that makes them and by theme.
const BOOK_PAGES: &[(&str, &[u8])] = book_pages![
    "simple_book_title",
    "table_of_contents",
    "custom_text",
    "alphabetical_index",
    "family_group",
    "indiv_complete",
    "ancestor_report",
    "det_ancestor_report",
    "descend_report",
    "det_descendant_report",
    "kinship_report",
    "birthday_report",
    "number_of_ancestors",
    "endofline_report",
    "place_report",
    "records",
    "notelinkreport",
    "tag_report",
    "summary",
];

/// Every icon, by path.
const ASSETS: &[(&str, &[u8])] = icons![
    "person",
    "family",
    "tree",
    "events",
    "places",
    "sources",
    "media",
    "notes",
    "search",
    "exchange",
    "reports",
    "tools",
    "collapse",
    "expand",
    "undo",
    "redo",
    "more",
    "spinner",
    "birth",
    "baptism",
    "death",
    "burial",
    "copy",
    "open-outside",
    "link",
    "frame",
    "handwriting",
    "take-off",
    "camera",
    "add-image",
    "source",
    "edit",
    "lock",
    "lock-open",
    "chevron-down",
    "chevron-up",
    "marriage",
    "male",
    "female",
    "pref-general",
    "pref-data",
    "pref-text",
    "pref-import",
    "pref-limits",
    "pref-colors",
    "pref-symbols",
    "pref-ids",
    "pref-warnings",
    "pref-researcher",
    "pref-reading",
    "pref-assistant",
    "tool-duplicates",
    "tool-merge",
    "tool-links",
    "tool-check",
    "tool-unused",
    "tool-verify",
    "tool-places",
    "tool-names",
    "report-graph",
    "report-chart",
    "report-book",
    "report-text",
    "share",
    "join",
    "offline",
    "download",
    "screen",
    "close",
    "info",
    "todo",
];

/// The asset source of the application.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ASSETS
            .iter()
            .chain(BOOK_PAGES)
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ASSETS
            .iter()
            .chain(BOOK_PAGES)
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

/// The path of an icon of `icons/sections`.
pub fn icon(name: &str) -> SharedString {
    SharedString::from(format!("icons/sections/{name}.svg"))
}

/// The path of the picture of a report's page in a theme of the books, when there is one.
pub fn book_page(theme: &str, report: &str) -> Option<SharedString> {
    let path = format!("book-pages/{theme}/{report}.png");
    let known = BOOK_PAGES.iter().any(|(p, _)| *p == path);
    known.then(|| SharedString::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads() {
        for name in ["person", "tools", "collapse", "expand"] {
            assert!(Assets.load(&icon(name)).unwrap().is_some());
        }
        assert_eq!(Assets.list("icons/sections/").unwrap().len(), ASSETS.len());
    }

    /// Every icon the code names with a literal (`crate::ui::assets::icon` of a name) is built in: an icon missing from the list draws nothing.
    #[test]
    fn every_named_icon_is_built_in() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        let mut paths = vec![src];
        while let Some(path) = paths.pop() {
            if path.is_dir() {
                paths.extend(
                    std::fs::read_dir(path)
                        .unwrap()
                        .map(|entry| entry.unwrap().path()),
                );
                continue;
            }
            let text = std::fs::read_to_string(path).unwrap();
            for (start, _) in text.match_indices("assets::icon(\"") {
                let rest = &text[start + 14..];
                let name = &rest[..rest.find('"').unwrap()];
                if Assets.load(&icon(name)).unwrap().is_none() {
                    missing.push(name.to_owned());
                }
            }
        }
        assert!(missing.is_empty(), "icons not built in: {missing:?}");
    }
}
