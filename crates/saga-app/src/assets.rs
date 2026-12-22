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
}
