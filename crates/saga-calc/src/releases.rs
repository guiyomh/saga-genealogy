//! The versions of Saga that GitHub lists: which are newer than the one that runs, what they change and the file to install. A Saga addition, by decision of the user (2026-12-28): Gramps only looks for updates of its addons (`port/notes.md`, M9).
//!
//! [`read`] reads the answer of `api.github.com/repos/<owner>/<name>/releases`; asking for it is `saga_net::releases`. An address of the answer is kept only when it is one of Saga's own repository, since the window hands it to the browser.

use std::fmt;

use serde_json::Value;

/// Saga's repository: the pages and the files of its versions are under it.
pub const REPOSITORY: &str = "https://github.com/guiyomh/saga-genealogy/";
/// The page of all the versions.
pub const PAGE: &str = "https://github.com/guiyomh/saga-genealogy/releases";

/// The number of a version, 0.3.0, or of a trial of it, 0.4.0-rc1: a trial comes before its version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    major: u32,
    minor: u32,
    patch: u32,
    stage: Stage,
}

/// In their order: every trial is before the version.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Stage {
    Trial(Vec<Mark>),
    Version,
}

/// A piece of the mark of a trial, "beta" and 2 in "beta.2". The number that ends a word counts as one, so that rc10 comes after rc2.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Mark {
    Number(u32),
    Word(String, Option<u32>),
}

/// The number `text` writes, digits only.
fn digits(text: &str) -> Option<u32> {
    text.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| text.parse().ok())?
}

impl Mark {
    fn parse(text: &str) -> Option<Self> {
        if let Some(number) = digits(text) {
            return Some(Mark::Number(number));
        }
        let word = text.trim_end_matches(|c: char| c.is_ascii_digit());
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-';
        let number = match &text[word.len()..] {
            "" => None,
            number => Some(digits(number)?),
        };
        (!word.is_empty() && word.bytes().all(plain)).then(|| Mark::Word(word.to_owned(), number))
    }
}

impl Version {
    /// The number `text` writes, "0.3.0" or, as the tags of the repository, "v0.3.0", and that of a trial, "v0.4.0-rc1"; `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (number, stage) = match text.split_once('-') {
            Some((number, trial)) => {
                let marks = trial.split('.').map(Mark::parse).collect::<Option<_>>()?;
                (number, Stage::Trial(marks))
            }
            None => (text, Stage::Version),
        };
        let mut parts = number.split('.');
        let version = Version {
            major: digits(parts.next()?)?,
            minor: digits(parts.next()?)?,
            patch: digits(parts.next()?)?,
            stage,
        };
        parts.next().is_none().then_some(version)
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        let Stage::Trial(marks) = &self.stage else {
            return Ok(());
        };
        for (i, mark) in marks.iter().enumerate() {
            f.write_str(if i == 0 { "-" } else { "." })?;
            match mark {
                Mark::Number(number) => write!(f, "{number}")?,
                Mark::Word(word, None) => f.write_str(word)?,
                Mark::Word(word, Some(number)) => write!(f, "{word}{number}")?,
            }
        }
        Ok(())
    }
}

/// The systems Saga has a package for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Mac,
    Windows,
    Linux,
}

impl System {
    /// The system of a computer, by the names of `std::env::consts`; `None` when Saga has no package for it, as for a Mac with an Intel processor.
    pub fn of(os: &str, arch: &str) -> Option<Self> {
        match (os, arch) {
            ("macos", "aarch64") => Some(System::Mac),
            ("windows", "x86_64") => Some(System::Windows),
            ("linux", "x86_64") => Some(System::Linux),
            _ => None,
        }
    }

    /// How the names of its packages end.
    fn suffix(self) -> &'static str {
        match self {
            System::Mac => ".dmg",
            System::Windows => "-setup.exe",
            System::Linux => "_amd64.deb",
        }
    }
}

/// A file to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub url: String,
    /// In bytes.
    pub size: u64,
}

/// A version that is out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    packages: Vec<Package>,
    /// What it changes, in Markdown and in both languages (`packaging/release-notes.py`).
    notes: String,
}

impl Release {
    /// The file to install on `system`.
    pub fn package(&self, system: System) -> Option<&Package> {
        self.packages
            .iter()
            .find(|package| package.name.ends_with(system.suffix()))
    }

