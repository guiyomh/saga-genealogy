//! Port of gramps/gen/plug/report/_paper.py.
//!
//! Gramps reads `papersize.xml` from its data directory, falling back to a list in its code; Saga embeds a copy of that file (`crates/saga-reports/data/papersize.xml`), which holds the same sizes.

use saga_calc::minixml::{self, Event};

use crate::docgen::PaperSize;

static PAPERSIZE: &str = include_str!("../../data/papersize.xml");

/// `paper_sizes`: the sizes of `papersize.xml`, then "Custom Size".
pub fn paper_sizes() -> Vec<PaperSize> {
    let (events, _) = minixml::events(PAPERSIZE);
    let mut sizes = Vec::new();
    for event in events {
        if let Event::Start(tag, attrs) = event {
            if tag == "page" {
                let get = |name: &str| {
                    attrs
                        .iter()
                        .find(|(k, _)| k == name)
                        .map(|(_, v)| v.as_str())
                        .unwrap_or("")
                };
                let height = get("height").parse().unwrap_or(0.0);
                let width = get("width").parse().unwrap_or(0.0);
                sizes.push(PaperSize::new(get("name"), height, width));
            }
        }
    }
    sizes.push(PaperSize::new("Custom Size", -1.0, -1.0));
    sizes
}
