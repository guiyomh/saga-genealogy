//! The preview of "Normalise places", and the progress of its lookup.

use std::collections::HashSet;

use saga_calc::tool::normalizeplaces;
use saga_calc::tool::normalizeplaces::Options as PlacesOptions;
use saga_calc::tool::wikidata::{LookupError, LookupState, PauseReason, Stage};
use saga_model::baseobj::Handle;

use crate::i18n::tr;

/// What the tool writes in the tree, in the interface's language: the interface's language first among the names.
pub fn places_options() -> PlacesOptions {
    let mut options = PlacesOptions::default();
    let current = crate::i18n::current_language();
    let code = current
        .split(['_', '.', '@'])
        .next()
        .unwrap_or_default()
        .to_owned();
    if !code.is_empty() {
        options.languages.retain(|l| *l != code);
        options.languages.insert(0, code);
    }
    options
}

/// A row of the preview: a place of the hierarchy, or an original place that becomes it, with its depth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacesRow {
    /// `(node, depth)`.
    Node(usize, usize),
    /// `(node, original, depth)`.
    Original(usize, usize, usize),
}

/// What the preview's panel lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlacesTab {
    #[default]
    Preview,
    LeftAlone,
}

/// The preview of "Normalise places": the plan, and what is unticked (node keys and Gramps IDs). The doubtful merges start unticked.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacesModel {
    pub plan: normalizeplaces::NormalizePlan,
    pub excluded: HashSet<String>,
    current: normalizeplaces::NormalizePlan,
    rows: Vec<PlacesRow>,
}

impl PlacesModel {
    pub fn new(plan: normalizeplaces::NormalizePlan) -> Self {
        let excluded: HashSet<String> = plan.doubtful().into_iter().collect();
        let mut rows = Vec::new();
        for (node, depth) in plan.tree() {
            rows.push(PlacesRow::Node(node, depth));
            for original in 0..plan.nodes[node].originals.len() {
                rows.push(PlacesRow::Original(node, original, depth + 1));
            }
        }
        let mut model = PlacesModel {
            current: plan.clone(),
            plan,
            excluded,
            rows,
        };
        model.refresh();
        model
    }

    fn refresh(&mut self) {
        let excluded: Vec<String> = self.excluded.iter().cloned().collect();
        self.current = self.plan.without(&excluded);
    }

    /// The plan Apply writes.
    pub fn current(&self) -> &normalizeplaces::NormalizePlan {
        &self.current
    }

    /// The rows of the preview, the original places under the place they become.
    pub fn rows(&self) -> &[PlacesRow] {
        &self.rows
    }

    fn key(&self, row: PlacesRow) -> String {
        match row {
            PlacesRow::Node(n, _) => self.plan.nodes[n].key.clone(),
            PlacesRow::Original(n, o, _) => self.plan.nodes[n].originals[o]
                .original
                .place
                .saga_id
                .clone(),
        }
    }

    /// Tick or untick a place (with what it encloses) or an original place.
    pub fn toggle(&mut self, row: PlacesRow) {
        let key = self.key(row);
        if !self.excluded.remove(&key) {
            self.excluded.insert(key);
        }
        self.refresh();
    }

    /// Whether a row is ticked.
    pub fn ticked(&self, row: PlacesRow) -> bool {
        !self.excluded.contains(&self.key(row))
    }

    /// Whether a row is in the plan Apply writes.
    pub fn applied(&self, row: PlacesRow) -> bool {
        match row {
            PlacesRow::Node(n, _) => self
                .current
                .nodes
                .iter()
                .any(|c| c.key == self.plan.nodes[n].key),
            PlacesRow::Original(n, o, _) => {
                let id = &self.plan.nodes[n].originals[o].original.place.saga_id;
                self.current
                    .nodes
                    .iter()
                    .any(|c| c.originals.iter().any(|m| m.original.place.saga_id == *id))
            }
        }
    }

    /// The lines of the tab of the places left alone: the place (to open it) and its text.
    pub fn left_alone(&self) -> Vec<(Handle, String)> {
        self.plan
            .left_alone
            .iter()
            .map(|left| {
                let why = if left.ambiguous.is_empty() {
                    tr("not found")
                } else {
                    tr("several fit: %s").replace(
                        "%s",
                        &left
                            .ambiguous
                            .iter()
                            .map(|(name, id)| format!("{name} ({id})"))
                            .collect::<Vec<_>>()
                            .join(", "),
                    )
                };
                (
                    left.original.place.handle.clone(),
                    format!(
                        "{} · {} — {why}",
                        left.original.place.saga_id, left.original.text
                    ),
                )
            })
            .collect()
    }
}

