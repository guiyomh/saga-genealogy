//! The media files of a shared tree (`crate::sharing::collaboration`, a Saga addition, `port/notes.md`, M9).
//!
//! The computer that shares the tree gives the files of its media objects, and no other ([`HostMedia`]). A guest copies them in the folder of the visit, those on the screen first, then the others in the background ([`MediaCopies`]); everything that reads a media file finds them there (`saga_db::file::SHARED_MEDIA`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use saga_db::DbGeneric;
use saga_db::changes::Change;
use saga_db::dbconst::ObjKey;
use saga_db::file::{ABSENT, shared_media_file};
use saga_net::share::client::{MediaCopy, MediaReader};
use saga_usecases::media::MediaPaths;

use crate::media::remote_media::is_remote;

/// The files copied at once.
const WORKERS: usize = 2;
/// Between two tries when the other computer does not answer.
const RETRY: Duration = Duration::from_secs(2);
/// The tries of a file whose copy stops midway.
const TRIES: u32 = 5;
/// What is copied before anyone looks at it: files up to this length, and this much of them.
const AHEAD_FILE: u64 = 50 * 1024 * 1024;
const AHEAD: u64 = 2 * 1024 * 1024 * 1024;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

/// The media paths a change writes.
fn paths_of(change: &Change) -> impl Iterator<Item = &str> {
    let media = change.objects.iter().filter(|o| o.key == ObjKey::Media);
    media.filter_map(|o| o.new.as_ref()?["path"].as_str())
}

struct Known {
    /// The paths of the media objects since the sharing began: what a guest deletes, they may bring back.
    paths: HashSet<String>,
    media: MediaPaths,
    /// The number of changes of the tree at the last look.
    changes: u64,
}

/// Which files the computer that shares the tree gives.
pub(crate) struct HostMedia(Mutex<Known>);

impl std::fmt::Debug for HostMedia {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostMedia").finish_non_exhaustive()
    }
}

fn media_of(db: &DbGeneric) -> impl Iterator<Item = String> {
    db.iter_media().filter_map(Result::ok).map(|m| m.path)
}

impl HostMedia {
    pub(crate) fn new(db: &DbGeneric) -> Self {
        HostMedia(Mutex::new(Known {
            paths: media_of(db).collect(),
            media: MediaPaths::of(db),
            changes: db.has_changed,
        }))
    }

    /// Look at the tree again, if it has changed.
    pub(crate) fn look(&self, db: &DbGeneric) {
        let mut known = lock(&self.0);
        let media = MediaPaths::of(db);
        if known.changes != db.has_changed || known.media.mediapath != media.mediapath {
            known.paths.extend(media_of(db));
            known.changes = db.has_changed;
            known.media = media;
        }
    }

    /// What the owner has just written: a guest may ask for the file before the next look.
    pub(crate) fn written(&self, change: &Change) {
        lock(&self.0)
            .paths
            .extend(paths_of(change).map(str::to_owned));
    }

    /// Whether a guest may make this change: a path of their own would open any file of this computer to them.
    pub(crate) fn allows(&self, change: &Change) -> bool {
        let known = lock(&self.0);
        paths_of(change).all(|path| is_remote(path) || known.paths.contains(path))
    }

    /// The file of a media path, when the tree has it.
    pub(crate) fn find(&self, path: &str) -> Option<PathBuf> {
        let known = lock(&self.0);
        if is_remote(path) || !known.paths.contains(path) {
            return None;
        }
        let full = known.media.full_path(path).ok()?;
        Some(saga_model::path::to_system(Path::new(&full)))
    }
}

#[derive(Default)]
struct Queue {
    /// What the screen shows, the last asked first.
    wanted: VecDeque<String>,
    /// The others.
    rest: VecDeque<String>,
    /// Copied, absent, or being copied.
    taken: HashSet<String>,
    /// Left out because of their length, until they are wanted.
    long: HashSet<String>,
    tries: HashMap<String, u32>,
    ahead: u64,
    /// Copied since the last look of the interface.
    arrived: Vec<String>,
}

