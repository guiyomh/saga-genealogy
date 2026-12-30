//! The order and the pace of a batch of record images: a Saga addition, Gramps has no such feature (`port/plans/record-image.md`, "Several records at once"; `port/notes.md`, M7).
//!
//! The images are fetched one at a time. [`Batch`] says what to do next, and is told what came of it; it knows neither the network nor the clock, which its caller gives. The sites take turns; a site is left alone after each request for a time drawn within [`Pace::site`], or for the longer time its robots.txt asks. A site that asks to slow down is asked again after the time it gives, else after the times of [`Pace::retries`]; a site that refuses, or fails [`Pace::failures`] times in a row, is not asked anything more.

use std::collections::VecDeque;
use std::hash::{BuildHasher, RandomState};
use std::ops::RangeInclusive;
use std::time::{Duration, Instant};

use super::normalizesources::{host_of, site_of};

/// The archives a batch asks, by the key of their site ([`super::normalizesources::SITES`]), with the most images it takes from each. The terms of the Nord forbid mass downloads without a number: 10 is Saga's choice. The Vendée, which refuses Saga, and the Oise, which publishes no manifest, are not there.
const BATCH_SITES: &[(&str, usize)] = &[
    ("ad02", 50),
    ("ad44", 50),
    ("ad56", 50),
    ("ad59", 10),
    ("ad76", 50),
];

/// The `Crawl-delay` of the sites that give one in their robots.txt (read on 2026-12-23): never less between two requests.
const CRAWL_DELAYS: &[(&str, Duration)] = &[
    ("ad02", Duration::from_secs(5)),
    ("ad56", Duration::from_secs(5)),
    ("ad76", Duration::from_secs(5)),
];

/// The site of a link that a batch may ask, and the most images to take from it.
pub fn batch_site(link: &str) -> Option<(&'static str, usize)> {
    let key = site_of(link)?.key;
    BATCH_SITES.iter().copied().find(|(k, _)| *k == key)
}

/// The most images a batch of web media takes from a site that is not in [`BATCH_SITES`]: Saga's choice, as for most archives.
const OTHER_SITES: usize = 50;

/// The site of the image of a web media, and the most images to take from it: those of [`batch_site`]; for the others, their key or their host.
pub fn web_site(url: &str) -> (String, usize) {
    if let Some((key, limit)) = batch_site(url) {
        return (key.to_owned(), limit);
    }
    let key = site_of(url).map(|site| site.key.to_owned());
    let key = key.or_else(|| host_of(url));
    (key.unwrap_or_default(), OTHER_SITES)
}

/// Whether a URL is on the site of an archive, which is asked only by a batch: every site of [`super::normalizesources::SITES`] but Geneanet.
pub fn is_archive(url: &str) -> bool {
    site_of(url).is_some_and(|site| site.key != "geneanet")
}

/// Whether a site is asked for an image only when the user asks for it, never to draw a preview: those of the archives, and Geneanet, whose terms forbid automatic access.
pub fn only_on_request(url: &str) -> bool {
    let geneanet = |host: String| host == "geneanet.org" || host.ends_with(".geneanet.org");
    is_archive(url) || host_of(url).is_some_and(geneanet)
}

/// The times of a batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pace {
    /// Between two requests to the same site: a time drawn between these two; a site's own `Crawl-delay` wins when it is longer.
    pub site: RangeInclusive<Duration>,
    /// How long to wait, at each attempt, for a site that asks to slow down without saying for how long.
    pub retries: Vec<Duration>,
    /// The longest wait a site may ask for; beyond, the batch leaves it.
    pub longest: Duration,
    /// Leave a site after this many failures in a row.
    pub failures: usize,
}

impl Default for Pace {
    fn default() -> Self {
        Pace {
            site: Duration::from_secs(1)..=Duration::from_secs(5),
            retries: [30, 60, 120].map(Duration::from_secs).to_vec(),
            longest: Duration::from_secs(600),
            failures: 3,
        }
    }
}

impl Pace {
    /// How long to leave this site alone after a request.
    fn wait(&self, key: &str) -> Duration {
        let (shortest, longest) = (*self.site.start(), *self.site.end());
        // The keys of a `RandomState` differ at each call: enough to draw a wait, without a dependency.
        let part = RandomState::new().hash_one(0) as f64 / u64::MAX as f64;
        let drawn = shortest + longest.saturating_sub(shortest).mul_f64(part);
        let asked = CRAWL_DELAYS.iter().find(|(k, _)| *k == key);
        asked.map_or(drawn, |&(_, delay)| drawn.max(delay))
    }
}

/// Why the batch waits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The time between two requests to a site.
    Site,
    /// The site asked to slow down.
    SlowDown,
}

/// What to do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Fetch this item, then call [`Batch::done`].
    Fetch(usize),
    /// Ask again after this time.
    Wait(Duration, Why),
    Done,
}