    /// What the version changes, in French or in English.
    pub fn news(&self, french: bool) -> Vec<Line> {
        let (own, other) = match french {
            true => (FRENCH, ENGLISH),
            false => (ENGLISH, FRENCH),
        };
        let lines = section(&self.notes, own);
        if lines.is_empty() {
            section(&self.notes, other)
        } else {
            lines
        }
    }
}

/// The headings `packaging/release-notes.py` gives to what is new.
const ENGLISH: &str = "## What is new";
const FRENCH: &str = "## Nouveautés";

/// A piece of a line, strong or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub text: String,
    pub strong: bool,
}

/// What a line of the news is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Heading,
    Item,
    Text,
}

/// A line of the news.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub kind: Kind,
    pub spans: Vec<Span>,
}

/// The lines under `heading`, up to the next heading of its rank or the rule between the two languages.
fn section(notes: &str, heading: &str) -> Vec<Line> {
    notes
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != heading)
        .skip(1)
        .take_while(|line| !line.starts_with("## ") && *line != "---")
        .filter(|line| !line.is_empty())
        .map(|line| {
            let (kind, text) = if let Some(text) = line.strip_prefix("### ") {
                (Kind::Heading, text)
            } else if let Some(text) = line.strip_prefix("- ") {
                (Kind::Item, text)
            } else {
                (Kind::Text, line)
            };
            Line {
                kind,
                spans: spans(text),
            }
        })
        .collect()
}

/// The pieces of a line of Markdown: `**…**` is strong; a link keeps its text, a piece of code its content.
fn spans(text: &str) -> Vec<Span> {
    without_links(&text.replace('`', ""))
        .split("**")
        .enumerate()
        .filter(|(_, piece)| !piece.is_empty())
        .map(|(i, piece)| Span {
            text: piece.to_owned(),
            strong: i % 2 == 1,
        })
        .collect()
}

/// `text` with each `[text](address)` replaced by its text.
fn without_links(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once('[') {
        out.push_str(before);
        let link = after
            .split_once("](")
            .and_then(|(label, address)| Some((label, address.split_once(')')?.1)));
        match link {
            Some((label, end)) => {
                out.push_str(label);
                rest = end;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Why an answer is not a list of versions.
#[derive(Debug)]
pub enum ReadError {
    /// It is not JSON.
    Json(serde_json::Error),
    /// It is something else than a list.
    NotAList,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(error) => error.fmt(f),
            Self::NotAList => f.write_str("not a list of versions"),
        }
    }
}

impl std::error::Error for ReadError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            Self::NotAList => None,
        }
    }
}

impl From<serde_json::Error> for ReadError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

/// The versions of GitHub's answer, the newest first. Drafts, and tags that are not the number of a version, are left out; pre-releases and trials (0.4.0-rc1) stay, by decision of the user (2026-12-28).
pub fn read(answer: &[u8]) -> Result<Vec<Release>, ReadError> {
    let answer: Value = serde_json::from_slice(answer)?;
    let mut releases: Vec<Release> = answer
        .as_array()
        .ok_or(ReadError::NotAList)?
        .iter()
        .filter(|release| release["draft"].as_bool() != Some(true))
        .filter_map(release)
        .collect();
    releases.sort_by(|a, b| b.version.cmp(&a.version));
    Ok(releases)
}

/// A version of the answer.
fn release(release: &Value) -> Option<Release> {
    let assets = release["assets"].as_array();
    Some(Release {
        version: Version::parse(release["tag_name"].as_str()?)?,
        packages: assets.into_iter().flatten().filter_map(package).collect(),
        notes: release["body"].as_str().unwrap_or_default().to_owned(),
    })
}

/// A file of a version, when it is in Saga's repository.
fn package(asset: &Value) -> Option<Package> {
    let url = asset["browser_download_url"].as_str()?;
    url.starts_with(REPOSITORY).then_some(())?;
    Some(Package {
        name: asset["name"].as_str()?.to_owned(),
        url: url.to_owned(),
        size: asset["size"].as_u64()?,
    })
}

/// Those of `releases` that come after `current`.
pub fn newer(releases: Vec<Release>, current: &Version) -> Vec<Release> {
    releases
        .into_iter()
        .filter(|release| release.version > *current)
        .collect()
}
