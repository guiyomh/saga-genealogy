//! The images Saga draws with `gpui::svg`, built into the binary: the icons of the rail's sections, of the fold buttons and of the sheet (a Saga addition; Gramps draws its own icon theme).

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        &[$((concat!("icons/sections/", $name, ".svg"), include_bytes!(concat!("../assets/icons/sections/", $name, ".svg")))),*]
    };
}

/// Every built-in asset, by path.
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
    "birth",
    "baptism",
    "death",
    "burial",
    "copy",
    "source",
    "edit",
    "chevron-down",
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
    "tool-duplicates",
    "tool-merge",
    "tool-links",
    "tool-check",
    "tool-rebuild",
    "tool-refmap",
    "tool-genderstats",
    "tool-unused",
    "tool-relcalc",
    "tool-verify",
    "tool-loop",
    "tool-places",
    "report-graph",
    "report-chart",
    "report-book",
    "report-text",
];

/// The asset source of the application.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ASSETS
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ASSETS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect())
    }
}

/// The path of an icon of `icons/sections`.
pub fn icon(name: &str) -> SharedString {
    SharedString::from(format!("icons/sections/{name}.svg"))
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

    /// Every icon the code names with a literal (`crate::assets::icon` of a name) is built in: an icon missing from the list draws nothing.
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