/// What came of an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Its image was downloaded.
    Downloaded,
    /// Its register's manifest was read: its image is asked at the next turn of its site, the other sites being asked meanwhile.
    Located,
    /// Its image was already on the disk; whether its site was asked for a manifest to know it.
    Present { asked: bool },
    /// It has no image, or the request failed.
    Failed,
    /// The site asks to slow down, for this long if it says so.
    SlowDown(Option<Duration>),
    /// The site refuses the request.
    Refused,
}

/// Why an item was never fetched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// Its site gave as many images as a batch takes.
    Limit,
    /// The batch left its site.
    Stopped,
}

struct Site {
    key: String,
    limit: usize,
    items: VecDeque<usize>,
    ready: Instant,
    downloaded: usize,
    attempt: usize,
    failures: usize,
}

/// A batch of items, fetched one at a time.
pub struct Batch {
    pace: Pace,
    sites: Vec<Site>,
    /// The site to ask next, if it is ready.
    turn: usize,
    current: Option<(usize, usize)>,
    left: Vec<(usize, Left)>,
}

impl Batch {
    /// A batch of items numbered from 0, each given by its site and the most images to take from that site.
    pub fn new<'a>(
        items: impl IntoIterator<Item = (&'a str, usize)>,
        pace: Pace,
        now: Instant,
    ) -> Self {
        let mut sites: Vec<Site> = Vec::new();
        for (item, (key, limit)) in items.into_iter().enumerate() {
            match sites.iter_mut().find(|s| s.key == key) {
                Some(site) => site.items.push_back(item),
                None => sites.push(Site {
                    key: key.to_owned(),
                    limit,
                    items: [item].into(),
                    ready: now,
                    downloaded: 0,
                    attempt: 0,
                    failures: 0,
                }),
            }
        }
        Batch {
            pace,
            sites,
            turn: 0,
            current: None,
            left: Vec::new(),
        }
    }

    pub fn next(&mut self, now: Instant) -> Step {
        if self.sites.iter().all(|s| s.items.is_empty()) {
            return Step::Done;
        }
        let count = self.sites.len();
        for k in (0..count).map(|k| (self.turn + k) % count) {
            let site = &mut self.sites[k];
            if site.ready <= now
                && let Some(item) = site.items.pop_front()
            {
                self.turn = (k + 1) % count;
                self.current = Some((k, item));
                return Step::Fetch(item);
            }
        }
        let next = self
            .sites
            .iter()
            .filter(|s| !s.items.is_empty())
            .min_by_key(|s| s.ready);
        match next {
            Some(site) => {
                let why = if site.attempt > 0 {
                    Why::SlowDown
                } else {
                    Why::Site
                };
                Step::Wait(site.ready.saturating_duration_since(now), why)
            }
            None => Step::Done,
        }
    }

    /// Tell what came of the item [`Batch::next`] gave. Whether it is finished: an item whose manifest was read, or whose site asks to slow down, is given again later.
    pub fn done(&mut self, outcome: Outcome, now: Instant) -> bool {
        let Some((k, item)) = self.current.take() else {
            return true;
        };
        let site = &mut self.sites[k];
        let pause = self.pace.wait(&site.key);
        site.ready = now + pause;
        let attempt = site.attempt;
        site.attempt = 0;
        match outcome {
            Outcome::Downloaded => {
                site.failures = 0;
                site.downloaded += 1;
                if site.downloaded >= site.limit {
                    self.leave(k, Left::Limit);
                }
            }
            Outcome::Located => {
                site.failures = 0;
                site.items.push_front(item);
                return false;
            }
            Outcome::Present { asked } => {
                site.failures = 0;
                if !asked {
                    site.ready = now;
                }
            }
            Outcome::Failed => {
                site.failures += 1;
                if site.failures >= self.pace.failures {
                    self.leave(k, Left::Stopped);
                }
            }
            Outcome::SlowDown(asked) => {
                let wait = self
                    .pace
                    .retries
                    .get(attempt)
                    .map(|&wait| asked.unwrap_or(wait).max(pause))
                    .filter(|&wait| wait <= self.pace.longest);
                if let Some(wait) = wait {
                    site.attempt = attempt + 1;
                    site.ready = now + wait;
                    site.items.push_front(item);
                    return false;
                }
                self.leave(k, Left::Stopped);
            }
            Outcome::Refused => self.leave(k, Left::Stopped),
        }
        true
    }

    fn leave(&mut self, k: usize, why: Left) {
        let items = std::mem::take(&mut self.sites[k].items);
        self.left.extend(items.into_iter().map(|i| (i, why)));
    }

    /// The items never fetched.
    pub fn left(&self) -> &[(usize, Left)] {
        &self.left
    }
}
