//! The fonts of the mockups, embedded in the binary: Inter for text, Poppins for titles and names. Both are under the SIL Open Font License 1.1 (`assets/fonts/*-OFL.txt`, `NOTICE`).

use std::borrow::Cow;

use gpui::App;

/// The family name of the text font.
pub const TEXT: &str = "Inter Variable";

/// The family name of the title font.
pub const TITLE: &str = "Poppins";

static INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
static POPPINS_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Poppins-Medium.ttf");
static POPPINS_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Poppins-SemiBold.ttf");

/// The embedded font files.
pub fn files() -> Vec<Cow<'static, [u8]>> {
    vec![
        Cow::Borrowed(INTER),
        Cow::Borrowed(POPPINS_MEDIUM),
        Cow::Borrowed(POPPINS_SEMIBOLD),
    ]
}

/// Add the embedded fonts to GPUI's text system.
pub fn load(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(files()) {
        log::error!("cannot load the embedded fonts: {error:#}");
    }
}
