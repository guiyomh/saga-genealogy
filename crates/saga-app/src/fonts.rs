//! The fonts of the mockups, embedded in the binary: Inter for text. Poppins, for titles and names, joins it once its files are in the repository; until then titles use Inter. Both are under the SIL Open Font License 1.1 (`assets/fonts/*-OFL.txt`, `NOTICE`).

use std::borrow::Cow;

use gpui::App;

/// The family name of the text font.
pub const TEXT: &str = "Inter Variable";

/// The family name of the title font.
pub const TITLE: &str = "Inter Variable";

static INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");

/// Add the embedded fonts to GPUI's text system.
pub fn load(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(vec![Cow::Borrowed(INTER)]) {
        log::error!("cannot load the embedded fonts: {error:#}");
    }
}