/// The progress line of the lookup of "Normalise places".
#[derive(Debug, Clone, PartialEq)]
pub struct LookupProgress {
    /// The stage, and the commune under way.
    pub title: String,
    /// The requests sent and the answers read from the cache.
    pub counts: String,
    /// The pause under way: why, and in how many seconds the lookup goes on.
    pub pause: Option<String>,
    /// That Wikidata works on a long question, and for how long (`crate::person::history`).
    pub working: Option<String>,
    /// The share of the bar, from 0.05 to 1.
    pub share: f32,
}

/// What the progress line says of `state` at `now`.
pub fn lookup_progress(state: &LookupState, now: std::time::Instant) -> LookupProgress {
    let title = match state.stage {
        Stage::Codes => tr("Looking up the INSEE, NIS and postal codes on Wikidata"),
        Stage::Enclosing => {
            tr("Loading the communes found and their départements, regions and countries")
        }
        Stage::Communes => {
            let text = tr("Looking up the communes on Wikidata: %(done)d of %(total)d")
                .replace("%(done)d", &state.done.to_string())
                .replace("%(total)d", &state.total.to_string());
            if state.current.is_empty() {
                text
            } else {
                format!("{text} · {}", state.current)
            }
        }
    };
    let share = match state.stage {
        Stage::Codes => 0.05,
        Stage::Enclosing => 0.1,
        Stage::Communes if state.total > 0 => 0.1 + 0.9 * state.done as f32 / state.total as f32,
        Stage::Communes => 0.1,
    };
    LookupProgress {
        title,
        counts: counts_text(state),
        pause: pause_text(state, now),
        working: None,
        share,
    }
}

/// The requests sent and the answers read from the cache, in words.
pub(crate) fn counts_text(state: &LookupState) -> String {
    tr("%(requests)d requests sent, %(cached)d answers from the cache")
        .replace("%(requests)d", &state.requests.to_string())
        .replace("%(cached)d", &state.cached.to_string())
}

/// The pause under way: why, and in how many seconds the lookup goes on.
pub(crate) fn pause_text(state: &LookupState, now: std::time::Instant) -> Option<String> {
    state.pause.as_ref().map(|(until, reason)| {
        let seconds = until.saturating_duration_since(now).as_secs_f32().ceil() as u64;
        let why = match reason {
            PauseReason::SlowDown => tr("Wikidata asks to slow down"),
            PauseReason::Unavailable(status) => {
                tr("Wikidata is unavailable for a moment (HTTP %d)")
                    .replace("%d", &status.to_string())
            }
            PauseReason::Busy => tr("Wikidata's servers are busy"),
        };
        tr("%(why)s: pause, attempt %(attempt)d of 6 in %(seconds)d s")
            .replace("%(why)s", &why)
            .replace("%(attempt)d", &state.attempt.to_string())
            .replace("%(seconds)d", &seconds.to_string())
    })
}

/// Why Wikidata gave no answer, for the user. A refusal gives the hour and the day it ends, in the time of the computer: the message stays right when it is read later.
pub fn lookup_error_text(error: &LookupError) -> String {
    match error {
        LookupError::Refused { until } => {
            let secs = until
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
                // The hour shown is never before the end.
                .next_multiple_of(60) as i64;
            let part = |format| saga_db::clock::strftime_at(secs, format);
            let number = |format| part(format).parse().unwrap_or_default();
            let day = saga_date::Date::from_ymd(number("%Y"), number("%m"), number("%d"));
            tr("Wikidata asks to wait until %(time)s on %(date)s")
                .replace("%(time)s", &part("%H:%M"))
                .replace("%(date)s", &crate::ui::date_input::written(&day))
        }
        LookupError::Status(429) => tr("Wikidata asks to slow down"),
        LookupError::Status(status) => {
            tr("Wikidata did not answer the question (HTTP %d)").replace("%d", &status.to_string())
        }
        LookupError::Busy => tr("Wikidata's servers are busy"),
        LookupError::Unreachable(error) => {
            tr("Wikidata cannot be reached (%s)").replace("%s", error)
        }
        LookupError::Other(error) => error.clone(),
    }
}

/// When a place is in the place that encloses it, in the interface's language: "since 1790", "until 2015", "1960 to 2015".
pub fn link_span(link: &normalizeplaces::ParentLink) -> String {
    let year = |d: &saga_calc::tool::wikidata::Ymd| d.year.to_string();
    match (&link.start, &link.end) {
        (Some(s), Some(e)) => tr("%(start)s to %(end)s")
            .replace("%(start)s", &year(s))
            .replace("%(end)s", &year(e)),
        (Some(s), None) => tr("since %s").replace("%s", &year(s)),
        (None, Some(e)) => tr("until %s").replace("%s", &year(e)),
        (None, None) => String::new(),
    }
}
