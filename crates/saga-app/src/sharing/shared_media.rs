//! The media files of a shared tree (`crate::sharing::collaboration`, a Saga addition, `port/notes.md`, M9).
//!
//! The computer that shares the tree gives the files of its media objects, and no other ([`HostMedia`]). A guest copies them in the folder of the visit, those on the screen first, then the others in the background ([`MediaCopies`]); everything that reads a media file finds them there (`saga_db::file::SHARED_MEDIA`). A guest who adds an image sends its file first ([`Sender`]), and the computer that shares the tree keeps it in its media folder ([`HostMedia::keep`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use saga_db::DbGeneric;
use saga_db::changes::Change;
use saga_db::dbconst::ObjKey;
use saga_db::file::{ABSENT, shared_media_file};
use saga_net::share::client::{MediaCopy, MediaLink};
use saga_net::share::{FileSent, Refusal};
use saga_usecases::media::{MediaPaths, keep_received};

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
    /// The paths of the files the guests sent, no media object of the tree yet; each with its file, unless it was there before.
    sent: HashMap<String, Option<PathBuf>>,
    media: MediaPaths,
    /// The number of changes of the tree at the last look.
    changes: u64,
}

/// Which files the computer that shares the tree gives.
pub(crate) struct HostMedia {
    known: Mutex<Known>,
    /// One file is written at a time: two of the same name do not take each other's place.
    writing: Mutex<()>,
}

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
        HostMedia {
            known: Mutex::new(Known {
                paths: media_of(db).collect(),
                sent: HashMap::new(),
                media: MediaPaths::of(db),
                changes: db.has_changed,
            }),
            writing: Mutex::default(),
        }
    }

    /// Look at the tree again, if it has changed.
    pub(crate) fn look(&self, db: &DbGeneric) {
        let mut known = lock(&self.known);
        let media = MediaPaths::of(db);
        if known.changes != db.has_changed || known.media.mediapath != media.mediapath {
            known.paths.extend(media_of(db));
            known.changes = db.has_changed;
            known.media = media;
        }
    }

    /// What has just been written: a guest may ask for the file before the next look.
    pub(crate) fn written(&self, change: &Change) {
        lock(&self.known)
            .paths
            .extend(paths_of(change).map(str::to_owned));
    }

    /// Whether a guest may make this change: a path that is neither of the tree nor of a file they sent would open any file of this computer to them.
    pub(crate) fn allows(&self, change: &Change) -> bool {
        let known = lock(&self.known);
        paths_of(change).all(|path| {
            is_remote(path) || known.paths.contains(path) || known.sent.contains_key(path)
        })
    }

    /// Keep a file a guest sends, in the media folder: the path of its media object, which a change of theirs adds then.
    pub(crate) fn keep(&self, sent: &FileSent, bytes: &[u8]) -> Result<String, Refusal> {
        let (stem, extension) = named_by_content(&sent.name, bytes).ok_or(Refusal::Kind)?;
        let media = lock(&self.known).media.clone();
        let one = lock(&self.writing);
        let kept = keep_received(&media, sent.record.as_deref(), stem, &extension, bytes);
        let kept = kept.map_err(|error| {
            log::error!("shared tree: a file of a guest: {error}");
            Refusal::NotKept
        })?;
        let sent = &mut lock(&self.known).sent;
        sent.entry(kept.path.clone())
            .or_insert_with(|| kept.new.then_some(kept.file));
        drop(one);
        Ok(kept.path)
    }

    /// Delete the files the guests sent and that no media object came to use, at the end of the sharing.
    pub(crate) fn forget_unused(&self) {
        let known = &mut *lock(&self.known);
        for (path, file) in known.sent.drain() {
            if let Some(file) = file.filter(|_| !known.paths.contains(&path))
                && let Err(error) = std::fs::remove_file(&file)
            {
                log::warn!("shared tree: {}: {error}", file.display());
            }
        }
    }

    /// The file of a media path, when the tree has it.
    pub(crate) fn find(&self, path: &str) -> Option<PathBuf> {
        let known = lock(&self.known);
        if is_remote(path) || !known.paths.contains(path) {
            return None;
        }
        let full = known.media.full_path(path).ok()?;
        Some(saga_model::path::to_system(Path::new(&full)))
    }
}