impl Queue {
    /// The next path to copy, and whether it is wanted.
    fn next(&mut self) -> Option<(String, bool)> {
        while let Some(path) = self.wanted.pop_front() {
            if self.taken.insert(path.clone()) {
                return Some((path, true));
            }
        }
        while self.ahead < AHEAD
            && let Some(path) = self.rest.pop_front()
        {
            if !self.long.contains(&path) && self.taken.insert(path.clone()) {
                return Some((path, false));
            }
        }
        None
    }
}

/// The copies of the media files on a guest's computer.
pub(crate) struct MediaCopies {
    dir: PathBuf,
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

impl MediaCopies {
    /// Copy into `dir`, on threads that end with the visit.
    pub(crate) fn start(reader: &MediaReader, dir: PathBuf) -> io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let queue = Arc::<(Mutex<Queue>, Condvar)>::default();
        for _ in 0..WORKERS {
            let (reader, dir, queue) = (reader.clone(), dir.clone(), Arc::clone(&queue));
            std::thread::spawn(move || copy_files(&reader, &dir, &queue));
        }
        Ok(MediaCopies { dir, queue })
    }

    pub(crate) fn dir(&self) -> &Path {
        &self.dir
    }

    /// All the media of the tree, to copy when nothing else is wanted.
    pub(crate) fn offer(&self, db: &DbGeneric) {
        let mut queue = lock(&self.queue.0);
        queue.rest = media_of(db).filter(|path| !is_remote(path)).collect();
        self.queue.1.notify_all();
    }

    /// What a change brings.
    pub(crate) fn offer_changed(&self, change: &Change) {
        let mut queue = lock(&self.queue.0);
        let paths = paths_of(change).filter(|path| !is_remote(path));
        queue.rest.extend(paths.map(str::to_owned));
        self.queue.1.notify_all();
    }

    /// What the screen shows: before the others, in this order.
    pub(crate) fn want<'a>(&self, paths: impl DoubleEndedIterator<Item = &'a str>) {
        let mut queue = lock(&self.queue.0);
        for path in paths.rev().filter(|path| !is_remote(path)) {
            if !queue.taken.contains(path) {
                queue.wanted.retain(|wanted| wanted != path);
                queue.wanted.push_front(path.to_owned());
            }
        }
        self.queue.1.notify_all();
    }

    /// What came since the last look.
    pub(crate) fn arrived(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.queue.0).arrived)
    }
}

fn copy_files(reader: &MediaReader, dir: &Path, queue: &(Mutex<Queue>, Condvar)) {
    let (queue, wake) = queue;
    while !reader.left() {
        let mut state = lock(queue);
        let Some((path, wanted)) = state.next() else {
            // The end of the visit wakes nobody.
            drop(wake.wait_timeout(state, Duration::from_secs(1)));
            continue;
        };
        drop(state);
        let file = dir.join(shared_media_file(&path));
        let limit = if wanted { u64::MAX } else { AHEAD_FILE };
        let copied = reader.copy(&path, limit, &file);
        let mut state = lock(queue);
        match copied {
            Ok(MediaCopy::Copied(length)) => {
                if !wanted {
                    state.ahead += length;
                }
                state.arrived.push(path);
            }
            Ok(MediaCopy::Absent) => {
                let _ = std::fs::write(file.with_extension(ABSENT), "");
                state.arrived.push(path);
            }
            Ok(MediaCopy::TooLong) => {
                state.taken.remove(&path);
                state.long.insert(path);
            }
            Err(error) => {
                log::info!("shared tree: a media file: {error}");
                let tries = state.tries.entry(path.clone()).or_default();
                *tries += u32::from(error.kind() == io::ErrorKind::UnexpectedEof);
                if *tries >= TRIES {
                    let _ = std::fs::write(file.with_extension(ABSENT), "");
                    state.arrived.push(path);
                    continue;
                }
                state.taken.remove(&path);
                if wanted {
                    state.wanted.push_back(path);
                } else {
                    state.rest.push_back(path);
                }
                drop(state);
                std::thread::sleep(RETRY);
            }
        }
    }
    // A copy that ended after the folder of the visit was deleted.
    if let Some(visit) = dir.parent() {
        let _ = std::fs::remove_dir_all(visit);
    }
}
