//! What the windows of the new versions say, and when Saga looks for them.

use saga_calc::releases::{Package, Release, System, Version};

use crate::i18n::{current_language, tr};

/// The window over the main one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateDialog {
    Searching,
    UpToDate,
    /// The versions newer than this one, the newest first.
    News(Vec<Release>),
    /// How to install the file that the browser downloads.
    Install(Package, System),
    /// GitHub could not be read, with the error.
    Failed(String),
}

/// The version that runs.
pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("the version of the workspace is a number")
}

/// The system Saga runs on, when it has a package for it.
pub fn system() -> Option<System> {
    System::of(std::env::consts::OS, std::env::consts::ARCH)
}

/// The least time between two searches at the start, in seconds. A little less than a day: someone who opens Saga each morning is not always exactly a day later.
const DAILY: i64 = 20 * 3600;

/// Whether a search at the start is due at `now`, the last one having been at `last` (seconds since 1970, 0 for never). A last one in the future is a clock that was wrong.
pub fn is_due(last: i64, now: i64) -> bool {
    last > now || now - last >= DAILY
}

/// Whether the interface speaks French, the one language besides English that the news have.
pub fn french() -> bool {
    current_language().starts_with("fr")
}

/// The page of what each version changes.
pub fn changelog() -> &'static str {
    if french() {
        "https://github.com/guiyomh/saga-genealogy/blob/main/CHANGELOG.fr.md"
    } else {
        "https://github.com/guiyomh/saga-genealogy/blob/main/CHANGELOG.md"
    }
}

/// The size of a file: "52.7 MB".
pub fn size_text(bytes: u64) -> String {
    let number = format!("{:.1}", bytes as f64 / 1_000_000.);
    let number = if french() {
        number.replace('.', ",")
    } else {
        number
    };
    tr("%s MB").replace("%s", &number)
}

/// The button that downloads the file of `system`.
pub fn download_label(system: System) -> String {
    match system {
        System::Mac => tr("Download for Mac"),
        System::Windows => tr("Download for Windows"),
        System::Linux => tr("Download for Linux"),
    }
}

/// A step of the installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub title: String,
    pub text: String,
    /// The command to copy, when the step is one.
    pub command: Option<String>,
}

/// How to install the file `name` over the version that runs: the steps of the guide (`docs/guide/en/install.md`).
pub fn steps(system: System, name: &str) -> Vec<Step> {
    let step = |title: String, text: String| Step {
        title,
        text,
        command: None,
    };
    let quit = step(
        tr("Close Saga"),
        tr("The button below does it, once the file is downloaded."),
    );
    let [second, third] = match system {
        System::Mac => [
            step(
                tr("Open %s and drag Saga to Applications").replace("%s", name),
                tr("Choose Replace."),
            ),
            step(
                tr("Open Saga"),
                tr("If macOS refuses: System Settings, Privacy & Security, then Open Anyway."),
            ),
        ],
        System::Windows => [
            step(
                tr("Open %s").replace("%s", name),
                tr("If Windows blocks it: More info, then Run anyway."),
            ),
            step(
                tr("Follow the installer"),
                tr("The new version takes the place of this one."),
            ),
        ],
        System::Linux => {
            let command = format!("sudo apt install ./{name}");
            [
                Step {
                    title: tr("In a terminal, in the folder of the file, type:"),
                    text: command.clone(),
                    command: Some(command),
                },
                step(
                    tr("Open Saga"),
                    tr("The new version has taken the place of this one."),
                ),
            ]
        }
    };
    vec![quit, second, third]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_is_due_once_a_day() {
        let now = 1_800_000_000;
        assert!(is_due(0, now));
        assert!(!is_due(now, now));
        assert!(!is_due(now - 19 * 3600, now));
        assert!(is_due(now - 20 * 3600, now));
        assert!(is_due(now + 60, now), "a clock that was wrong");
    }

    #[test]
    fn the_steps_name_the_file() {
        let name = "saga-genealogy_0.4.0_amd64.deb";
        let linux = steps(System::Linux, name);
        assert_eq!(
            linux[1].command.as_deref(),
            Some("sudo apt install ./saga-genealogy_0.4.0_amd64.deb")
        );
        for system in [System::Mac, System::Windows] {
            let steps = steps(system, "Saga-0.4.0");
            assert_eq!(steps.len(), 3);
            assert!(steps[1].title.contains("Saga-0.4.0"), "{system:?}");
            assert!(steps.iter().all(|step| step.command.is_none()));
        }
    }

    #[test]
    fn the_version_that_runs_is_a_number() {
        assert_eq!(current().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
