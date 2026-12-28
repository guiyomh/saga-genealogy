//! "Download the images" of the citations ticked in the sources screen: a Saga addition, Gramps has no such feature (`port/plans/record-image.md`, "Several records at once"; `port/notes.md`, M7).
//!
//! Here: which citations a batch takes, what it has done so far, and what the screen says of it. `Workspace::download_images` runs it; `saga_calc::tool::recordimagebatch` gives the order and the pace.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use saga_calc::tool::recordimage::{ImageAddress, ImageError, RecordImage, image_request};
use saga_calc::tool::recordimagebatch::{Left, Why, batch_site};
use saga_db::dbconst::ObjKey;
use saga_db::generic::DbGeneric;
use saga_model::baseobj::Handle;

use crate::i18n::tr;
use crate::media::record_image;

/// A citation whose image is to be downloaded, and the link of its record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    pub citation: Handle,
    pub link: String,
}

/// What a batch takes among the citations chosen.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub wanted: Vec<Wanted>,
    /// The citations that have an image already.
    pub have: usize,
    /// The citations without a link to an archive that a batch asks.
    pub no_link: usize,
}

/// The citations of these objects: a citation itself, those of a source.
pub fn selection(db: &DbGeneric, objects: &[(ObjKey, Handle)]) -> Selection {
    let mut seen = HashSet::new();
    let mut out = Selection::default();
    for (key, handle) in objects {
        let mut citations = match key {
            ObjKey::Citation => vec![handle.clone()],
            ObjKey::Source => db
                .find_backlink_handles(handle, Some(&["Citation"]))
                .into_iter()
                .map(|(_, h)| h)
                .collect(),
            _ => Vec::new(),
        };
        citations.sort();
        for handle in citations {
            let Ok(citation) = db.get_citation_from_handle(&handle) else {
                continue;
            };
            if !seen.insert(handle.clone()) {
                continue;
            }
            let link = record_image::links(db, &citation)
                .into_iter()
                .find(|l| batch_site(l).is_some() && image_request(l).is_some());
            match link {
                _ if !record_image::images(db, &citation).is_empty() => out.have += 1,
                Some(link) => out.wanted.push(Wanted {
                    citation: handle,
                    link,
                }),
                None => out.no_link += 1,
            }
        }
    }
    out
}

/// Fetches a register's manifest at an address.
pub type FetchManifest = Arc<dyn Fn(&str) -> Result<Vec<u8>, ImageError> + Send + Sync>;
/// Fetches an image.
pub type FetchImage = Arc<dyn Fn(&ImageAddress) -> Result<RecordImage, ImageError> + Send + Sync>;

/// What makes the requests of a batch: the network, or a test's answers.
#[derive(Clone)]
pub struct Requests {
    pub manifest: FetchManifest,
    pub image: FetchImage,
}

impl Default for Requests {
    fn default() -> Self {
        Requests {
            manifest: Arc::new(saga_net::recordimage::manifest),
            image: Arc::new(saga_net::recordimage::image),
        }
    }
}

/// What came of a citation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// Its image was downloaded and attached.
    Added,
    /// Its image was on the disk: it was attached without a download.
    OnDisk,
    Failed(String),
    /// It was not asked for.
    Left(Left),
}

/// A citation, or a media, without its image, and why: a line of the summary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub object: Handle,
    pub label: String,
    pub reason: String,
}

/// A batch, running or ended.
#[derive(Debug, Clone, Default)]
pub struct ImageBatch {
    /// Tells it from the batches before.
    pub id: usize,
    pub selection: Selection,
    pub reports: Vec<Report>,
    pub problems: Vec<Problem>,
    /// Why it waits, and for how long.
    pub wait: Option<(Duration, Why)>,
    /// "Stop" was clicked.
    pub stopping: bool,
    pub ended: bool,
}

/// What the screen shows of a batch.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchLine {
    pub title: String,
    pub note: String,
    /// Why it takes long, while it runs.
    pub hint: Option<String>,
    /// The share of the bar, from 0 to 1.
    pub share: f32,
    pub running: bool,
    pub stopping: bool,
    pub problems: Vec<Problem>,
}

impl ImageBatch {
    pub fn new(id: usize, selection: Selection) -> Self {
        ImageBatch {
            id,
            selection,
            ..ImageBatch::default()
        }
    }

    pub fn running(&self) -> bool {
        !self.ended
    }

    fn count(&self, report: &Report) -> usize {
        self.reports.iter().filter(|r| *r == report).count()
    }

    /// The progress while it runs, then the summary.
    pub fn line(&self) -> BatchLine {
        let total = self.selection.wanted.len();
        let done = self.reports.len();
        let (title, note) = if self.running() {
            let title = tr("Downloading the images: %(done)d of %(total)d")
                .replace("%(done)d", &done.to_string())
                .replace("%(total)d", &total.to_string());
            let note = match &self.wait {
                _ if self.stopping => tr("Stopping…"),
                Some((wait, why)) => wait_text(*wait, *why),
                None => String::new(),
            };
            (title, note)
        } else {
            let failed = self.problems.len();
            let unasked = total - done;
            let parts: Vec<String> = [
                (self.count(&Report::OnDisk), tr("already on the disk: %d")),
                (failed, tr("failed: %d")),
                (
                    self.count(&Report::Left(Left::Limit)),
                    tr("left for another batch, to spare the archive: %d"),
                ),
                (
                    self.count(&Report::Left(Left::Stopped)),
                    tr("not asked for, the archive refusing or failing: %d"),
                ),
                (unasked, tr("not asked for, the batch being stopped: %d")),
                (self.selection.have, tr("with an image already: %d")),
                (
                    self.selection.no_link,
                    tr("without a link Saga can download: %d"),
                ),
            ]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, text)| text.replace("%d", &n.to_string()))
            .collect();
            (
                tr("Images downloaded: %d").replace("%d", &self.count(&Report::Added).to_string()),
                parts.join(" · "),
            )
        };
        BatchLine {
            title,
            note,
            hint: self.running().then(slow_text),
            share: done as f32 / total.max(1) as f32,
            running: self.running(),
            stopping: self.stopping,
            problems: self.problems.clone(),
        }
    }
}

/// Why a batch waits, and for how long.
pub fn wait_text(wait: Duration, why: Why) -> String {
    let text = match why {
        Why::Site => tr("Next request in %d s, to spare the archive"),
        Why::SlowDown => tr("The archive asks to slow down: %d s"),
    };
    text.replace("%d", &wait.as_secs_f32().ceil().to_string())
}

/// Why a batch takes long.
pub fn slow_text() -> String {
    tr(
        "This is slow on purpose: Saga waits between two requests, so as not to overload the archives' sites.",
    )
}

/// The name of a citation in the summary: its source's title and its page.
pub fn label(db: &DbGeneric, citation: &str) -> String {
    let Ok(citation) = db.get_citation_from_handle(citation) else {
        return String::new();
    };
    let source = citation
        .source_handle
        .as_deref()
        .and_then(|h| db.get_source_from_handle(h).ok())
        .map(|s| s.title.replace('\n', " "))
        .unwrap_or_default();
    [source.as_str(), citation.page.as_str()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}