/// The name without extension of a file a guest sends, and the extension its content has: a program is not kept, whatever its name says. `None` for what is neither a PDF nor an image Saga shows.
fn named_by_content<'a>(name: &'a str, bytes: &[u8]) -> Option<(&'a str, String)> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, given) = name.rsplit_once('.').unwrap_or((name, ""));
    let extensions: &[&str] = if bytes.starts_with(b"%PDF-") {
        &["pdf"]
    } else {
        let format = image::guess_format(bytes).ok();
        format.filter(|f| f.reading_enabled())?.extensions_str()
    };
    let given = given.to_lowercase();
    let known = extensions.iter().find(|e| **e == given);
    let extension = known.or(extensions.first())?;
    Some((stem, (*extension).to_owned()))
}

/// Where the file of a media path is under `dir`; `None` for a path that leads out of it.
fn inside(dir: &Path, path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let mut parts = path.components();
    let within = path.file_name().is_some() && parts.all(|c| matches!(c, Component::Normal(_)));
    within.then(|| dir.join(path))
}

/// Sends files to the computer that shares the tree, from a background thread.
#[derive(Clone)]
pub(crate) struct Sender {
    link: MediaLink,
    dir: PathBuf,
}

impl Sender {
    /// Send a file: where it is on this computer from then on. That is at the path the other computer gave it, under the media folder of the visit, so that a media object made for it here gets that path.
    pub(crate) fn send(&self, sent: &FileSent, bytes: &[u8]) -> Result<PathBuf, Refusal> {
        let path = self.link.send(sent, bytes)?;
        // The visit ended meanwhile, and its folder with it.
        if self.link.left() {
            return Err(Refusal::Cut);
        }
        let file = inside(&self.dir, &path).ok_or(Refusal::NotKept)?;
        let write = || -> io::Result<()> {
            if let Some(folder) = file.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&file, bytes)?;
            // And where everything that shows a media file looks for it.
            std::fs::write(self.dir.join(shared_media_file(&path)), bytes)
        };
        write().map_err(|error| {
            log::error!("shared tree: {}: {error}", file.display());
            Refusal::NotKept
        })?;
        Ok(file)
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
    link: MediaLink,
    dir: PathBuf,
    queue: Arc<(Mutex<Queue>, Condvar)>,
}

impl MediaCopies {
    /// Copy into `dir`, on threads that end with the visit.
    pub(crate) fn start(link: &MediaLink, dir: PathBuf) -> io::Result<Self> {
        std::fs::create_dir_all(&dir)?;
        let queue = Arc::<(Mutex<Queue>, Condvar)>::default();
        for _ in 0..WORKERS {
            let (link, dir, queue) = (link.clone(), dir.clone(), Arc::clone(&queue));
            std::thread::spawn(move || copy_files(&link, &dir, &queue));
        }
        Ok(MediaCopies {
            link: link.clone(),
            dir,
            queue,
        })
    }

    pub(crate) fn sender(&self) -> Sender {
        Sender {
            link: self.link.clone(),
            dir: self.dir.clone(),
        }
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

fn copy_files(link: &MediaLink, dir: &Path, queue: &(Mutex<Queue>, Condvar)) {
    let (queue, wake) = queue;
    while !link.left() {
        let mut state = lock(queue);
        let Some((path, wanted)) = state.next() else {
            // The end of the visit wakes nobody.
            drop(wake.wait_timeout(state, Duration::from_secs(1)));
            continue;
        };
        drop(state);
        let file = dir.join(shared_media_file(&path));
        let limit = if wanted { u64::MAX } else { AHEAD_FILE };
        let copied = link.copy(&path, limit, &file);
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

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

    #[test]
    fn a_file_is_named_by_its_content() {
        let named = |name, bytes| named_by_content(name, bytes).map(|(s, e)| format!("{s}|{e}"));
        assert_eq!(named("a.b.PNG", PNG).unwrap(), "a.b|png");
        assert_eq!(named("run.exe", PNG).unwrap(), "run|png");
        assert_eq!(named(r"C:\..\x.png", PNG).unwrap(), "x|png");
        assert_eq!(
            named("scan.jpeg", b"\xff\xd8\xff\xe0").unwrap(),
            "scan|jpeg"
        );
        assert_eq!(named("", b"%PDF-1.4").unwrap(), "|pdf");
        assert_eq!(named("photo.png", b"MZ program"), None);
        assert_eq!(named("photo.png", b""), None);
    }

    #[test]
    fn a_path_stays_in_its_folder() {
        let dir = Path::new("visit");
        assert_eq!(inside(dir, "a/b.png"), Some(dir.join("a/b.png")));
        for path in ["../b.png", "/b.png", "a/../../b.png", "", "a/.."] {
            assert_eq!(inside(dir, path), None, "{path}");
        }
    }
}
