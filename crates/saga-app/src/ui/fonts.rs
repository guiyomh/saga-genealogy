//! The fonts of the mockups, embedded in the binary: Inter for text (with Inter Italic), Poppins for titles and names. They are the chart engine's copy (`saga_chart::text::interface_font_files`, `crates/saga-chart/fonts/`), so that a report's preview and the interface share them; all are under the SIL Open Font License 1.1 (`crates/saga-chart/fonts/*-OFL.txt`, `NOTICE`).

use std::borrow::Cow;

use gpui::App;

/// The family name of the text font.
pub const TEXT: &str = "Inter Variable";

/// The family name of the title font.
pub const TITLE: &str = "Poppins";

/// The embedded font files.
pub fn files() -> Vec<Cow<'static, [u8]>> {
    saga_chart::text::interface_font_files()
        .into_iter()
        .map(Cow::Borrowed)
        .collect()
}

/// Add the embedded fonts to GPUI's text system.
pub fn load(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(files()) {
        log::error!("cannot load the embedded fonts: {error:#}");
    }
}
