//! The About window (D31): after gramps/gui/aboutdialog.py, `GrampsAboutDialog`, as a dialog in the window.
//!
//! Gramps shows its name, version, copyright (`COPYRIGHT_MSG` of gramps/gen/const.py), comments with the versions of its components and the system (`get_versions`: Python, SQLite, `LANG`, "OS: %s", "Distribution: %s"), its licence, homepage, authors and translators. Saga shows its name and version, the commit it was built from when the build gives it (`SAGA_COMMIT`), the system, the interface language and its catalogue, its licence (GNU AGPL v3), Gramps' copyright as `COPYRIGHT_MSG` writes it and the translators line, a button that copies the version information for bug reports, and a link to Gramps' homepage. The mockup's "D'après Gramps" is left out, at the user's request (`port/notes.md`, M7).

use gpui::{FontWeight, Role, div, img, prelude::*, px, rgb};

use crate::i18n::tr;
use crate::start::lock_dialog::{Action, button, details, frame};
use crate::start::splash;
use crate::ui::{fonts, theme};

/// `COPYRIGHT_MSG` of gramps/gen/const.py, as Gramps 6.0.8 writes it.
pub const COPYRIGHT_MSG: &str =
    "© 2001-2006 Donald N. Allingham\n© 2007-2026 The Gramps Developers";

/// `URL_HOMEPAGE` of gramps/gen/const.py.
pub const URL_HOMEPAGE: &str = "http://gramps-project.org/";

/// The GNU AGPL v3, Saga's licence.
pub const URL_LICENSE: &str = "https://www.gnu.org/licenses/agpl-3.0.html";

/// What About shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AboutInfo {
    /// Saga's version, `CARGO_PKG_VERSION`.
    pub version: String,
    /// The commit Saga was built from, when the build set `SAGA_COMMIT`.
    pub commit: Option<String>,
    /// The system: its name and version, and the processor.
    pub system: String,
    /// The interface language and its catalogue.
    pub language: String,
}

impl AboutInfo {
    /// The information of this build, on this system, in this language.
    pub fn current() -> Self {
        AboutInfo {
            version: env!("CARGO_PKG_VERSION").to_owned(),
            commit: option_env!("SAGA_COMMIT")
                .filter(|c| !c.is_empty())
                .map(str::to_owned),
            system: system(),
            language: language(),
        }
    }

    /// "0.1.0 · commit 35ee4c0", or the version alone.
    pub fn version_text(&self) -> String {
        match &self.commit {
            Some(commit) => format!("{} · {} {}", self.version, tr("commit"), commit),
            None => self.version.clone(),
        }
    }

    /// The lines of the information grid: version, system, language.
    pub fn lines(&self) -> Vec<(String, String)> {
        vec![
            (tr("Version"), self.version_text()),
            (tr("System"), self.system.clone()),
            (tr("Language"), self.language.clone()),
        ]
    }

    /// The version information, as Copy puts it on the clipboard.
    pub fn info_text(&self) -> String {
        let mut text = format!("Saga {}\n", self.version_text());
        for (label, value) in self.lines().into_iter().skip(1) {
            text.push_str(&format!("{label}: {value}\n"));
        }
        text
    }
}

/// The system, as Gramps' "OS: %s" and "Distribution: %s" give it (`platform.system()`, `os.uname()[2]`): on macOS the product version (`sw_vers`), elsewhere the kernel release (`uname -r`); then the processor.
pub fn system() -> String {
    let command = |program: &str, arg: &str| {
        std::process::Command::new(program)
            .arg(arg)
            .output()
            .ok()
            .and_then(|out| String::from_utf8(out.stdout).ok())
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
    };
    let (name, release) = match std::env::consts::OS {
        "macos" => ("macOS", command("sw_vers", "-productVersion")),
        "linux" => ("Linux", command("uname", "-r")),
        "windows" => ("Windows", windows_version()),
        other => (other, command("uname", "-r")),
    };
    let arch = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => "Apple Silicon".to_owned(),
        ("macos", "x86_64") => "Intel".to_owned(),
        (_, arch) => arch.to_owned(),
    };
    match release {
        Some(release) => format!("{name} {release} · {arch}"),
        None => format!("{name} · {arch}"),
    }
}

/// The version of Windows, `11 (26100)`: its own name for itself in the registry still says 10.
#[cfg(windows)]
fn windows_version() -> Option<String> {
    let build = windows_registry::LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .and_then(|key| key.get_string("CurrentBuildNumber"))
        .ok()?;
    let name = if build.parse::<u32>().ok()? >= 22_000 {
        "11"
    } else {
        "10"
    };
    Some(format!("{name} ({build})"))
}

#[cfg(not(windows))]
fn windows_version() -> Option<String> {
    None
}

/// The interface language, by its name in that language's catalogue (`SagaLocale.get_language_string`), and the catalogue that translates it: Gramps' for its own strings, Saga's for the others.
pub fn language() -> String {
    let locale = saga_calc::sagalocale::saga_locale();
    let code = locale
        .get_language_list()
        .first()
        .cloned()
        .unwrap_or_else(|| "en".to_owned());
    let name = locale
        .get_language_string(&code)
        .unwrap_or_else(|| code.clone());
    if code.starts_with("en") {
        name
    } else {
        tr("%s (Gramps catalogue)").replace("%s", &name)
    }
}

/// Draw About; `copy` copies the version information, `close` closes, `open` opens a link.
pub fn render(
    info: &AboutInfo,
    copy: Action,
    close: Action,
    open: impl Fn(&'static str) -> Action,
) -> impl IntoElement {
    let link = |id: &'static str, text: String, url: &'static str| {
        crate::records::editor::link(id, text).on_click(open(url))
    };
    let body = div()
        .flex()
        .flex_col()
        .items_center()
        .gap_4()
        .child(img(splash::logo()).size(px(64.)).aria_label("Saga"))
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_0p5()
                .child(
                    div()
                        .font_family(fonts::TITLE)
                        .text_size(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme::INK))
                        .child("Saga"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(rgb(theme::MUTED))
                        .child(splash::version_line(&crate::start::build_label::checkout())),
                ),
        )
        .child(
            div()
                .text_size(px(14.))
                .text_color(rgb(0x3d474f))
                .text_center()
                .child(tr("Free genealogy software. Saga follows how Gramps 6.0.8 works, rewritten in Rust, with a new interface.")),
        )
        .child(div().w_full().child(details(&info.lines())))
        .child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap_1()
                .text_size(px(13.))
                .text_color(rgb(theme::MUTED))
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .child(tr("Free software under the licence"))
                        .child(link("about-license", "GNU AGPL v3".to_owned(), URL_LICENSE)),
                )
                .children(COPYRIGHT_MSG.lines().map(|line| div().child(line)))
                .child(tr("Translations: the Gramps translation teams.")),
        )
        .child(
            div()
                .w_full()
                .flex()
                .gap_4()
                .child(link("about-gramps", tr("Gramps Homepage"), URL_HOMEPAGE)),
        )
        .child(
            div()
                .w_full()
                .flex()
                .gap_2p5()
                .child(div().flex_1())
                .child(
                    button("about-copy", tr("Copy the version information"), false, false)
                        .on_click(copy),
                )
                .child(button("about-close", tr("Close"), true, false).on_click(close)),
        );
    frame("about", tr("About Saga"), Role::Dialog, 520., body)
}
